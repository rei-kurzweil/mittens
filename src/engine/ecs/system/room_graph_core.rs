//! Room graph core: which rooms are loaded, given where the viewers are.
//!
//! Pure state with no World access. RoomSystem feeds it the rooms whose
//! regions hold each viewer and turns its diffs into presentation changes
//! and `RoomChanged` / `RoomLoaded` signals. See the first version in
//! docs/task/room-system-distance-streaming.md.
//!
//! Rooms are keys (the Room components' ids) and links are undirected. A
//! graph holds up to `MAX_ROOMS` rooms, so a set of rooms is one `RoomMask`
//! bit per slot and a breadth-first step ORs the neighbours of a frontier.
//!
//! The current room follows the main viewer: it is kept while the viewer is
//! still in it (overlapping regions don't flicker), replaced by a room the
//! viewer newly entered, and kept when the viewer leaves every room, so gaps
//! between regions unload nothing. Nothing is loaded before the viewer first
//! enters a room. The loaded rooms are those within `load_distance` links of
//! the current room or of a capture viewer's room, the current room's `with`
//! rooms, and held rooms. Scripts can also set the current room directly.

use std::collections::HashMap;
use std::hash::Hash;

pub(crate) const MAX_ROOMS: usize = 128;

/// One bit per room slot.
pub(crate) type RoomMask = u128;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RoomGraphError {
    /// The link would bring the graph past `MAX_ROOMS` rooms.
    TooManyRooms,
    /// A room linked to itself.
    SelfLink,
}

/// Rooms that `update` loaded and unloaded.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RoomUpdate {
    pub loaded: RoomMask,
    pub unloaded: RoomMask,
}

impl RoomUpdate {
    pub(crate) fn is_empty(&self) -> bool {
        self.loaded == 0 && self.unloaded == 0
    }
}

#[derive(Debug, Clone)]
pub(crate) struct RoomGraphCore<K> {
    load_distance: u32,
    /// Slot → room; `None` for a freed slot.
    rooms: Vec<Option<K>>,
    index: HashMap<K, usize>,
    live: RoomMask,
    neighbors: [RoomMask; MAX_ROOMS],
    /// Rooms also loaded while a room is current (not links: one way).
    with: [RoomMask; MAX_ROOMS],
    current: Option<usize>,
    /// Rooms the main viewer was in at the last `set_viewer_rooms`.
    occupied: RoomMask,
    capture_rooms: RoomMask,
    held: RoomMask,
    /// Hold expiry per slot on the graph's clock; infinite until released.
    held_until: [f64; MAX_ROOMS],
    now: f64,
    loaded: RoomMask,
    dirty: bool,
}

impl<K: Copy + Eq + Hash> RoomGraphCore<K> {
    pub(crate) fn new(load_distance: u32) -> Self {
        Self {
            load_distance,
            rooms: Vec::new(),
            index: HashMap::new(),
            live: 0,
            neighbors: [0; MAX_ROOMS],
            with: [0; MAX_ROOMS],
            current: None,
            occupied: 0,
            capture_rooms: 0,
            held: 0,
            held_until: [f64::INFINITY; MAX_ROOMS],
            now: 0.0,
            loaded: 0,
            dirty: false,
        }
    }

    pub(crate) fn load_distance(&self) -> u32 {
        self.load_distance
    }

    pub(crate) fn set_load_distance(&mut self, load_distance: u32) {
        if load_distance != self.load_distance {
            self.load_distance = load_distance;
            self.dirty = true;
        }
    }

    /// Link two rooms, adding either to the graph if new. False when they
    /// were already linked. Nothing changes on an error.
    pub(crate) fn link(&mut self, a: K, b: K) -> Result<bool, RoomGraphError> {
        if a == b {
            return Err(RoomGraphError::SelfLink);
        }
        let new_rooms = [a, b]
            .iter()
            .filter(|room| !self.index.contains_key(room))
            .count();
        if self.live.count_ones() as usize + new_rooms > MAX_ROOMS {
            return Err(RoomGraphError::TooManyRooms);
        }
        let i = self.slot_for(a);
        let j = self.slot_for(b);
        if self.neighbors[i] & bit(j) != 0 {
            return Ok(false);
        }
        self.neighbors[i] |= bit(j);
        self.neighbors[j] |= bit(i);
        self.dirty = true;
        Ok(true)
    }

