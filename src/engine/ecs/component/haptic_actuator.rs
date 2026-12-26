use super::Component;

/// Which actuator of `HapticActuator.devices()` this one drives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HapticDeviceSelector {
    /// Its place in the list, kept for the session.
    Number(usize),
    /// Its id, the same from one session to the next.
    Id(String),
}

/// One request to vibrate. A new one replaces the component's last.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HapticVibration {
    /// `None`: until stopped.
    pub seconds: Option<f32>,
    /// 0 to 1.
    pub strength: f32,
    /// Hz. `None`: the device's own choice.
    pub frequency: Option<f32>,
}

/// A reference to one haptic motor. Requests go to the haptic system, which
/// owns playback; with no such device they do nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HapticActuatorComponent {
    pub device: HapticDeviceSelector,
}

impl Default for HapticActuatorComponent {
    fn default() -> Self {
        Self {
            device: HapticDeviceSelector::Number(0),
        }
    }
}

impl Component for HapticActuatorComponent {
    fn name(&self) -> &'static str {
        "haptic_actuator"
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
    fn to_mms_ast(
        &self,
        _: &crate::engine::ecs::World,
    ) -> crate::scripting::ast::ComponentExpression {
        use super::ce_helpers::*;
        match &self.device {
            HapticDeviceSelector::Number(0) => ce("HapticActuator"),
            HapticDeviceSelector::Number(index) => {
                ce_call("HapticActuator", "device_number", vec![num(*index as f64)])
            }
            HapticDeviceSelector::Id(id) => ce_call("HapticActuator", "device", vec![s(id)]),
        }
    }
}
