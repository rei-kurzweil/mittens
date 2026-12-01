//! The VM's value (meowbyte slice B): at most 16 bytes and `Copy`, so a
//! register move never allocates or deep-copies. Numbers, bools, unit values,
//! small vectors, type tags and component handles are immediate; strings,
//! tables, arrays, closures and anything else live in the session [`Heap`]
//! behind a [`Handle`].
//!
//! [`Heap`]: super::heap::Heap
use crate::host::ComponentHandle;
use crate::token::Unit;
use crate::types::TypeTag;

use super::resolve::Builtin;

/// An object in the session heap: a slot index and the slot's generation
/// when the object was allocated, so a handle to a freed slot is detected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Handle {
    pub index: u32,
    pub generation: u32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum VmValue {
    Null,
    Bool(bool),
    Number(f64),
    Dimension { value: f64, unit: Unit },
    Vec2([f32; 2]),
    Vec3([f32; 3]),
    TypeTag(TypeTag),
    /// A live component; `kind` indexes the heap's component type names.
    Component { handle: ComponentHandle, kind: u32 },
    Builtin(Builtin),
    Str(Handle),
    /// A symbolic identifier (an unresolved name used as a flag argument).
    Symbol(Handle),
    Table(Handle),
    Array(Handle),
    Function(Handle),
    /// A component expression's tree (a template until it is registered or
    /// emitted).
    Tree(Handle),
    /// A value the VM carries but doesn't model (record types, event
    /// bindings, component templates, modules), kept as an `mms::Value`.
    Opaque(Handle),
}

impl VmValue {
    /// The heap object this value refers to, if any.
    pub fn handle(&self) -> Option<Handle> {
        match *self {
            VmValue::Str(handle)
            | VmValue::Symbol(handle)
            | VmValue::Table(handle)
            | VmValue::Array(handle)
            | VmValue::Function(handle)
            | VmValue::Tree(handle)
            | VmValue::Opaque(handle) => Some(handle),
            _ => None,
        }
    }

    pub fn truthy(&self) -> bool {
        !matches!(self, VmValue::Null | VmValue::Bool(false))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_fits_in_sixteen_bytes() {
        assert!(
            std::mem::size_of::<VmValue>() <= 16,
            "VmValue grew to {} bytes",
            std::mem::size_of::<VmValue>()
        );
    }

    #[test]
    fn only_null_and_false_are_falsy() {
        assert!(!VmValue::Null.truthy());
        assert!(!VmValue::Bool(false).truthy());
        assert!(VmValue::Number(0.0).truthy());
        assert!(VmValue::Bool(true).truthy());
    }
}