    /// Add a room with no links (a room only set current or held, like an
    /// "outside" that unloads everything else). False when already there.
    pub(crate) fn add_room(&mut self, room: K) -> Result<bool, RoomGraphError> {
        if self.index.contains_key(&room) {
            return Ok(false);
        }
        if self.live.count_ones() as usize >= MAX_ROOMS {
            return Err(RoomGraphError::TooManyRooms);
        }
        self.slot_for(room);
        Ok(true)
    }

    /// Remove the link between two rooms. The rooms stay in the graph.
    /// False when they weren't linked.
    pub(crate) fn unlink(&mut self, a: K, b: K) -> bool {
        let (Some(&i), Some(&j)) = (self.index.get(&a), self.index.get(&b)) else {
            return false;
        };
        if self.neighbors[i] & bit(j) == 0 {
            return false;
        }
        self.neighbors[i] &= !bit(j);
        self.neighbors[j] &= !bit(i);
        self.dirty = true;
        true
    }

    /// Drop a room and its links, e.g. when its Room component is removed.
    /// Its slot is freed without an unload: the room is gone, not hidden.
    pub(crate) fn remove_room(&mut self, room: K) -> bool {
        let Some(i) = self.index.remove(&room) else {
            return false;
        };
        let mut linked = self.neighbors[i];
        while linked != 0 {
            let j = linked.trailing_zeros() as usize;
            linked &= linked - 1;
            self.neighbors[j] &= !bit(i);
        }
        self.neighbors[i] = 0;
        self.with[i] = 0;
        for with in &mut self.with {
            *with &= !bit(i);
        }
        self.rooms[i] = None;
        let keep = !bit(i);
        self.live &= keep;
        self.occupied &= keep;
        self.capture_rooms &= keep;
        self.held &= keep;
        self.loaded &= keep;
        self.held_until[i] = f64::INFINITY;
        if self.current == Some(i) {
            self.current = None;
        }
        self.dirty = true;
        true
    }

    /// Drop every link, keeping the rooms and their state, before linking
    /// again from changed declarations.
    pub(crate) fn clear_links(&mut self) {
        if self.neighbors.iter().any(|&linked| linked != 0) {
            self.neighbors = [0; MAX_ROOMS];
            self.dirty = true;
        }
    }

    /// The rooms also loaded while `room` is current. False for a room not
    /// in the graph; rooms in `others` not in the graph are ignored.
    pub(crate) fn set_with(&mut self, room: K, others: &[K]) -> bool {
        let Some(&i) = self.index.get(&room) else {
            return false;
        };
        let mask = others.iter().fold(0, |m, other| m | self.mask_of(other)) & !bit(i);
        if mask != self.with[i] {
            self.with[i] = mask;
            self.dirty = true;
        }
        true
    }

    pub(crate) fn contains(&self, room: &K) -> bool {
        self.index.contains_key(room)
    }

    /// The room's bit, or 0 for a room not in the graph.
    pub(crate) fn mask_of(&self, room: &K) -> RoomMask {
        self.index.get(room).map_or(0, |&i| bit(i))
    }

