//! The session heap (meowbyte slice B): objects in slots addressed by
//! [`Handle`] (index + generation), freed by mark and sweep. The roots are
//! what the session keeps: module slots, retained callbacks, component
//! fields and interned strings.
//!
//! Collection is incremental (`step`): each call does a bounded slice of
//! marking or sweeping, so no single callback pays for a whole collection.
//! Steps run only between callbacks, when no register is live. While a
//! collection is marking, scripts keep mutating the heap, so every store of
//! a reference into a heap object goes through [`Heap::barrier`], which
//! marks the stored object (an insertion barrier). Objects allocated during
//! a collection start marked, and the roots are scanned again before
//! sweeping.
//!
//! The heap belongs to one session and moves with it (a session may run on
//! a worker thread), so it needs no locks and no reference counts; cycles
//! (a table holding a handler that captures the table) are collected.
use std::collections::HashMap;
use std::sync::Arc;

use super::chunk::Proto;
use super::value::{Handle, VmValue};

#[derive(Debug, Clone)]
pub enum HeapObject {
    Str(Box<str>),
    Table(HashMap<Box<str>, VmValue>),
    Array(Vec<VmValue>),
    Upvalue(Upvalue),
    Closure(Closure),
    /// A component tree; its values are already plain host data.
    Tree(Box<crate::object::MaterializedCE>),
    Opaque(crate::object::Value),
}

/// A captured local. While its frame runs it is `Open` (an absolute index
/// into the session's register file); `CLOSE` copies the value out and the
/// upvalue becomes `Closed`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Upvalue {
    Open(usize),
    Closed(VmValue),
}

#[derive(Debug, Clone)]
pub struct Closure {
    pub proto: Arc<Proto>,
    /// The module whose slots the closure's code reads and writes.
    pub module: u32,
    /// Handles of `HeapObject::Upvalue`s, one per `proto.upvalues` entry.
    pub upvalues: Vec<Handle>,
}

#[derive(Debug, Default)]
struct Slot {
    generation: u32,
    marked: bool,
    object: Option<HeapObject>,
}

/// Where an incremental collection is.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum Phase {
    #[default]
    Idle,
    Marking,
    /// Sweeping slots from this index on.
    Sweeping(usize),
}

#[derive(Debug, Default)]
pub struct Heap {
    slots: Vec<Slot>,
    free: Vec<u32>,
    interned: HashMap<Box<str>, Handle>,
    component_types: Vec<Box<str>>,
    component_type_ids: HashMap<Box<str>, u32>,
    live: usize,
    /// Allocations since the last collection, and how many objects survived
    /// it: `should_collect` paces collections by growth, not by call.
    allocated_since_collect: usize,
    live_after_collect: usize,
    /// Allocations since the last `step`, to pace marking with allocation.
    allocated_since_step: usize,
    phase: Phase,
    /// Marked objects whose references are not scanned yet.
    gray: Vec<Handle>,
}

impl Heap {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn alloc(&mut self, object: HeapObject) -> Handle {
        self.live += 1;
        self.allocated_since_collect += 1;
        self.allocated_since_step += 1;
        let handle = if let Some(index) = self.free.pop() {
            let slot = &mut self.slots[index as usize];
            slot.object = Some(object);
            Handle { index, generation: slot.generation }
        } else {
            let index = u32::try_from(self.slots.len()).expect("heap slot index overflow");
            self.slots.push(Slot { generation: 0, marked: false, object: Some(object) });
            Handle { index, generation: 0 }
        };
        // During a collection a new object survives it: while marking it is
        // born marked (and what it already holds is marked too); while
        // sweeping, only slots the sweep has yet to reach keep a mark, which
        // the sweep then clears.
        let marked = match self.phase {
            Phase::Idle => false,
            Phase::Marking => true,
            Phase::Sweeping(cursor) => handle.index as usize >= cursor,
        };
        self.slots[handle.index as usize].marked = marked;
        if self.phase == Phase::Marking {
            self.trace(handle);
        }
        handle
    }

