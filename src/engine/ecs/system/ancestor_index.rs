//! Reverse index from a node to the tracked keys at or below it.
//!
//! A transform change at `root` affects the tracked components in `root`'s
//! subtree. Instead of walking that subtree on every change, consumers keep
//! this index (node → keys whose nodes are its descendants) and do one
//! lookup per change. Typed component writes such as transform updates do
//! not change it; topology does (adds, removals, attaches, detaches,
//! reparents).
//!
//! Each key remembers the nodes it is marked at, so the index follows the
//! world's topology log (`World::topology_changes_since`) per change: a
//! change at a node re-climbs only the keys at or below it (found through
//! the index itself) and the keys living there. A rocket spawned elsewhere
//! costs a lookup. The index rebuilds from the consumer's `targets` only
//! when invalidated (the tracked set changed) or when the log moved past
//! it, at most once per frame (`begin_frame`); after that a stale index
//! reports false and the caller walks the subtree instead.
//! See docs/bugs/transform-change-fan-out.md.

use std::collections::{HashMap, HashSet};
use std::hash::Hash;

use crate::engine::ecs::{ComponentId, World};

/// Changes patched one at a time up to this many; more rebuild instead.
const PATCH_LIMIT: usize = 4096;

#[derive(Debug)]
struct Tracked {
    /// The nodes the key lives at.
    nodes: Vec<ComponentId>,
    /// The nodes it is marked at in `below`.
    marked: Vec<ComponentId>,
}

#[derive(Debug)]
pub(crate) struct AncestorIndex<K> {
    /// The topology log position the index is current to; `None` until
    /// built, and after `invalidate`.
    cursor: Option<u64>,
    below: HashMap<ComponentId, Vec<K>>,
    keys: HashMap<K, Tracked>,
    /// Node → keys living there.
    at: HashMap<ComponentId, Vec<K>>,
    include_self: bool,
    rebuilt_this_frame: bool,
}

impl<K> Default for AncestorIndex<K> {
    fn default() -> Self {
        Self {
            cursor: None,
            below: HashMap::new(),
            keys: HashMap::new(),
            at: HashMap::new(),
            include_self: false,
            rebuilt_this_frame: false,
        }
    }
}

impl<K: Copy + Eq + Hash> AncestorIndex<K> {
    /// Force a rebuild on next use, e.g. when the tracked set changes.
    pub(crate) fn invalidate(&mut self) {
        self.cursor = None;
    }

    pub(crate) fn is_current(&self, world: &World) -> bool {
        self.cursor == Some(world.topology_cursor())
    }

    /// Allow one rebuild in the new frame.
    pub(crate) fn begin_frame(&mut self) {
        self.rebuilt_this_frame = false;
    }

    /// Make the index usable for `world` if it can: true when it is current,
    /// was patched from the topology log, or was rebuilt here from `targets`
    /// (once per frame). False when it needs a rebuild and this frame's is
    /// spent; then walk the subtree.
    pub(crate) fn refresh<T>(
        &mut self,
        world: &World,
        targets: impl FnOnce() -> T,
        include_self: bool,
    ) -> bool
    where
        T: IntoIterator<Item = (K, Vec<ComponentId>)>,
    {
        if self.is_current(world) {
            return true;
        }
        let same_mode = include_self == self.include_self;
        if let Some(changes) = self
            .cursor
            .and_then(|cursor| world.topology_changes_since(cursor))
            .filter(|changes| changes.len() <= PATCH_LIMIT && same_mode)
        {
            self.patch(world, changes);
            self.cursor = Some(world.topology_cursor());
            return true;
        }
        if self.rebuilt_this_frame {
            crate::engine::update_cpu_profile::transform_count(
                crate::engine::update_cpu_profile::TransformCount::IndexFallbackWalks,
                1,
            );
            return false;
        }
        self.rebuild(world, targets(), include_self);
        self.rebuilt_this_frame = true;
        true
    }