    pub(crate) fn rooms(&self) -> impl Iterator<Item = K> + '_ {
        self.rooms.iter().flatten().copied()
    }

    /// The rooms in `mask`, e.g. a `RoomUpdate`'s loaded rooms.
    pub(crate) fn rooms_in(&self, mask: RoomMask) -> impl Iterator<Item = K> + '_ {
        let mut rest = mask & self.live;
        std::iter::from_fn(move || {
            if rest == 0 {
                return None;
            }
            let i = rest.trailing_zeros() as usize;
            rest &= rest - 1;
            self.rooms[i]
        })
    }

    /// Each link once.
    pub(crate) fn links(&self) -> impl Iterator<Item = (K, K)> + '_ {
        (0..self.rooms.len()).flat_map(move |i| {
            let higher = self.neighbors[i] & !(bit(i) | (bit(i) - 1));
            self.rooms_in(higher)
                .filter_map(move |b| self.rooms[i].map(|a| (a, b)))
        })
    }

    pub(crate) fn current(&self) -> Option<K> {
        self.current.and_then(|i| self.rooms[i])
    }

    pub(crate) fn loaded_mask(&self) -> RoomMask {
        self.loaded
    }

    pub(crate) fn is_loaded(&self, room: &K) -> bool {
        self.loaded & self.mask_of(room) != 0
    }

    /// Links from the current room to `room`; `None` with no current room
    /// or when `room` can't be reached.
    pub(crate) fn distance(&self, room: &K) -> Option<u32> {
        let target = self.mask_of(room);
        let from = self.current?;
        if target == 0 {
            return None;
        }
        let mut reached = bit(from);
        let mut frontier = reached;
        let mut hops = 0;
        while frontier != 0 {
            if frontier & target != 0 {
                return Some(hops);
            }
            frontier = self.expand(frontier) & !reached;
            reached |= frontier;
            hops += 1;
        }
        None
    }

    /// The rooms whose regions hold the main viewer this frame. Returns
    /// (previous, new) when the current room changed.
    pub(crate) fn set_viewer_rooms(&mut self, occupied: RoomMask) -> Option<(Option<K>, K)> {
        let occupied = occupied & self.live;
        let entered = occupied & !self.occupied;
        // Walked out of the current room (rather than it being set while
        // the viewer stood elsewhere): any room still occupied can take over.
        let left_current = self.current.map_or(true, |i| self.occupied & bit(i) != 0);
        self.occupied = occupied;
        if self.current.is_some_and(|i| occupied & bit(i) != 0) {
            return None;
        }
        let candidates = if entered != 0 {
            entered
        } else if left_current {
            occupied
        } else {
            0
        };
        if candidates == 0 {
            return None;
        }
        let next = candidates.trailing_zeros() as usize;
        let previous = self.current.replace(next).and_then(|i| self.rooms[i]);
        self.dirty = true;
        self.rooms[next].map(|room| (previous, room))
    }

    /// Make `room` current, whatever the viewer's regions say (a scene's own
    /// test, e.g. "outside" when leaving a building). It stays current until
    /// the viewer enters a region of another room. Returns (previous, new)
    /// when it changed.
    pub(crate) fn set_current(&mut self, room: K) -> Option<(Option<K>, K)> {
        let &i = self.index.get(&room)?;
        if self.current == Some(i) {
            return None;
        }
        let previous = self.current.replace(i).and_then(|j| self.rooms[j]);
        self.dirty = true;
        Some((previous, room))
    }

    /// The rooms holding capture viewers (rendering cameras other than the
    /// main one). Their neighbourhoods load too.
    pub(crate) fn set_capture_rooms(&mut self, rooms: RoomMask) {
        let rooms = rooms & self.live;
        if rooms != self.capture_rooms {
            self.capture_rooms = rooms;
            self.dirty = true;
        }
    }

    /// Keep `room` loaded until released. False for a room not in the graph.
    pub(crate) fn hold(&mut self, room: K) -> bool {
        let Some(&i) = self.index.get(&room) else {
            return false;
        };
        self.held_until[i] = f64::INFINITY;
        if self.held & bit(i) == 0 {
            self.held |= bit(i);
            self.dirty = true;
        }
        true
    }

    /// Keep `room` loaded for at least `seconds` more; holding again extends
    /// it, never shortens it. False for a room not in the graph.
    pub(crate) fn hold_for(&mut self, room: K, seconds: f64) -> bool {
        let Some(&i) = self.index.get(&room) else {
            return false;
        };
        let until = self.now + seconds.max(0.0);
        if self.held & bit(i) != 0 && self.held_until[i] >= until {
            return true;
        }
        self.held_until[i] = until;
        if self.held & bit(i) == 0 {
            self.held |= bit(i);
            self.dirty = true;
        }
        true
    }

    /// End `room`'s hold `after_seconds` from now (at once for zero or less).
    pub(crate) fn release(&mut self, room: K, after_seconds: f64) -> bool {
        let Some(&i) = self.index.get(&room) else {
            return false;
        };
        if self.held & bit(i) == 0 {
            return true;
        }
        if after_seconds <= 0.0 {
            self.held &= !bit(i);
            self.held_until[i] = f64::INFINITY;
            self.dirty = true;
        } else {
            self.held_until[i] = self.now + after_seconds;
        }
        true
    }

    /// True while a release is counting down; only then does the graph need
    /// `advance` each frame.
    pub(crate) fn needs_tick(&self) -> bool {
        let mut held = self.held;
        while held != 0 {
            let i = held.trailing_zeros() as usize;
            held &= held - 1;
            if self.held_until[i].is_finite() {
                return true;
            }
        }
        false
    }

    /// Advance the graph's clock, ending holds whose release time passed.
    pub(crate) fn advance(&mut self, dt_seconds: f64) {
        if !self.needs_tick() {
            return;
        }
        self.now += dt_seconds;
        let mut held = self.held;
        while held != 0 {
            let i = held.trailing_zeros() as usize;
            held &= held - 1;
            if self.held_until[i] <= self.now {
                self.held &= !bit(i);
                self.held_until[i] = f64::INFINITY;
                self.dirty = true;
            }
        }
    }

    /// Recompute the loaded rooms if anything they depend on changed.
    pub(crate) fn update(&mut self) -> RoomUpdate {
        if !self.dirty {
            return RoomUpdate::default();
        }
        self.dirty = false;
        let mut desired = self.held;
        if let Some(current) = self.current {
            desired |= self.within(bit(current)) | self.with[current];
        }
        if self.capture_rooms != 0 {
            desired |= self.within(self.capture_rooms);
        }
        desired &= self.live;
        let update = RoomUpdate {
            loaded: desired & !self.loaded,
            unloaded: self.loaded & !desired,
        };
        self.loaded = desired;
        update
    }

    /// The rooms within `load_distance` links of any room in `from`.
    fn within(&self, from: RoomMask) -> RoomMask {
        let mut reached = from;
        let mut frontier = from;
        for _ in 0..self.load_distance {
            frontier = self.expand(frontier) & !reached;
            if frontier == 0 {
                break;
            }
            reached |= frontier;
        }
        reached
    }

    fn expand(&self, mut frontier: RoomMask) -> RoomMask {
        let mut next = 0;
        while frontier != 0 {
            let i = frontier.trailing_zeros() as usize;
            frontier &= frontier - 1;
            next |= self.neighbors[i];
        }
        next
    }

    fn slot_for(&mut self, room: K) -> usize {
        if let Some(&i) = self.index.get(&room) {
            return i;
        }
        let i = match self.rooms.iter().position(Option::is_none) {
            Some(free) => free,
            None => {
                self.rooms.push(None);
                self.rooms.len() - 1
            }
        };
        self.rooms[i] = Some(room);
        self.index.insert(room, i);
        self.live |= bit(i);
        i
    }
}