    /// The write barrier: call when `value` is stored into a heap object
    /// (table field, array item, closed upvalue). While marking, the stored
    /// object is marked so the collector can't miss it.
    pub fn barrier(&mut self, value: VmValue) {
        if self.phase == Phase::Marking
            && let Some(handle) = value.handle()
        {
            self.shade(handle);
        }
    }

    /// Mark `handle` and queue it for scanning, if it isn't marked yet.
    fn shade(&mut self, handle: Handle) {
        let Some(slot) = self.slots.get_mut(handle.index as usize) else { return };
        if slot.generation == handle.generation && !slot.marked && slot.object.is_some() {
            slot.marked = true;
            self.gray.push(handle);
        }
    }

    /// Mark what `handle` refers to.
    fn trace(&mut self, handle: Handle) {
        let children: Vec<Handle> = match self.get(handle) {
            Some(HeapObject::Table(fields)) => fields.values().filter_map(VmValue::handle).collect(),
            Some(HeapObject::Array(items)) => items.iter().filter_map(VmValue::handle).collect(),
            Some(HeapObject::Upvalue(Upvalue::Closed(value))) => value.handle().into_iter().collect(),
            Some(HeapObject::Closure(closure)) => closure.upvalues.clone(),
            _ => return,
        };
        for child in children {
            self.shade(child);
        }
    }

    fn shade_roots(&mut self, roots: Vec<VmValue>) {
        for root in roots {
            if let Some(handle) = root.handle() {
                self.shade(handle);
            }
        }
        let interned: Vec<Handle> = self.interned.values().copied().collect();
        for handle in interned {
            self.shade(handle);
        }
    }

    /// One slice of incremental collection: about `budget` objects marked or
    /// slots swept (more when the program allocated a lot since the last
    /// step, so collection keeps up). Starts a collection when the heap has
    /// grown enough (`should_collect`). Call only between callbacks.
    /// `roots` is asked for at the start of marking and again before
    /// sweeping. Returns true while a collection is in progress.
    pub fn step(&mut self, budget: usize, roots: &mut dyn FnMut() -> Vec<VmValue>) -> bool {
        self.step_until(budget, None, roots)
    }

    /// Whether allocation has outrun collection: the heap holds more than 3x
    /// what survived the last collection. Then steps ignore their deadline.
    pub fn behind(&self) -> bool {
        self.live > 3 * self.live_after_collect.max(8192)
    }

    /// `step`, also stopping at `deadline` (checked every 64 units of
    /// work), so one step's time stays bounded.
    pub fn step_until(
        &mut self,
        budget: usize,
        deadline: Option<std::time::Instant>,
        roots: &mut dyn FnMut() -> Vec<VmValue>,
    ) -> bool {
        let mut budget = budget + 2 * std::mem::take(&mut self.allocated_since_step);
        let mut work = 0usize;
        let mut out_of_time = move || {
            work += 1;
            work % 64 == 0 && deadline.is_some_and(|deadline| std::time::Instant::now() >= deadline)
        };
        loop {
            match self.phase {
                Phase::Idle => {
                    if !self.should_collect() {
                        return false;
                    }
                    self.phase = Phase::Marking;
                    let roots = roots();
                    self.shade_roots(roots);
                }
                Phase::Marking => {
                    while budget > 0 {
                        let Some(handle) = self.gray.pop() else { break };
                        self.trace(handle);
                        budget -= 1;
                        if out_of_time() {
                            return true;
                        }
                    }
                    if budget == 0 {
                        return true;
                    }
                    // Roots changed while scripts ran; anything newly
                    // reachable from them must be marked before sweeping.
                    let roots = roots();
                    self.shade_roots(roots);
                    if self.gray.is_empty() {
                        self.phase = Phase::Sweeping(0);
                    }
                }
                Phase::Sweeping(cursor) => {
                    let limit = (cursor + budget.max(1)).min(self.slots.len());
                    let mut freed = 0;
                    let mut end = cursor;
                    while end < limit {
                        if out_of_time() {
                            break;
                        }
                        let index = end;
                        end += 1;
                        let slot = &mut self.slots[index];
                        if slot.marked {
                            slot.marked = false;
                        } else if slot.object.take().is_some() {
                            slot.generation = slot.generation.wrapping_add(1);
                            self.free.push(index as u32);
                            freed += 1;
                        }
                    }
                    self.live -= freed;
                    if end < self.slots.len() {
                        self.phase = Phase::Sweeping(end);
                        return true;
                    }
                    self.phase = Phase::Idle;
                    self.allocated_since_collect = 0;
                    self.live_after_collect = self.live;
                    return false;
                }
            }
        }
    }

