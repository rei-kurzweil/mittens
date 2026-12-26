//! `HapticActuator.devices()`: the haptic motors, one table each:
//! `{ index, id, name, provider, connected, hand? }`. `index` holds for the
//! session and `id` for good; `hand` ("left" or "right") is there only for a
//! device that belongs to one. Empty until a provider has devices (OpenXR's
//! come with its session).
use crate::engine::ecs::component::HapticVibration;
use crate::scripting::object::Value;
use crate::scripting::runtime_config::{MittensApi, MittensBinding};
use meow_meow_script as mms;

pub(crate) fn register(builder: &mut mms::RuntimeSpecBuilder<MittensBinding>) {
    builder.namespace("HapticActuator", |namespace| {
        namespace.api(
            "devices",
            mms::ValueSignature::new(Vec::new(), mms::ValueType::Array),
            MittensBinding::Api(MittensApi::HapticActuatorDevices),
        );
    });
}

pub(crate) fn devices() -> mms::HostResponse {
    use mms::TransportValue as V;
    let devices = crate::engine::ecs::system::haptic_system::devices()
        .into_iter()
        .enumerate()
        .map(|(index, device)| {
            let mut fields = vec![
                ("index".into(), V::Number(index as f64)),
                ("id".into(), V::String(device.id)),
                ("name".into(), V::String(device.name)),
                ("provider".into(), V::String(device.provider.into())),
                ("connected".into(), V::Bool(device.connected)),
            ];
            if let Some(hand) = device.hand {
                fields.push(("hand".into(), V::String(hand.into())));
            }
            V::Table(fields)
        })
        .collect();
    mms::HostResponse::Transport(V::Array(devices))
}

/// `vibrate()`: a short buzz. `vibrate({ seconds?, strength?, frequency? })`:
/// without seconds, until stopped; strength 0 to 1, full by default.
pub(crate) fn vibration(args: &[Value]) -> Result<HapticVibration, String> {
    let options = match args {
        [] | [Value::Null] => {
            return Ok(HapticVibration {
                seconds: Some(0.1),
                strength: 0.5,
                frequency: None,
            });
        }
        [Value::Map(options)] => options,
        _ => return Err("vibrate(): expected { seconds?, strength?, frequency? }".into()),
    };
    let mut vibration = HapticVibration {
        seconds: None,
        strength: 1.0,
        frequency: None,
    };
    for (key, value) in options {
        let number = match value {
            Value::Number(number) if number.is_finite() && *number >= 0.0 => *number as f32,
            _ => return Err(format!("vibrate(): {key} must be a number, 0 or more")),
        };
        match key.as_str() {
            "seconds" => vibration.seconds = Some(number),
            "strength" => vibration.strength = number.min(1.0),
            "frequency" => vibration.frequency = Some(number),
            _ => return Err(format!("vibrate(): unknown option '{key}'")),
        }
    }
    Ok(vibration)
}