fn bit(i: usize) -> RoomMask {
    1 << i
}

#[cfg(test)]
mod tests {
    use super::*;

    /// north - lobby - south, the two-entrance example.
    fn tower() -> RoomGraphCore<u32> {
        let mut graph = RoomGraphCore::new(1);
        graph.link(1, 2).unwrap();
        graph.link(3, 2).unwrap();
        graph
    }

    fn loaded(graph: &RoomGraphCore<u32>) -> Vec<u32> {
        let mut rooms: Vec<u32> = graph.rooms_in(graph.loaded_mask()).collect();
        rooms.sort();
        rooms
    }

    /// Rooms the next update unloads, sorted.
    fn update_unloaded(graph: &mut RoomGraphCore<u32>) -> Vec<u32> {
        let update = graph.update();
        let mut rooms: Vec<u32> = graph.rooms_in(update.unloaded).collect();
        rooms.sort();
        rooms
    }

    fn enter(graph: &mut RoomGraphCore<u32>, rooms: &[u32]) -> Option<(Option<u32>, u32)> {
        let mask = rooms.iter().fold(0, |m, r| m | graph.mask_of(r));
        graph.set_viewer_rooms(mask)
    }

    #[test]
    fn nothing_loads_before_the_viewer_enters_a_room() {
        let mut graph = tower();
        assert!(graph.update().is_empty());
        assert_eq!(enter(&mut graph, &[]), None);
        assert!(graph.update().is_empty());
        assert_eq!(graph.current(), None);
    }

    #[test]
    fn the_lobby_loads_both_entrances() {
        let mut graph = tower();
        assert_eq!(enter(&mut graph, &[2]), Some((None, 2)));
        let update = graph.update();
        assert_eq!(update.unloaded, 0);
        assert_eq!(loaded(&graph), vec![1, 2, 3]);
    }

    #[test]
    fn an_entrance_unloads_the_far_entrance() {
        let mut graph = tower();
        enter(&mut graph, &[2]);
        graph.update();
        assert_eq!(enter(&mut graph, &[1]), Some((Some(2), 1)));
        let update = graph.update();
        assert_eq!(update.loaded, 0);
        assert_eq!(graph.rooms_in(update.unloaded).collect::<Vec<_>>(), vec![3]);
        assert_eq!(loaded(&graph), vec![1, 2]);
    }

