//! Motion blend and probe authoring bindings.
use super::{ComponentId, Value, World, arg_bool, arg_f32, arg_str};
use crate::engine::ecs::component::{
    MotionBlendComponent, MotionCorrection, MotionProbeComponent, MotionSpace,
};
use std::collections::HashMap;

pub(super) fn create(
    world: &mut World,
    ty: &str,
    ctor: Option<&str>,
    args: &[Value],
) -> Result<ComponentId, String> {
    let id = match ty {
        "MotionBlend" => world.add_component(MotionBlendComponent::default()),
        "MotionProbe" => world.add_component(MotionProbeComponent::default()),
        _ => unreachable!(),
    };
    if let Some(method) = ctor
        && let Err(error) = apply(world, id, method, args)
    {
        let _ = world.remove_component_subtree(id);
        return Err(error);
    }
    Ok(id)
}

fn space_arg(args: &[Value], ty: &str) -> Result<MotionSpace, String> {
    MotionSpace::parse(arg_str(args, 0)?)
        .ok_or_else(|| format!("{ty}.space expects 'world' or 'local'"))
}

/// Builder calls on `MotionBlend` and `MotionProbe`.
pub(super) fn apply(
    world: &mut World,
    id: ComponentId,
    method: &str,
    args: &[Value],
) -> Result<(), String> {
    if let Some(blend) = world.get_component_by_id_as_mut::<MotionBlendComponent>(id) {
        let positive = |name: &str| -> Result<f32, String> {
            let value = arg_f32(args, 0)?;
            if !value.is_finite() || value <= 0.0 {
                return Err(format!("MotionBlend.{name} must be above zero"));
            }
            Ok(value)
        };
        match method {
            "over" => blend.over = positive("over")?,
            "snap" => blend.snap = positive("snap")?,
            "settle" => blend.settle = positive("settle")?,
            "space" => blend.space = space_arg(args, "MotionBlend")?,
            "enabled" => blend.set_enabled(arg_bool(args, 0)?),
            _ => return Err(format!("MotionBlend: unknown builder '{method}'")),
        }
        return Ok(());
    }
    if let Some(probe) = world.get_component_by_id_as_mut::<MotionProbeComponent>(id) {
        match method {
            "space" => probe.space = space_arg(args, "MotionProbe")?,
            _ => return Err(format!("MotionProbe: unknown builder '{method}'")),
        }
        return Ok(());
    }
    Err("not a MotionBlend or MotionProbe component".into())
}

fn vector<const N: usize>(
    fields: &HashMap<String, Value>,
    name: &str,
    method: &str,
) -> Result<Option<[f32; N]>, String> {
    let Some(value) = fields.get(name) else {
        return Ok(None);
    };
    if matches!(value, Value::Null) {
        return Ok(None);
    }
    let Value::Array(items) = value else {
        return Err(format!("{method}(): {name} must be an array of {N} numbers"));
    };
    if items.len() != N {
        return Err(format!("{method}(): {name} must be an array of {N} numbers"));
    }
    let mut out = [0.0; N];
    for (slot, item) in out.iter_mut().zip(items) {
        match item {
            Value::Number(n) if n.is_finite() => *slot = *n as f32,
            _ => return Err(format!("{method}(): {name} must be finite numbers")),
        }
    }
    Ok(Some(out))
}

/// A pose table as `world_trs()` gives it, with optional `linear`,
/// `acceleration` and `angular` vectors.
fn correction(args: &[Value], method: &str) -> Result<MotionCorrection, String> {
    let [Value::Map(fields)] = args else {
        return Err(format!(
            "{method}(): expected one table {{ translation, rotation_quat_xyzw, linear?, acceleration?, angular? }}"
        ));
    };
    let translation = vector::<3>(fields, "translation", method)?
        .ok_or_else(|| format!("{method}(): missing translation"))?;
    let rotation_quat_xyzw =
        vector::<4>(fields, "rotation_quat_xyzw", method)?.unwrap_or([0.0, 0.0, 0.0, 1.0]);
    let norm = rotation_quat_xyzw.iter().map(|v| v * v).sum::<f32>();
    if norm < 1.0e-12 {
        return Err(format!("{method}(): rotation_quat_xyzw must not be zero"));
    }
    Ok(MotionCorrection {
        translation,
        rotation_quat_xyzw,
        linear: vector::<3>(fields, "linear", method)?,
        acceleration: vector::<3>(fields, "acceleration", method)?,
        angular: vector::<3>(fields, "angular", method)?,
    })
}

fn array(values: &[f32]) -> Value {
    Value::Array(values.iter().map(|v| Value::Number(*v as f64)).collect())
}

pub(crate) const BLEND_METHODS: &[&str] = &["correct", "snap_to", "set_enabled", "error"];
pub(crate) const PROBE_METHODS: &[&str] = &["linear", "acceleration", "angular"];

pub(crate) fn call(
    world: &mut World,
    id: ComponentId,
    method: &str,
    args: &[Value],
) -> Result<Value, String> {
    let no_args = || {
        args.is_empty()
            .then_some(())
            .ok_or_else(|| format!("{method}(): expected no arguments"))
    };
    if let Some(blend) = world.get_component_by_id_as_mut::<MotionBlendComponent>(id) {
        return match method {
            // Only stored: the system applies it on its next pass.
            "correct" => {
                blend.pending = Some(correction(args, method)?);
                Ok(Value::Null)
            }
            "snap_to" => {
                let pose = correction(args, method)?;
                blend.pending_snap = Some((pose.translation, pose.rotation_quat_xyzw));
                blend.pending = None;
                Ok(Value::Null)
            }
            "set_enabled" => {
                blend.set_enabled(arg_bool(args, 0)?);
                Ok(Value::Null)
            }
            "error" => no_args().map(|_| Value::Number(blend.error as f64)),
            _ => Err(format!("MotionBlend: unknown method '{method}'")),
        };
    }
    if let Some(probe) = world.get_component_by_id_as::<MotionProbeComponent>(id) {
        no_args()?;
        return match method {
            "linear" => Ok(array(&probe.linear)),
            "acceleration" => Ok(array(&probe.acceleration)),
            "angular" => Ok(array(&probe.angular)),
            _ => Err(format!("MotionProbe: unknown method '{method}'")),
        };
    }
    Err(format!("{method}(): not a MotionBlend or MotionProbe component"))
}
