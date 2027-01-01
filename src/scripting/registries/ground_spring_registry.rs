//! `Spring.ground(radius)`: construction, builders and methods.
use super::{ComponentId, Value, World, arg_f32};
use crate::engine::ecs::component::{SpringComponent, TransformComponent};

pub(super) fn construct(
    world: &mut World,
    ctor: Option<&str>,
    args: &[Value],
) -> Result<ComponentId, String> {
    if ctor != Some("ground") {
        return Err("Spring requires .ground(radius)".into());
    }
    Ok(world.add_component(SpringComponent::ground(arg_f32(args, 0)?)?))
}

pub(super) fn apply(
    spring: &mut SpringComponent,
    method: &str,
    args: &[Value],
) -> Result<(), String> {
    match method {
        "travel" => spring.set_travel(arg_f32(args, 0)?, arg_f32(args, 1)?),
        "bounce" => spring.set_bounce(arg_f32(args, 0)?, arg_f32(args, 1)?),
        _ => Err(format!("Spring: unknown builder '{method}'")),
    }
}

/// `draw(wheel, coil, length)`.
pub(crate) fn draw(world: &mut World, id: ComponentId, args: &[Value]) -> Result<Value, String> {
    let [Value::ComponentObject { id: wheel, .. }, Value::ComponentObject { id: coil, .. }, _] = args
    else {
        return Err("Spring.draw expects a wheel transform, a coil transform and the coil's length".into());
    };
    for part in [*wheel, *coil] {
        if world.get_component_by_id_as::<TransformComponent>(part).is_none() {
            return Err("Spring.draw requires live transforms".into());
        }
    }
    world
        .get_component_by_id_as_mut::<SpringComponent>(id)
        .ok_or("draw requires Spring")?
        .set_drawing(*wheel, *coil, arg_f32(args, 2)?)?;
    Ok(Value::Null)
}