    #[test]
    fn leaving_every_room_keeps_the_current_room() {
        let mut graph = tower();
        enter(&mut graph, &[1]);
        graph.update();
        assert_eq!(enter(&mut graph, &[]), None);
        assert!(graph.update().is_empty());
        assert_eq!(graph.current(), Some(1));
    }

    #[test]
    fn overlapping_regions_keep_the_current_room_until_it_is_left() {
        let mut graph = tower();
        enter(&mut graph, &[1]);
        assert_eq!(enter(&mut graph, &[1, 2]), None);
        assert_eq!(graph.current(), Some(1));
        assert_eq!(enter(&mut graph, &[2]), Some((Some(1), 2)));
    }

    #[test]
    fn a_newly_entered_room_wins_over_one_already_occupied() {
        let mut graph = tower();
        enter(&mut graph, &[1, 2]);
        // Left the current room, still in 2, and just entered 3.
        let current = graph.current().unwrap();
        let other = if current == 1 { 2 } else { 1 };
        assert_eq!(enter(&mut graph, &[other, 3]), Some((Some(current), 3)));
    }

    #[test]
    fn load_distance_counts_links() {
        let mut graph = RoomGraphCore::new(2);
        for (a, b) in [(1, 2), (2, 3), (3, 4), (4, 5)] {
            graph.link(a, b).unwrap();
        }
        enter(&mut graph, &[1]);
        graph.update();
        assert_eq!(loaded(&graph), vec![1, 2, 3]);
        graph.set_load_distance(0);
        graph.update();
        assert_eq!(loaded(&graph), vec![1]);
        assert_eq!(graph.distance(&4), Some(3));
        assert_eq!(graph.distance(&1), Some(0));
    }

    #[test]
    fn distance_is_none_when_unreachable_or_without_a_current_room() {
        let mut graph = tower();
        graph.link(8, 9).unwrap();
        assert_eq!(graph.distance(&1), None);
        enter(&mut graph, &[1]);
        assert_eq!(graph.distance(&9), None);
        assert_eq!(graph.distance(&42), None);
    }

    #[test]
    fn capture_viewers_load_their_neighbourhood() {
        let mut graph = RoomGraphCore::new(1);
        for (a, b) in [(1, 2), (2, 3), (3, 4), (4, 5)] {
            graph.link(a, b).unwrap();
        }
        enter(&mut graph, &[1]);
        graph.set_capture_rooms(graph.mask_of(&5));
        graph.update();
        assert_eq!(loaded(&graph), vec![1, 2, 4, 5]);
        graph.set_capture_rooms(0);
        let update = graph.update();
        let mut unloaded: Vec<u32> = graph.rooms_in(update.unloaded).collect();
        unloaded.sort();
        assert_eq!(unloaded, vec![4, 5]);
    }

    #[test]
    fn holds_last_until_their_release_time() {
        let mut graph = RoomGraphCore::new(0);
        graph.link(1, 2).unwrap();
        enter(&mut graph, &[1]);
        assert!(graph.hold(2));
        graph.update();
        assert_eq!(loaded(&graph), vec![1, 2]);
        assert!(!graph.needs_tick());
        graph.release(2, 1.0);
        assert!(graph.needs_tick());
        graph.advance(0.5);
        assert!(graph.update().is_empty());
        graph.advance(0.6);
        assert!(!graph.needs_tick());
        assert_eq!(update_unloaded(&mut graph), vec![2]);
    }

    #[test]
    fn release_with_no_delay_ends_the_hold_at_once() {
        let mut graph = RoomGraphCore::new(0);
        graph.link(1, 2).unwrap();
        graph.hold(2);
        graph.update();
        graph.release(2, 0.0);
        assert_eq!(update_unloaded(&mut graph), vec![2]);
        assert!(!graph.hold(7));
    }

    #[test]
    fn links_are_validated_and_counted_once() {
        let mut graph = tower();
        assert_eq!(graph.link(1, 1), Err(RoomGraphError::SelfLink));
        assert_eq!(graph.link(2, 1), Ok(false));
        let mut links: Vec<(u32, u32)> = graph
            .links()
            .map(|(a, b)| (a.min(b), a.max(b)))
            .collect();
        links.sort();
        assert_eq!(links, vec![(1, 2), (2, 3)]);
    }

