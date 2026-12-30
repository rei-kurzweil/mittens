//! Imperative MMS handling for `Raycastable`.
use super::{ComponentId, Value, World, arg_bool};
use crate::engine::ecs::IntentValue;
use crate::engine::ecs::component::RaycastableComponent;

/// `set_enabled(bool)` / `is_enabled()`. A change re-registers the marker,
/// which adds or removes the renderables it governs from the ray index.
pub(crate) fn call(
    world: &mut World,
    id: ComponentId,
    method: &str,
    args: &[Value],
    mut emit_intent: impl FnMut(IntentValue),
) -> Result<Value, String> {
    let raycastable = world
        .get_component_by_id_as_mut::<RaycastableComponent>(id)
        .ok_or("expected a Raycastable component")?;
    if method == "is_enabled" {
        return Ok(Value::Bool(raycastable.enable));
    }
    if args.len() != 1 {
        return Err("set_enabled(): expected a boolean".into());
    }
    let enabled = arg_bool(args, 0)?;
    if raycastable.enable != enabled {
        raycastable.enable = enabled;
        emit_intent(IntentValue::RegisterRaycastable { component_id: id });
    }
    Ok(Value::Null)
}
