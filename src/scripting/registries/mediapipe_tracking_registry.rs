//! MediaPipe body-tracking authoring bindings.
use super::{ComponentId, Value, World, arg_bool, arg_f32, arg_str};
use crate::engine::ecs::component::MediaPipeTrackingComponent;

pub(super) fn create(
    world: &mut World,
    ctor: Option<&str>,
    args: &[Value],
) -> Result<ComponentId, String> {
    let component = match ctor {
        None | Some("on") => MediaPipeTrackingComponent::on(),
        Some("listen") => MediaPipeTrackingComponent::listen(address(args, "listen")?),
        Some(method) => {
            let id = world.add_component(MediaPipeTrackingComponent::on());
            if let Err(error) = apply(world, id, method, args) {
                let _ = world.remove_component_subtree(id);
                return Err(error);
            }
            return Ok(id);
        }
    };
    Ok(world.add_component(component))
}

pub(super) fn apply(
    world: &mut World,
    id: ComponentId,
    method: &str,
    args: &[Value],
) -> Result<(), String> {
    let value = match method {
        "from" => Some(address(args, "from")?),
        _ => None,
    };
    let tracking = world
        .get_component_by_id_as_mut::<MediaPipeTrackingComponent>(id)
        .ok_or("MediaPipeTracking: not a MediaPipeTracking component")?;
    match method {
        "from" => tracking.sidecar = value.unwrap(),
        "mirror" => tracking.mirror = arg_bool(args, 0)?,
        "scale" => tracking.scale = positive(arg_f32(args, 0)?, "scale")?,
        "smoothing" => {
            tracking.min_cutoff = positive(arg_f32(args, 0)?, "smoothing min_cutoff")?;
            tracking.beta = arg_f32(args, 1)?.max(0.);
        }
        "prediction_ms" => tracking.prediction_ms = arg_f32(args, 0)?.clamp(0., 100.),
        "debug" => tracking.debug = arg_bool(args, 0)?,
        "legs" => tracking.legs = arg_bool(args, 0)?,
        _ => return Err(format!("MediaPipeTracking: unknown builder '{method}'")),
    }
    Ok(())
}

/// Runtime methods: calibrate(), tracking(), calibrated(), latency_ms().
pub(crate) fn call(world: &mut World, id: ComponentId, method: &str) -> Result<Value, String> {
    let tracking = world
        .get_component_by_id_as_mut::<MediaPipeTrackingComponent>(id)
        .ok_or("MediaPipeTracking: not a MediaPipeTracking component")?;
    Ok(match method {
        "calibrate" => {
            tracking.request_calibration();
            Value::Null
        }
        "tracking" => Value::Bool(tracking.tracking()),
        "calibrated" => Value::Bool(tracking.calibrated()),
        "latency_ms" => Value::Number(tracking.latency_ms() as f64),
        _ => return Err(format!("MediaPipeTracking: unknown method '{method}'")),
    })
}

fn address(args: &[Value], method: &str) -> Result<String, String> {
    let text = arg_str(args, 0)?;
    text.parse::<std::net::SocketAddr>()
        .map_err(|e| format!("MediaPipeTracking.{method} expects a numeric IP:port ({e})"))?;
    Ok(text.to_string())
}

fn positive(value: f32, what: &str) -> Result<f32, String> {
    if value.is_finite() && value > 0. {
        Ok(value)
    } else {
        Err(format!("MediaPipeTracking.{what} must be positive"))
    }
}