    /// Rebuild from `targets`, one entry per key with every node that key
    /// lives at. Each node's ancestors (all parents, so shared attachments
    /// count) map to the key; with `include_self` the node itself does too.
    pub(crate) fn rebuild(
        &mut self,
        world: &World,
        targets: impl IntoIterator<Item = (K, Vec<ComponentId>)>,
        include_self: bool,
    ) {
        self.below.clear();
        self.keys.clear();
        self.at.clear();
        self.include_self = include_self;
        // Climbed in the targets' order, so `keys_below` lists them in it.
        let mut order = Vec::new();
        for (key, nodes) in targets {
            for &node in &nodes {
                self.at.entry(node).or_default().push(key);
            }
            self.keys
                .entry(key)
                .or_insert_with(|| {
                    order.push(key);
                    Tracked {
                        nodes: Vec::new(),
                        marked: Vec::new(),
                    }
                })
                .nodes
                .extend(nodes);
        }
        let mut stack = Vec::new();
        for key in order {
            self.climb(world, key, &mut stack);
        }
        self.cursor = Some(world.topology_cursor());
        crate::engine::update_cpu_profile::transform_count(
            crate::engine::update_cpu_profile::TransformCount::IndexRebuilds,
            1,
        );
    }

    /// Re-climb the keys a change at each of `changes` may have moved: those
    /// at or below it and those living there.
    fn patch(&mut self, world: &World, changes: &[ComponentId]) {
        let mut seen = HashSet::new();
        let mut affected = Vec::new();
        for &node in changes {
            for &key in self
                .below
                .get(&node)
                .into_iter()
                .chain(self.at.get(&node))
                .flatten()
            {
                if seen.insert(key) {
                    affected.push(key);
                }
            }
        }
        let mut stack = Vec::new();
        for key in affected {
            self.unmark(key);
            self.climb(world, key, &mut stack);
        }
        for &node in changes {
            if world.get_component_record(node).is_none() {
                self.below.remove(&node);
            }
        }
    }

    fn unmark(&mut self, key: K) {
        let Some(tracked) = self.keys.get_mut(&key) else {
            return;
        };
        for node in tracked.marked.drain(..) {
            if let Some(keys) = self.below.get_mut(&node) {
                keys.retain(|&k| k != key);
                if keys.is_empty() {
                    self.below.remove(&node);
                }
            }
        }
    }

    /// Mark `key` at the ancestors of each of its live nodes (and the nodes
    /// themselves with `include_self`).
    fn climb(&mut self, world: &World, key: K, stack: &mut Vec<ComponentId>) {
        let Self {
            below,
            keys,
            include_self,
            ..
        } = self;
        let Some(tracked) = keys.get_mut(&key) else {
            return;
        };
        let Tracked { nodes, marked } = tracked;
        for &node in nodes.iter() {
            if world.get_component_record(node).is_none() {
                continue;
            }
            if *include_self && !mark(below, marked, node, key) {
                continue;
            }
            stack.extend(world.parents_of(node));
            while let Some(ancestor) = stack.pop() {
                // A node already marked for this key had its ancestors
                // climbed then; a key's marks are made together.
                if mark(below, marked, ancestor, key) {
                    stack.extend(world.parents_of(ancestor));
                }
            }
        }
    }

    /// Keys whose nodes are in `node`'s subtree (including `node` itself
    /// only if the index was built with `include_self`).
    pub(crate) fn keys_below(&self, node: ComponentId) -> &[K] {
        self.below.get(&node).map_or(&[], Vec::as_slice)
    }
}

