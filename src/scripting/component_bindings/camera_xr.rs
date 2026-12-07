use crate::engine::{ecs::component::{CameraXRComponent, XrLensType}, graphics::CameraTarget};
use crate::scripting::{MittensBinding, object::Value};
use meow_meow_script as mms;

pub(super) fn configure(component: &mut mms::ComponentBuilder<'_, MittensBinding>) {
    for method in ["on", "off"] {
        component.constructor(
            method,
            mms::ValueSignature::new([], mms::ValueType::Component),
        );
    }
    component.builder_call(
        "enabled",
        mms::ValueSignature::new([mms::ValueType::Bool], mms::ValueType::Component),
    );
    component.builder_call(
        "target",
        mms::ValueSignature::new([mms::ValueType::String], mms::ValueType::Component),
    );
    // "stage" (the default), "locked" or "centered": see XrLensType.
    component.builder_call(
        "lens",
        mms::ValueSignature::new([mms::ValueType::String], mms::ValueType::Component),
    );
    for method in ["near", "far"] {
        let signature = mms::ValueSignature::new([mms::ValueType::F32], mms::ValueType::Component);
        component
            .constructor(method, signature.clone())
            .builder_call(method, signature);
    }
    // Runtime: switch which XR rig camera the headset sees through.
    super::runtime_config::host_method(
        component,
        "CameraXR",
        "set_enabled",
        mms::ValueSignature::new([mms::ValueType::Bool], mms::ValueType::Null),
    );
    super::runtime_config::host_method(
        component,
        "CameraXR",
        "set_lens",
        mms::ValueSignature::new([mms::ValueType::String], mms::ValueType::Null),
    );
    super::runtime_config::host_method(
        component,
        "CameraXR",
        "make_active_camera",
        mms::ValueSignature::new([], mms::ValueType::Null),
    );
}

/// `set_enabled(on)`: a disabled CameraXR can't be the active one (the
/// camera system falls back to the first enabled one).
pub(super) fn set_enabled(world: &mut crate::engine::ecs::World, id: crate::engine::ecs::ComponentId, args: &[Value]) -> Result<Value, String> {
    let [Value::Bool(enabled)] = args else {
        return Err("set_enabled(): expected one boolean".into());
    };
    let camera = world
        .get_component_by_id_as_mut::<CameraXRComponent>(id)
        .ok_or("set_enabled(): not a CameraXR")?;
    camera.enabled = *enabled;
    Ok(Value::Null)
}

/// `set_lens(name)`: "stage", "locked" or "centered" (XrLensType).
pub(super) fn set_lens(world: &mut crate::engine::ecs::World, id: crate::engine::ecs::ComponentId, args: &[Value]) -> Result<Value, String> {
    let camera = world
        .get_component_by_id_as_mut::<CameraXRComponent>(id)
        .ok_or("set_lens(): not a CameraXR")?;
    apply(camera, "lens", args)?;
    Ok(Value::Null)
}

/// `make_active_camera()`: the headset sees through this (enabled) camera.
pub(super) fn make_active_camera(
    world: &mut crate::engine::ecs::World,
    id: crate::engine::ecs::ComponentId,
    mut emit: impl FnMut(crate::engine::ecs::IntentValue),
) -> Result<Value, String> {
    if world.get_component_by_id_as::<CameraXRComponent>(id).is_none() {
        return Err("make_active_camera(): not a CameraXR".into());
    }
    emit(crate::engine::ecs::IntentValue::MakeActiveCamera { component_id: id });
    Ok(Value::Null)
}
pub(super) fn construct(method: Option<&str>, args: &[Value]) -> Result<CameraXRComponent, String> {
    let mut camera = CameraXRComponent::on();
    if let Some(method) = method {
        apply(&mut camera, method, args)?;
    }
    Ok(camera)
}
pub(super) fn apply(
    camera: &mut CameraXRComponent,
    method: &str,
    args: &[Value],
) -> Result<(), String> {
    match method {
        "on" | "new" => camera.enabled = true,
        "off" => camera.enabled = false,
        "enabled" => match args.first() {
            Some(Value::Bool(value)) => camera.enabled = *value,
            _ => return Err("CameraXR.enabled expects a boolean".into()),
        },
        "target" => match args.first() {
            Some(Value::String(value)) => {
                camera.target = if value == "window" {
                    CameraTarget::Window
                } else {
                    CameraTarget::Xr
                }
            }
            _ => return Err("CameraXR.target expects a string".into()),
        },
        "lens" => match args.first() {
            Some(Value::String(value)) => {
                camera.lens_type = XrLensType::parse(value)
                    .ok_or("CameraXR.lens expects \"stage\", \"locked\" or \"centered\"")?;
            }
            _ => return Err("CameraXR.lens expects a string".into()),
        },
        "near" | "far" => {
            let value = match args.first() {
                Some(Value::Number(value)) if value.is_finite() && *value > 0.0 => *value as f32,
                _ => {
                    return Err(format!(
                        "CameraXR.{method} expects a positive finite distance"
                    ));
                }
            };
            let (near, far) = if method == "near" {
                (value, camera.z_far)
            } else {
                (camera.z_near, value)
            };
            if !near.is_finite() || !far.is_finite() || near >= far {
                return Err("CameraXR requires 0 < near < far".into());
            }
            camera.z_near = near;
            camera.z_far = far;
        }
        _ => return Err(format!("unknown CameraXR method: {method}")),
    }
    Ok(())
}
