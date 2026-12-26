// The HapticActuator of a hand's controller ("left" or "right"), or null
// without one. Attach it to what uses it, so it goes when that does. Look it
// up when a hand takes something, not at load: a headset's controllers are
// listed once its session has begun.
export fn hand_actuator(hand: str) -> any {
    for device in HapticActuator.devices() {
        if device["hand"] == hand {
            let actuator = HapticActuator.device(device.id) {}
            return actuator
        }
    }
    return null
}