    #[test]
    fn a_full_graph_refuses_new_rooms_without_partial_changes() {
        let mut graph = RoomGraphCore::new(1);
        for room in 1..MAX_ROOMS as u32 {
            graph.link(0, room).unwrap();
        }
        assert_eq!(graph.link(1, 1000), Err(RoomGraphError::TooManyRooms));
        assert!(!graph.contains(&1000));
        assert_eq!(graph.link(1, 2), Ok(true));
    }

    #[test]
    fn unlink_and_remove_room_update_the_loaded_rooms() {
        let mut graph = tower();
        enter(&mut graph, &[2]);
        graph.update();
        assert!(graph.unlink(2, 3));
        assert!(!graph.unlink(2, 3));
        assert_eq!(update_unloaded(&mut graph), vec![3]);

        assert!(graph.remove_room(2));
        assert_eq!(graph.current(), None);
        assert!(!graph.contains(&2));
        // Removed, not unloaded: no event for the room that is gone.
        assert!(graph.update().unloaded & graph.mask_of(&2) == 0);
        assert_eq!(loaded(&graph), Vec::<u32>::new());
        // Its slot is reused.
        graph.link(1, 4).unwrap();
        assert!(graph.contains(&4));
    }

    #[test]
    fn an_unlinked_current_room_unloads_the_rest() {
        let mut graph = tower();
        enter(&mut graph, &[1]);
        graph.update();
        assert_eq!(loaded(&graph), vec![1, 2]);
        assert_eq!(graph.add_room(7), Ok(true));
        assert_eq!(graph.add_room(7), Ok(false));
        assert_eq!(graph.set_current(7), Some((Some(1), 7)));
        graph.update();
        assert_eq!(loaded(&graph), vec![7]);
        // Leaving every region keeps it current.
        enter(&mut graph, &[]);
        graph.update();
        assert_eq!(graph.current(), Some(7));
    }

    #[test]
    fn set_current_holds_until_another_region_is_entered() {
        let mut graph = tower();
        graph.link(1, 9).unwrap();
        enter(&mut graph, &[1]);
        assert_eq!(graph.set_current(9), Some((Some(1), 9)));
        assert_eq!(graph.set_current(9), None);
        // Still inside 1's region: no newly entered room, so 9 stays.
        assert_eq!(enter(&mut graph, &[1]), None);
        assert_eq!(enter(&mut graph, &[]), None);
        assert_eq!(enter(&mut graph, &[3]), Some((Some(9), 3)));
        assert_eq!(graph.set_current(42), None);
    }

    #[test]
    fn with_rooms_load_only_while_their_room_is_current() {
        let mut graph = RoomGraphCore::new(0);
        graph.link(1, 2).unwrap();
        graph.link(2, 3).unwrap();
        assert!(graph.set_with(1, &[3, 42]));
        enter(&mut graph, &[1]);
        graph.update();
        assert_eq!(loaded(&graph), vec![1, 3]);
        enter(&mut graph, &[3]);
        graph.update();
        assert_eq!(loaded(&graph), vec![3]);
    }

    #[test]
    fn hold_for_extends_but_never_shortens() {
        let mut graph = RoomGraphCore::new(0);
        graph.link(1, 2).unwrap();
        assert!(graph.hold_for(2, 5.0));
        graph.update();
        graph.hold_for(2, 1.0);
        graph.advance(2.0);
        assert!(graph.update().is_empty());
        graph.advance(3.5);
        assert_eq!(update_unloaded(&mut graph), vec![2]);
    }

    #[test]
    fn clear_links_keeps_rooms_and_the_current_room() {
        let mut graph = tower();
        enter(&mut graph, &[2]);
        graph.update();
        graph.clear_links();
        graph.link(1, 2).unwrap();
        graph.update();
        assert_eq!(graph.current(), Some(2));
        assert_eq!(loaded(&graph), vec![1, 2]);
    }

    #[test]
    fn update_without_changes_reports_nothing() {
        let mut graph = tower();
        enter(&mut graph, &[2]);
        graph.update();
        assert!(graph.update().is_empty());
        assert_eq!(enter(&mut graph, &[2]), None);
        assert!(graph.update().is_empty());
    }
}
