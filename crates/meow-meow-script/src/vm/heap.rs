//! The session heap (meowbyte slice B): objects in slots addressed by
//! [`Handle`] (index + generation), freed by mark and sweep between
//! callbacks, when no register is live. The roots are what the session
//! keeps: module slots, retained callbacks and interned strings.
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
}

impl Heap {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn alloc(&mut self, object: HeapObject) -> Handle {
        self.live += 1;
        self.allocated_since_collect += 1;
        if let Some(index) = self.free.pop() {
            let slot = &mut self.slots[index as usize];
            slot.object = Some(object);
            return Handle { index, generation: slot.generation };
        }
        let index = u32::try_from(self.slots.len()).expect("heap slot index overflow");
        self.slots.push(Slot { generation: 0, marked: false, object: Some(object) });
        Handle { index, generation: 0 }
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

    /// Collect once allocation since the last collection reaches the size
    /// of what survived it (at least 8192 objects), so a collection's cost
    /// is paid for by as much allocation: amortised, not per callback.
    pub fn should_collect(&self) -> bool {
        self.allocated_since_collect >= self.live_after_collect.max(8192)
    }

    /// Mark everything reachable from `roots` (and interned strings), free
    /// the rest. Returns how many objects were freed. Call only between
    /// callbacks: registers are not roots.
    pub fn collect(&mut self, roots: impl IntoIterator<Item = VmValue>) -> usize {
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

    #[test]
    fn interned_strings_are_shared_and_kept() {
        let mut heap = Heap::new();
        let a = heap.intern("speed");
        assert_eq!(heap.intern("speed"), a);
        assert_eq!(heap.collect([]), 0);
        assert_eq!(heap.string(a), Some("speed"));
    }
}
