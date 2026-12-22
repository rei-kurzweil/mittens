//! `Ragdoll` (docs/draft/particle-ragdolls.md): a passive ragdoll for the
//! AvatarControl it is attached under.
//!
//! ```mms
//! let ragdoll = Ragdoll.max_seconds(8.0).floor(ground_y)
//! avatar.attach(ragdoll)
//! ragdoll.launch(velocity)      // every particle, m/s
//! ragdoll.push(chest, [0.0, 0.0, -1.2])
//! if ragdoll.frozen() { ... ragdoll.velocity() ... }
//! ragdoll.grab("left_hand", anchor) // pulled to anchor's world position
//! ragdoll.release(anchor)
//! ragdoll.grab_count()              // hands holding it
//! ragdoll.remove_subtree()      // the written bones go back
//! ```
use crate::engine::ecs::{ComponentId, World, component::RagdollComponent};
use crate::scripting::{MittensBinding, object::Value};
use meow_meow_script as mms;

pub(super) fn configure(component: &mut mms::ComponentBuilder<'_, MittensBinding>) {
    use mms::ValueType as T;
    component.constructor(mms::POSITIONAL_COMPONENT_CONSTRUCTOR, mms::ValueSignature::new(Vec::<T>::new(), T::Component));
    for name in ["max_seconds", "floor", "friction", "damping"] {
        let signature = mms::ValueSignature::new([T::F32], T::Component);
        component
            .constructor(name, signature.clone())
            .builder_call(name, signature);
    }
    for (name, arguments, result) in [
        ("launch", vec![T::Array], T::Null),
        ("push", vec![T::Array, T::Array], T::Null),
        ("set_floor", vec![T::F32], T::Null),
        ("freeze", vec![], T::Null),
        ("frozen", vec![], T::Bool),
        ("velocity", vec![], T::Array),
        ("grab", vec![T::String, T::Any], T::Null),
        ("release", vec![T::Any], T::Null),
        ("grab_count", vec![], T::U32),
    ] {
        super::runtime_config::host_method(
            component,
            "Ragdoll",
            name,
            mms::ValueSignature::new(arguments, result),
        );
    }
}

pub(super) fn construct(method: Option<&str>, args: &[Value]) -> Result<RagdollComponent, String> {
    let mut ragdoll = RagdollComponent::new();
    if let Some(method) = method
        && method != mms::POSITIONAL_COMPONENT_CONSTRUCTOR
    {
        apply(&mut ragdoll, method, args)?;
    }
    Ok(ragdoll)
}

pub(super) fn apply(ragdoll: &mut RagdollComponent, method: &str, args: &[Value]) -> Result<(), String> {
    let [Value::Number(value)] = args else {
        return Err(format!("Ragdoll.{method} expects one number"));
    };
    let value = *value as f32;
    if !value.is_finite() {
        return Err(format!("Ragdoll.{method} expects a finite number"));
    }
    match method {
        "max_seconds" => ragdoll.max_seconds = value.max(0.0),
        "floor" => ragdoll.floor = Some(value),
        "friction" => ragdoll.friction = value.clamp(0.0, 1.0),
        "damping" => ragdoll.damping = value.max(0.0),
        _ => return Err(format!("unknown Ragdoll.{method}")),
    }
    Ok(())
}

pub(super) fn invoke(
    world: &mut World,
    id: ComponentId,
    method: &str,
    args: &[Value],
) -> Result<Value, String> {
    let ragdoll = world
        .get_component_by_id_as_mut::<RagdollComponent>(id)
        .ok_or_else(|| format!("{method}(): not a Ragdoll"))?;
    match (method, args) {
        ("launch", [velocity]) => ragdoll.launch(vec3(velocity, method)?),
        ("push", [point, delta]) => ragdoll.push(vec3(point, method)?, vec3(delta, method)?),
        ("set_floor", [Value::Number(height)]) if height.is_finite() => {
            ragdoll.floor = Some(*height as f32)
        }
        ("freeze", []) => ragdoll.freeze(),
        ("frozen", []) => return Ok(Value::Bool(ragdoll.frozen)),
        ("velocity", []) => {
            return Ok(Value::Array(
                ragdoll.velocity.iter().map(|&v| Value::Number(v as f64)).collect(),
            ));
        }
        ("grab", [Value::String(part), Value::ComponentObject { id: anchor, .. }]) => {
            ragdoll.grab(part, *anchor)?
        }
        ("release", [Value::ComponentObject { id: anchor, .. }]) => ragdoll.release(*anchor),
        ("grab_count", []) => return Ok(Value::Number(ragdoll.grab_count() as f64)),
        _ => return Err(format!("{method}(): unexpected arguments")),
    }
    Ok(Value::Null)
}

fn vec3(value: &Value, method: &str) -> Result<[f32; 3], String> {
    let Value::Array(items) = value else {
        return Err(format!("{method}(): expected [x, y, z]"));
    };
    let [Value::Number(x), Value::Number(y), Value::Number(z)] = items.as_slice() else {
        return Err(format!("{method}(): expected [x, y, z]"));
    };
    let v = [*x as f32, *y as f32, *z as f32];
    if !v.iter().all(|c| c.is_finite()) {
        return Err(format!("{method}(): expected finite numbers"));
    }
    Ok(v)
}
