//! The OpenXR provider of haptic devices: the two hands' controllers, through
//! one vibration action. OpenXR can't list motors, so what each hand has
//! follows its active interaction profile.
use super::*;
use crate::engine::ecs::system::haptic_system::{HapticDevice, HapticProvider};

const HAND_PATHS: [&str; 2] = [
    "/user/hand/left/output/haptic",
    "/user/hand/right/output/haptic",
];

pub(super) struct HapticOutput {
    action: openxr::Action<openxr::Haptic>,
    /// Left and right.
    devices: [HapticDevice; 2],
    profiles: [Option<openxr::Path>; 2],
    did_log_failure: bool,
}

impl HapticOutput {
    pub(super) fn create(
        action_set: &openxr::ActionSet,
        hands: &[openxr::Path; 2],
    ) -> Result<Self, String> {
        let action = action_set
            .create_action::<openxr::Haptic>("haptic", "Haptic", hands)
            .map_err(|e| format!("create_action(haptic): {e:?}"))?;
        Ok(Self {
            action,
            devices: ["left", "right"].map(|hand| HapticDevice {
                id: format!("openxr:{hand}"),
                name: "No controller".into(),
                provider: "openxr",
                hand: Some(hand),
                connected: false,
            }),
            profiles: [None; 2],
            did_log_failure: false,
        })
    }

    /// The bindings `profile` accepts. Losing vibration never costs input, so
    /// any refusal only leaves the binding out.
    pub(super) fn bindings(
        &self,
        instance: &openxr::Instance,
        profile: openxr::Path,
        profile_name: &str,
    ) -> Vec<openxr::Binding<'_>> {
        if profile_name == PROFILE_EXT_HAND_INTERACTION {
            return Vec::new();
        }
        let mut accepted = Vec::new();
        for path_name in HAND_PATHS {
            let Ok(path) = instance.string_to_path(path_name) else {
                continue;
            };
            let binding = openxr::Binding::new(&self.action, path);
            match suggest_binding_best_effort(
                instance,
                profile,
                profile_name,
                "haptic",
                path_name,
                binding,
            ) {
                Ok(BindingSuggestionOutcome::Accepted) => accepted.push(binding),
                Ok(_) => {}
                Err(error) => eprintln!("[OpenXR][haptics] {error}"),
            }
        }
        accepted
    }

    /// Update what each hand holds from its active profile.
    pub(super) fn follow_profiles(
        &mut self,
        instance: &openxr::Instance,
        profiles: [Option<openxr::Path>; 2],
    ) {
        for (index, profile) in profiles.into_iter().enumerate() {
            if self.profiles[index] == profile {
                continue;
            }
            self.profiles[index] = profile;
            let name = profile
                .filter(|&profile| profile != openxr::Path::NULL)
                .and_then(|profile| instance.path_to_string(profile).ok())
                .and_then(|profile| controller_name(&profile));
            let device = &mut self.devices[index];
            device.connected = name.is_some();
            // A controller put down keeps its name in the list.
            if let Some(name) = name {
                device.name = name;
            }
        }
    }
}

/// `None` for bare hands, which have no motor.
fn controller_name(profile: &str) -> Option<String> {
    Some(match profile {
        PROFILE_EXT_HAND_INTERACTION => return None,
        PROFILE_SIMPLE_CONTROLLER => "Controller".into(),
        PROFILE_OCULUS_TOUCH => "Touch controller".into(),
        PROFILE_HTC_VIVE => "Vive controller".into(),
        PROFILE_HTC_VIVE_FOCUS3 => "Vive Focus 3 controller".into(),
        PROFILE_VALVE_INDEX => "Index controller".into(),
        PROFILE_MICROSOFT_MOTION => "Windows motion controller".into(),
        other => other.rsplit('/').next().unwrap_or(other).replace('_', " "),
    })
}

impl OpenXRSystem {
    fn haptics(&self) -> Option<&HapticOutput> {
        let session = self.state.as_ref()?.session.as_ref()?;
        if !session.running {
            return None;
        }
        Some(&session.controller_input.as_ref()?.haptics)
    }

    fn send_haptics(
        &mut self,
        id: &str,
        send: impl FnOnce(
            &openxr::Action<openxr::Haptic>,
            &openxr::Session<openxr::Vulkan>,
            openxr::Path,
        ) -> openxr::Result<()>,
    ) {
        let Some(session) = self.state.as_mut().and_then(|state| state.session.as_mut()) else {
            return;
        };
        let Some(input) = session.controller_input.as_mut() else {
            return;
        };
        let hands = [input.left, input.right];
        let haptics = &mut input.haptics;
        let Some(index) = haptics.devices.iter().position(|device| device.id == id) else {
            return;
        };
        if let Err(error) = send(&haptics.action, &session.session, hands[index])
            && !haptics.did_log_failure
        {
            haptics.did_log_failure = true;
            eprintln!("[OpenXR][haptics] {id}: {error:?} (logged once)");
        }
    }
}

impl HapticProvider for OpenXRSystem {
    fn provider_name(&self) -> &'static str {
        "openxr"
    }

    fn haptic_devices(&self) -> &[HapticDevice] {
        self.haptics().map_or(&[], |haptics| &haptics.devices)
    }

    fn vibrate(&mut self, id: &str, strength: f32, seconds: f32, frequency: Option<f32>) {
        self.send_haptics(id, |action, session, hand| {
            let vibration = openxr::HapticVibration::new()
                .amplitude(strength)
                .duration(openxr::Duration::from_nanos((seconds * 1.0e9) as i64))
                // 0 leaves the frequency to the runtime.
                .frequency(frequency.unwrap_or(0.0));
            action.apply_feedback(session, hand, &vibration)
        });
    }

    fn stop(&mut self, id: &str) {
        self.send_haptics(id, |action, session, hand| {
            action.stop_feedback(session, hand)
        });
    }
}