fn mark<K: Copy + PartialEq>(
    below: &mut HashMap<ComponentId, Vec<K>>,
    marked: &mut Vec<ComponentId>,
    node: ComponentId,
    key: K,
) -> bool {
    let keys = below.entry(node).or_default();
    if keys.last() == Some(&key) {
        return false;
    }
    keys.push(key);
    marked.push(node);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::ecs::component::TransformComponent;

    #[test]
    fn maps_ancestors_to_keys_and_rebuilds_after_reparent() {
        let mut world = World::default();
        let [root, arm, hand, other] =
            [(); 4].map(|_| world.add_component(TransformComponent::new()));
        world.add_child(root, arm).unwrap();
        world.add_child(arm, hand).unwrap();

        let mut index = AncestorIndex::default();
        index.rebuild(&world, [(7u32, vec![hand])], false);
        assert_eq!(index.keys_below(root), &[7]);
        assert_eq!(index.keys_below(arm), &[7]);
        assert!(index.keys_below(hand).is_empty());
        assert!(index.keys_below(other).is_empty());

        index.rebuild(&world, [(7u32, vec![hand, arm])], true);
        assert_eq!(index.keys_below(hand), &[7]);
        assert_eq!(index.keys_below(root), &[7]);

        assert!(index.is_current(&world));
        world.set_parent(hand, Some(other)).unwrap();
        assert!(!index.is_current(&world));
        index.rebuild(&world, [(7u32, vec![hand])], false);
        assert_eq!(index.keys_below(other), &[7]);
        assert!(index.keys_below(arm).is_empty());
    }

    #[test]
    fn refresh_rebuilds_at_most_once_per_frame() {
        let mut world = World::default();
        let [root, child] = [(); 2].map(|_| world.add_component(TransformComponent::new()));
        let mut index = AncestorIndex::default();
        let targets = || [(1u32, vec![child])];
        assert!(index.refresh(&world, targets, false));
        // A changed tracked set needs a rebuild, and this frame's is spent.
        index.invalidate();
        world.add_child(root, child).unwrap();
        assert!(!index.refresh(&world, targets, false));
        index.begin_frame();
        assert!(index.refresh(&world, targets, false));
        assert_eq!(index.keys_below(root), &[1]);
    }

    #[test]
    fn topology_changes_patch_without_a_rebuild() {
        let mut world = World::default();
        let [scene, body, arm, hand, light, other] =
            [(); 6].map(|_| world.add_component(TransformComponent::new()));
        world.add_child(scene, body).unwrap();
        world.add_child(body, arm).unwrap();
        world.add_child(arm, hand).unwrap();
        world.add_child(scene, light).unwrap();
        let mut index = AncestorIndex::default();
        let targets = [(1u32, vec![hand]), (2u32, vec![light])];
        assert!(index.refresh(&world, || targets.clone(), false));
        let fail = || -> Vec<(u32, Vec<ComponentId>)> { panic!("patched, not rebuilt") };

        // Unrelated churn: a spawned root and its removal.
        let rocket = world.add_component(TransformComponent::new());
        let flame = world.add_component(TransformComponent::new());
        world.add_child(rocket, flame).unwrap();
        world.remove_component_subtree(rocket).unwrap();
        assert!(index.refresh(&world, fail, false));
        assert_eq!(index.keys_below(scene), &[1, 2]);

        // The arm moves to another root, taking the hand with it.
        world.set_parent(arm, Some(other)).unwrap();
        assert!(index.refresh(&world, fail, false));
        assert_eq!(index.keys_below(scene), &[2]);
        assert!(index.keys_below(body).is_empty());
        assert_eq!(index.keys_below(other), &[1]);
        assert_eq!(index.keys_below(arm), &[1]);

        // A tracked node moving on its own, then the root above it gaining a parent.
        world.set_parent(light, Some(hand)).unwrap();
        world.set_parent(other, Some(scene)).unwrap();
        assert!(index.refresh(&world, fail, false));
        let mut below_scene = index.keys_below(scene).to_vec();
        below_scene.sort();
        assert_eq!(below_scene, [1, 2]);
        assert_eq!(index.keys_below(hand), &[2]);
        assert!(index.keys_below(light).is_empty());

        // Removing the tracked node's subtree leaves nothing marked.
        world.remove_component_subtree(arm).unwrap();
        assert!(index.refresh(&world, fail, false));
        assert!(index.keys_below(scene).is_empty());
        assert!(index.keys_below(other).is_empty());
    }
}