    /// The object, or `None` for a handle to a freed slot.
    pub fn get(&self, handle: Handle) -> Option<&HeapObject> {
        let slot = self.slots.get(handle.index as usize)?;
        (slot.generation == handle.generation).then_some(())?;
        slot.object.as_ref()
    }

    pub fn get_mut(&mut self, handle: Handle) -> Option<&mut HeapObject> {
        let slot = self.slots.get_mut(handle.index as usize)?;
        (slot.generation == handle.generation).then_some(())?;
        slot.object.as_mut()
    }

    /// One shared, never-freed string per distinct text (constants, field
    /// names, symbols).
    pub fn intern(&mut self, text: &str) -> Handle {
        if let Some(handle) = self.interned.get(text) {
            return *handle;
        }
        let handle = self.alloc(HeapObject::Str(text.into()));
        self.interned.insert(text.into(), handle);
        handle
    }

    pub fn string(&self, handle: Handle) -> Option<&str> {
        match self.get(handle)? {
            HeapObject::Str(text) => Some(text),
            _ => None,
        }
    }

    /// A small id for a component type name, for `VmValue::Component`.
    pub fn component_type_id(&mut self, name: &str) -> u32 {
        if let Some(id) = self.component_type_ids.get(name) {
            return *id;
        }
        let id = self.component_types.len() as u32;
        self.component_types.push(name.into());
        self.component_type_ids.insert(name.into(), id);
        id
    }

    pub fn component_type(&self, id: u32) -> &str {
        self.component_types.get(id as usize).map_or("Component", |name| name)
    }

    pub fn live_objects(&self) -> usize {
        self.live
    }

    /// The collection phase, for diagnostics.
    pub fn phase_name(&self) -> String {
        match self.phase {
            Phase::Idle => "idle".into(),
            Phase::Marking => format!("marking ({} queued)", self.gray.len()),
            Phase::Sweeping(cursor) => format!("sweeping ({cursor}/{} slots)", self.slots.len()),
        }
    }

    /// Collect once allocation since the last collection reaches the size
    /// of what survived it (at least 8192 objects), so a collection's cost
    /// is paid for by as much allocation: amortised, not per callback.
    pub fn should_collect(&self) -> bool {
        self.allocated_since_collect >= self.live_after_collect.max(8192)
    }

