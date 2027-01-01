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

/// A blend's vehicle comes with each correction, so only probes take 'carrier'.
fn space_arg(args: &[Value], ty: &str) -> Result<MotionSpace, String> {
    let probe = ty == "MotionProbe";
    MotionSpace::parse(arg_str(args, 0)?)
        .filter(|space| probe || *space != MotionSpace::Carrier)
        .ok_or_else(|| {
            let carrier = if probe { ", 'carrier'" } else { "" };
            format!("{ty}.space expects 'world', 'local'{carrier}")
        })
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

/// The table's `carrier`: the shared vehicle its pose is relative to. Absent,
/// null and "" are none.
fn carrier(args: &[Value], method: &str) -> Result<Option<String>, String> {
    let [Value::Map(fields)] = args else {
        return Ok(None);
    };
    match fields.get("carrier") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(id)) => Ok((!id.is_empty()).then(|| id.clone())),
        Some(_) => Err(format!("{method}(): carrier must be a string")),
    }
}

fn array(values: &[f32]) -> Value {
    Value::Array(values.iter().map(|v| Value::Number(*v as f64)).collect())
}

pub(crate) const BLEND_METHODS: &[&str] = &["correct", "snap_to", "set_enabled", "error"];
pub(crate) const PROBE_METHODS: &[&str] = &["linear", "acceleration", "angular", "carrier", "seat", "seat_lift", "seat_forward", "pose"];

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
                let carrier = carrier(args, method)?;
                blend.pending = Some(correction(args, method)?);
                if blend.pending_carrier != carrier {
                    // A jump still waiting was relative to something else.
                    blend.pending_snap = None;
                    blend.pending_carrier = carrier;
                }
                Ok(Value::Null)
            }
            "snap_to" => {
                blend.pending_carrier = carrier(args, method)?;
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
            "carrier" => Ok(Value::String(
                probe.carrier.as_ref().map(|(_, id)| id.clone()).unwrap_or_default(),
            )),
            "seat" => Ok(Value::String(probe.seat.clone().unwrap_or_default())),
            "seat_lift" => Ok(Value::Number(f64::from(probe.seat_lift))),
            "seat_forward" => Ok(Value::Number(f64::from(probe.seat_forward))),
            // Null until its first frame.
            "pose" => Ok(probe.previous.map_or(Value::Null, |(translation, rotation)| {
                Value::Map(HashMap::from([
                    ("translation".to_string(), array(&translation)),
                    ("rotation_quat_xyzw".to_string(), array(&rotation)),
                ]))
            })),
            _ => Err(format!("MotionProbe: unknown method '{method}'")),
        };
    }
    Err(format!("{method}(): not a MotionBlend or MotionProbe component"))
}
