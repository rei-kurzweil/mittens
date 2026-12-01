//! Values crossing between the VM and the host (meowbyte slice B). Values
//! leave as plain data, as the tree walker's `Value::detached` does: heap
//! tables and arrays become `Value::Map` and `Value::Array`. Values arriving
//! from the host move onto the VM heap.
use std::collections::HashMap;

use super::heap::{Heap, HeapObject};
use super::value::{Handle, VmValue};
use crate::object::{Object, Value};

/// A plain copy of `value` for the host. A table or array that contains
/// itself is cut with `null` where it repeats. Functions can't cross.
pub fn to_host(heap: &Heap, value: VmValue) -> Result<Value, String> {
    to_host_inner(heap, value, &mut Vec::new())
}

fn to_host_inner(heap: &Heap, value: VmValue, stack: &mut Vec<Handle>) -> Result<Value, String> {
    let stale = || "stale heap handle".to_string();
    Ok(match value {
        VmValue::Null => Value::Null,
        VmValue::Bool(value) => Value::Bool(value),
        VmValue::Number(value) => Value::Number(value),
        VmValue::Dimension { value, unit } => Value::Dimension { value, unit },
        VmValue::Vec2(lanes) => Value::Array(lanes.iter().map(|&v| Value::Number(v as f64)).collect()),
        VmValue::Vec3(lanes) => Value::Array(lanes.iter().map(|&v| Value::Number(v as f64)).collect()),
        VmValue::TypeTag(tag) => Value::TypeTag(tag),
        VmValue::Component { handle, kind } => Value::ComponentObject {
            id: handle,
            component_type: heap.component_type(kind).to_string(),
        },
        VmValue::Builtin(builtin) => Value::Identifier(builtin.name().to_string()),
        VmValue::Str(handle) => Value::String(heap.string(handle).ok_or_else(stale)?.to_string()),
        VmValue::Symbol(handle) => Value::Identifier(heap.string(handle).ok_or_else(stale)?.to_string()),
        VmValue::Table(handle) | VmValue::Array(handle) => {
            if stack.contains(&handle) {
                return Ok(Value::Null);
            }
            stack.push(handle);
            let plain = match heap.get(handle).ok_or_else(stale)? {
                HeapObject::Table(fields) => Value::Map(
                    fields
                        .iter()
                        .map(|(key, value)| Ok((key.to_string(), to_host_inner(heap, *value, stack)?)))
                        .collect::<Result<_, String>>()?,
                ),
                HeapObject::Array(items) => Value::Array(
                    items
                        .iter()
                        .map(|item| to_host_inner(heap, *item, stack))
                        .collect::<Result<_, _>>()?,
                ),
                other => return Err(format!("expected a table or array, found {other:?}")),
            };
            stack.pop();
            plain
        }
        VmValue::Function(_) => return Err("a function cannot be passed to the host".into()),
        VmValue::Tree(handle) => match heap.get(handle).ok_or_else(stale)? {
            HeapObject::Tree(tree) => Value::ComponentExpr(tree.clone()),
            other => return Err(format!("expected a component tree, found {other:?}")),
        },
        VmValue::Opaque(handle) => match heap.get(handle).ok_or_else(stale)? {
            HeapObject::Opaque(value) => value.clone(),
            other => return Err(format!("expected an opaque value, found {other:?}")),
        },
    })
}

/// `value` from the host as a VM value: strings, tables and arrays are
/// allocated on the heap; values the VM doesn't model become `Opaque`.
pub fn from_host(heap: &mut Heap, value: Value) -> VmValue {
    match value {
        Value::Null => VmValue::Null,
        Value::Bool(value) => VmValue::Bool(value),
        Value::Number(value) => VmValue::Number(value),
        Value::Dimension { value, unit } => VmValue::Dimension { value, unit },
        Value::TypeTag(tag) => VmValue::TypeTag(tag),
        Value::String(text) => VmValue::Str(heap.alloc(HeapObject::Str(text.into()))),
        Value::Identifier(name) => VmValue::Symbol(heap.intern(&name)),
        Value::ComponentObject { id, component_type } => VmValue::Component {
            handle: id,
            kind: heap.component_type_id(&component_type),
        },
        Value::Array(items) => {
            let items = items.into_iter().map(|item| from_host(heap, item)).collect();
            VmValue::Array(heap.alloc(HeapObject::Array(items)))
        }
        Value::Map(fields) => table(heap, fields),
        Value::ComponentExpr(tree) => VmValue::Tree(heap.alloc(HeapObject::Tree(tree))),
        // The tree walker's heap objects, copied.
        Value::Object(id) => match id.get() {
            Some(Object::Map(fields)) => table(heap, fields),
            Some(Object::Array(items)) => {
                let items = items.into_iter().map(|item| from_host(heap, item)).collect();
                VmValue::Array(heap.alloc(HeapObject::Array(items)))
            }
            None => VmValue::Null,
        },
        other => VmValue::Opaque(heap.alloc(HeapObject::Opaque(other))),
    }
}

fn table(heap: &mut Heap, fields: HashMap<String, Value>) -> VmValue {
    let fields = fields
        .into_iter()
        .map(|(key, value)| (key.into_boxed_str(), from_host(heap, value)))
        .collect();
    VmValue::Table(heap.alloc(HeapObject::Table(fields)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::ComponentHandle;

    #[test]
    fn plain_values_round_trip() {
        let mut heap = Heap::new();
        let original = Value::Map(HashMap::from([
            ("name".to_string(), Value::String("panel".into())),
            ("size".to_string(), Value::Array(vec![Value::Number(1.0), Value::Number(2.0)])),
            ("mode".to_string(), Value::Identifier("fill".into())),
            (
                "target".to_string(),
                Value::ComponentObject {
                    id: ComponentHandle::from_raw(7),
                    component_type: "Transform".into(),
                },
            ),
        ]));
        let vm = from_host(&mut heap, original.clone());
        assert_eq!(to_host(&heap, vm).unwrap(), original);
    }

    #[test]
    fn a_table_that_contains_itself_is_cut() {
        let mut heap = Heap::new();
        let handle = heap.alloc(HeapObject::Table(HashMap::new()));
        if let Some(HeapObject::Table(fields)) = heap.get_mut(handle) {
            fields.insert("me".into(), VmValue::Table(handle));
        }
        let plain = to_host(&heap, VmValue::Table(handle)).unwrap();
        assert_eq!(plain, Value::Map(HashMap::from([("me".to_string(), Value::Null)])));
    }

    #[test]
    fn unmodelled_values_cross_unchanged_and_functions_do_not() {
        let mut heap = Heap::new();
        let tag = Value::RecordType(crate::types::RecordType(Default::default()));
        let vm = from_host(&mut heap, tag.clone());
        assert!(matches!(vm, VmValue::Opaque(_)));
        assert_eq!(to_host(&heap, vm).unwrap(), tag);
        let closure = heap.alloc(HeapObject::Array(Vec::new()));
        assert!(to_host(&heap, VmValue::Function(closure)).is_err());
    }
}