    /// Mark everything reachable from `roots` (and interned strings), free
    /// the rest, all at once. Returns how many objects were freed. Call only
    /// between callbacks: registers are not roots. An incremental collection
    /// in progress is abandoned (its marks cleared) first.
    pub fn collect(&mut self, roots: impl IntoIterator<Item = VmValue>) -> usize {
        if self.phase != Phase::Idle {
            for slot in &mut self.slots {
                slot.marked = false;
            }
            self.gray.clear();
            self.phase = Phase::Idle;
        }
        let mut pending: Vec<Handle> = roots.into_iter().filter_map(|value| value.handle()).collect();
        pending.extend(self.interned.values().copied());
        while let Some(handle) = pending.pop() {
            let Some(slot) = self.slots.get_mut(handle.index as usize) else { continue };
            if slot.generation != handle.generation || slot.marked {
                continue;
            }
            slot.marked = true;
            match &slot.object {
                Some(HeapObject::Table(fields)) => {
                    pending.extend(fields.values().filter_map(VmValue::handle));
                }
                Some(HeapObject::Array(items)) => {
                    pending.extend(items.iter().filter_map(VmValue::handle));
                }
                Some(HeapObject::Upvalue(Upvalue::Closed(value))) => pending.extend(value.handle()),
                Some(HeapObject::Closure(closure)) => pending.extend(closure.upvalues.iter().copied()),
                Some(
                    HeapObject::Str(_)
                    | HeapObject::Upvalue(Upvalue::Open(_))
                    | HeapObject::Tree(_)
                    | HeapObject::Opaque(_),
                )
                | None => {}
            }
        }
        let mut freed = 0;
        for (index, slot) in self.slots.iter_mut().enumerate() {
            if slot.marked {
                slot.marked = false;
            } else if slot.object.take().is_some() {
                slot.generation = slot.generation.wrapping_add(1);
                self.free.push(index as u32);
                freed += 1;
            }
        }
        self.live -= freed;
        self.allocated_since_collect = 0;
        self.live_after_collect = self.live;
        freed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(heap: &mut Heap, fields: &[(&str, VmValue)]) -> Handle {
        heap.alloc(HeapObject::Table(
            fields.iter().map(|(key, value)| ((*key).into(), *value)).collect(),
        ))
    }

    #[test]
    fn unreachable_objects_are_freed_and_their_handles_go_stale() {
        let mut heap = Heap::new();
        let kept = heap.alloc(HeapObject::Array(vec![VmValue::Number(1.0)]));
        let dropped = heap.alloc(HeapObject::Array(Vec::new()));
        assert_eq!(heap.collect([VmValue::Array(kept)]), 1);
        assert!(heap.get(kept).is_some());
        assert!(heap.get(dropped).is_none(), "a freed slot's old handle is stale");
        let reused = heap.alloc(HeapObject::Array(Vec::new()));
        assert_eq!(reused.index, dropped.index, "the free slot is reused");
        assert_ne!(reused.generation, dropped.generation);
        assert!(heap.get(dropped).is_none(), "the old handle stays stale after reuse");
    }

    #[test]
    fn reachability_follows_tables_arrays_closures_and_upvalues() {
        let mut heap = Heap::new();
        let leaf = heap.alloc(HeapObject::Str("leaf".into()));
        let cell = heap.alloc(HeapObject::Upvalue(Upvalue::Closed(VmValue::Str(leaf))));
        let closure = heap.alloc(HeapObject::Closure(Closure {
            proto: Arc::new(Proto::new("f", 0)),
            module: 0,
            upvalues: vec![cell],
        }));
        let array = heap.alloc(HeapObject::Array(vec![VmValue::Function(closure)]));
        let root = table(&mut heap, &[("items", VmValue::Array(array))]);
        assert_eq!(heap.collect([VmValue::Table(root)]), 0);
        assert_eq!(heap.live_objects(), 5);
        assert_eq!(heap.collect([]), 5);
        assert_eq!(heap.live_objects(), 0);
    }

    #[test]
    fn cycles_are_collected() {
        // A state table holding a closure whose upvalue holds the table.
        let mut heap = Heap::new();
        let state = table(&mut heap, &[]);
        let cell = heap.alloc(HeapObject::Upvalue(Upvalue::Closed(VmValue::Table(state))));
        let handler = heap.alloc(HeapObject::Closure(Closure {
            proto: Arc::new(Proto::new("handler", 0)),
            module: 0,
            upvalues: vec![cell],
        }));
        if let Some(HeapObject::Table(fields)) = heap.get_mut(state) {
            fields.insert("on_tick".into(), VmValue::Function(handler));
        }
        assert_eq!(heap.collect([VmValue::Table(state)]), 0);
        assert_eq!(heap.collect([]), 3, "the cycle is freed once unreachable");
    }

    /// Run steps of `budget` until the collection finishes.
    fn finish(heap: &mut Heap, budget: usize, roots: &[VmValue]) {
        let mut roots = || roots.to_vec();
        while heap.step(budget, &mut roots) {}
    }

    /// Make the heap due for a collection.
    fn make_due(heap: &mut Heap) {
        heap.allocated_since_collect = heap.live_after_collect.max(8192);
    }

    #[test]
    fn small_incremental_steps_free_what_a_full_collection_would() {
        let mut heap = Heap::new();
        let kept: Vec<Handle> = (0..50).map(|i| heap.alloc(HeapObject::Array(vec![VmValue::Number(i as f64)]))).collect();
        let root = heap.alloc(HeapObject::Array(kept.iter().map(|handle| VmValue::Array(*handle)).collect()));
        let dropped: Vec<Handle> = (0..30).map(|_| heap.alloc(HeapObject::Array(Vec::new()))).collect();
        make_due(&mut heap);
        heap.allocated_since_step = 0;
        let roots = [VmValue::Array(root)];
        let mut steps = 0;
        let mut roots_fn = || roots.to_vec();
        while heap.step(3, &mut roots_fn) {
            steps += 1;
        }
        assert!(steps > 10, "the collection was spread over {steps} steps");
        assert!(kept.iter().all(|handle| heap.get(*handle).is_some()));
        assert!(dropped.iter().all(|handle| heap.get(*handle).is_none()));
        assert_eq!(heap.live_objects(), 51);
    }

    #[test]
    fn a_step_past_its_deadline_stops_early_and_the_collection_still_finishes() {
        let mut heap = Heap::new();
        let kept = heap.alloc(HeapObject::Array(Vec::new()));
        let dropped: Vec<Handle> = (0..1000).map(|_| heap.alloc(HeapObject::Array(Vec::new()))).collect();
        make_due(&mut heap);
        heap.allocated_since_step = 0;
        let roots = [VmValue::Array(kept)];
        let mut roots_fn = || roots.to_vec();
        let mut steps = 0;
        // A deadline already passed: each step does at most 64 units of work.
        while heap.step_until(100_000, Some(std::time::Instant::now()), &mut roots_fn) {
            steps += 1;
        }
        assert!(steps >= 1000 / 64, "the collection was spread over {steps} steps");
        assert!(heap.get(kept).is_some());
        assert!(dropped.iter().all(|handle| heap.get(*handle).is_none()));
        assert_eq!(heap.live_objects(), 1);
    }

    #[test]
    fn the_barrier_keeps_an_object_moved_into_a_marked_table() {
        let mut heap = Heap::new();
        let holder = table(&mut heap, &[]);
        let moved = heap.alloc(HeapObject::Array(Vec::new()));
        let source = heap.alloc(HeapObject::Array(vec![VmValue::Array(moved)]));
        make_due(&mut heap);
        heap.allocated_since_step = 0;
        // The gray stack pops the holder first: it is scanned (still empty)
        // before the move, and `source` only after it.
        let roots = [VmValue::Array(source), VmValue::Table(holder)];
        let mut roots_fn = || roots.to_vec();
        heap.step(1, &mut roots_fn);
        assert_eq!(heap.phase, Phase::Marking);
        // A script moves `moved` into the holder and drops it from `source`.
        heap.barrier(VmValue::Array(moved));
        if let Some(HeapObject::Table(fields)) = heap.get_mut(holder) {
            fields.insert("item".into(), VmValue::Array(moved));
        }
        if let Some(HeapObject::Array(items)) = heap.get_mut(source) {
            items.clear();
        }
        finish(&mut heap, 1, &roots);
        assert!(heap.get(moved).is_some(), "the barrier marked the moved object");
    }

    #[test]
    fn objects_allocated_during_a_collection_survive_it() {
        let mut heap = Heap::new();
        let _garbage: Vec<Handle> = (0..20).map(|_| heap.alloc(HeapObject::Array(Vec::new()))).collect();
        make_due(&mut heap);
        heap.allocated_since_step = 0;
        let mut roots_fn = || Vec::<VmValue>::new();
        heap.step(1, &mut roots_fn);
        let during_marking = heap.alloc(HeapObject::Array(Vec::new()));
        heap.allocated_since_step = 0;
        while heap.phase == Phase::Marking {
            heap.step(1, &mut roots_fn);
        }
        let during_sweep = heap.alloc(HeapObject::Array(Vec::new()));
        heap.allocated_since_step = 0;
        while heap.step(1, &mut roots_fn) {}
        assert!(heap.get(during_marking).is_some());
        assert!(heap.get(during_sweep).is_some());
        // Unreferenced, they go in the next collection.
        assert_eq!(heap.collect([]), 2);
    }

    #[test]
    fn interned_strings_are_shared_and_kept() {
        let mut heap = Heap::new();
        let a = heap.intern("speed");
        assert_eq!(heap.intern("speed"), a);
        assert_eq!(heap.collect([]), 0);
        assert_eq!(heap.string(a), Some("speed"));
    }
}
