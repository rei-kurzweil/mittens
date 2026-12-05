use crate::engine::ecs::{ComponentId, World, component::CubeCameraComponent};
use crate::scripting::{MittensBinding, object::Value};
use meow_meow_script as mms;

pub(super) fn configure(component: &mut mms::ComponentBuilder<'_, MittensBinding>) {
    let float = mms::ValueSignature::new([mms::ValueType::F32], mms::ValueType::Component);
    let text = mms::ValueSignature::new([mms::ValueType::String], mms::ValueType::Component);
    let node = mms::ValueSignature::new([mms::ValueType::Component], mms::ValueType::Component);
    for (name, signature) in [
        ("size", float.clone()),
        ("near", float.clone()),
        ("far", float),
        ("faces", text),
        ("exclude", node),
    ] {
        component
            .constructor(name, signature.clone())
            .builder_call(name, signature);
    }
    super::runtime_config::host_method(
        component,
        "CubeCamera",
        "bake",
        mms::ValueSignature::new([], mms::ValueType::Null),
    );
}

pub(super) fn construct(method: Option<&str>, args: &[Value]) -> Result<CubeCameraComponent, String> {
    let mut probe = CubeCameraComponent::default();
    if let Some(method) = method {
        apply(&mut probe, method, args)?;
    }
    Ok(probe)
}

pub(super) fn apply(
    probe: &mut CubeCameraComponent,
    method: &str,
    args: &[Value],
) -> Result<(), String> {
    match (method, args) {
        ("size", [Value::Number(size)]) if (1.0..=2048.0).contains(size) => {
            probe.size = *size as u32;
        }
        ("near", [Value::Number(near)]) if near.is_finite() && *near > 0.0 => {
            probe.z_near = *near as f32;
        }
        ("far", [Value::Number(far)]) if far.is_finite() && *far > 0.0 => {
            probe.z_far = *far as f32;
        }
        ("faces", [Value::String(faces)]) => probe.faces = CubeCameraComponent::parse_faces(faces)?,
        ("exclude", [Value::ComponentObject { id, .. }]) => {
            probe.exclude = Some(*id);
        }
        _ => {
            return Err(format!(
                "invalid CubeCamera.{method} arguments (size 1..=2048, near/far > 0, faces \"+x -x +y -y +z -z\", exclude(node))"
            ));
        }
    }
    if probe.z_far <= probe.z_near {
        return Err("CubeCamera: far must be beyond near".into());
    }
    Ok(())
}

/// Renders every enabled face on the next visual publication;
/// `CaptureReady` fires on the probe when the cube is complete.
pub(super) fn bake(world: &mut World, id: ComponentId) -> Result<Value, String> {
    let probe = world
        .get_component_by_id_as_mut::<CubeCameraComponent>(id)
        .ok_or("bake(): expected a CubeCamera")?;
    probe.bake_requests = probe.bake_requests.saturating_add(1);
    Ok(Value::Null)
}
