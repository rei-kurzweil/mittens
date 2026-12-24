//! PathConstraint bindings (docs/task/path-and-path-constraint.md).
use super::{ComponentId, Value, World, arg_bool, arg_component_ref, arg_f32, val_as_f32};
use crate::engine::ecs::component::PathConstraintComponent;

pub(super) fn create(world: &mut World, ctor: Option<&str>, args: &[Value]) -> Result<ComponentId, String> {
    let id = world.add_component(PathConstraintComponent::new());
    if let Some(method) = ctor {
        apply(world, id, method, args)?;
    }
    Ok(id)
}

/// `path(path)`, `at(s)`, `max_speed(m/s)`, `accel(m/s^2)`, `brake(m/s^2)`,
/// `contacts([z, ...])` (offsets along the body's +Z that sit on the path),
/// `follow(lead, offset)`, `enabled(bool)`.
pub(super) fn apply(world: &mut World, id: ComponentId, method: &str, args: &[Value]) -> Result<(), String> {
    let reference = match method {
        "path" => Some(arg_component_ref(world, args, 0)?),
        "follow" => Some(arg_component_ref(world, args, 0)?),
        _ => None,
    };
    let constraint = world
        .get_component_by_id_as_mut::<PathConstraintComponent>(id)
        .ok_or("PathConstraint: not a path constraint")?;
    match method {
        "path" => constraint.path = reference,
        "follow" => {
            let offset = match args.get(1) {
                Some(value) => val_as_f32(value)? as f64,
                None => 0.0,
            };
            constraint.follow = reference.map(|lead| (lead, offset));
        }
        "at" => constraint.s = arg_f32(args, 0)? as f64,
        "max_speed" => constraint.max_speed = arg_f32(args, 0)?.max(0.0),
        "accel" => constraint.accel = arg_f32(args, 0)?.max(0.0),
        "brake" => constraint.brake = arg_f32(args, 0)?.max(0.0),
        "contacts" => {
            let Some(Value::Array(values)) = args.first() else {
                return Err("PathConstraint.contacts: expected a list of offsets".into());
            };
            constraint.contacts = values.iter().map(val_as_f32).collect::<Result<_, _>>()?;
        }
        "enabled" => constraint.enabled = arg_bool(args, 0)?,
        _ => return Err(format!("PathConstraint: unknown builder '{method}'")),
    }
    Ok(())
}
