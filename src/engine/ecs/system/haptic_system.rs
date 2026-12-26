//! Plays `HapticActuator` vibrations on whatever devices the providers
//! (OpenXR so far) report. One device is one motor.
//!
//! Several components can drive one motor: the strongest request plays, the
//! newest of equals, and a longer one it covered carries on afterwards.
use crate::engine::ecs::component::{
    HapticActuatorComponent, HapticDeviceSelector, HapticVibration,
};
use crate::engine::ecs::{ComponentId, World};
use std::cell::RefCell;

/// An open-ended vibration is sent in pieces this long and renewed halfway,
/// so a stalled or crashed app doesn't leave a controller buzzing.
const PIECE_SECONDS: f32 = 0.5;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct HapticDevice {
    /// Starts with its provider's name: "openxr:left".
    pub id: String,
    pub name: String,
    pub provider: &'static str,
    /// "left" or "right", for a device held in or worn on that hand.
    pub hand: Option<&'static str>,
    pub connected: bool,
}

/// A source of haptic devices.
pub(crate) trait HapticProvider {
    fn provider_name(&self) -> &'static str;
    /// What it has now, without allocating. A device left out of a later
    /// list counts as disconnected.
    fn haptic_devices(&self) -> &[HapticDevice];
    /// Replaces what the device is playing.
    fn vibrate(&mut self, id: &str, strength: f32, seconds: f32, frequency: Option<f32>);
    fn stop(&mut self, id: &str);
}

thread_local! {
    static DEVICES: RefCell<Vec<HapticDevice>> = const { RefCell::new(Vec::new()) };
}

/// The device list as of the last change, for scripts.
pub(crate) fn devices() -> Vec<HapticDevice> {
    DEVICES.with_borrow(Clone::clone)
}

#[derive(Debug)]
struct Request {
    component: ComponentId,
    vibration: HapticVibration,
    /// Seconds left; `None` until stopped.
    left: Option<f32>,
    /// Has been through a tick, so time counts against it.
    started: bool,
    generation: u64,
}

/// What a motor was last told.
#[derive(Debug, Clone, Copy)]
struct Playing {
    generation: u64,
    left: f32,
    open_ended: bool,
}

#[derive(Debug, Default)]
pub struct HapticSystem {
    /// A device's index here is its number; entries are never removed.
    devices: Vec<HapticDevice>,
    playing: Vec<Option<Playing>>,
    requests: Vec<Request>,
    generation: u64,
}

impl HapticSystem {
    /// `None` stops the component's vibration.
    pub(crate) fn set_vibration(
        &mut self,
        component: ComponentId,
        vibration: Option<HapticVibration>,
    ) {
        self.requests.retain(|request| request.component != component);
        let Some(vibration) = vibration.filter(|v| v.strength > 0.0) else {
            return;
        };
        self.generation += 1;
        self.requests.push(Request {
            component,
            vibration,
            left: vibration.seconds,
            started: false,
            generation: self.generation,
        });
    }

    pub(crate) fn tick(
        &mut self,
        world: &World,
        dt_sec: f32,
        providers: &mut [&mut dyn HapticProvider],
    ) {
        self.follow_devices(providers);
        if self.requests.is_empty() && self.playing.iter().all(Option::is_none) {
            return;
        }
        self.requests.retain_mut(|request| {
            if request.started
                && let Some(left) = &mut request.left
            {
                *left -= dt_sec;
            }
            request.started = true;
            request.left.is_none_or(|left| left > 0.0)
                && world.get_component_record(request.component).is_some()
        });
        for (index, device) in self.devices.iter().enumerate() {
            let playing = &mut self.playing[index];
            let Some(provider) = providers
                .iter_mut()
                .find(|provider| provider.provider_name() == device.provider)
                .filter(|_| device.connected)
            else {
                *playing = None;
                continue;
            };
            if let Some(playing) = playing {
                playing.left -= dt_sec;
            }
            let strongest = self
                .requests
                .iter()
                .filter(|request| drives(world, request.component, index, device))
                .max_by(|a, b| {
                    (a.vibration.strength.total_cmp(&b.vibration.strength))
                        .then(a.generation.cmp(&b.generation))
                });
            let Some(request) = strongest else {
                // One that ran its course has already gone quiet.
                if playing.take().is_some_and(|playing| playing.left > 0.0) {
                    provider.stop(&device.id);
                }
                continue;
            };
            if playing.is_some_and(|playing| {
                playing.generation == request.generation
                    && !(playing.open_ended && playing.left <= PIECE_SECONDS * 0.5)
            }) {
                continue;
            }
            let seconds = request.left.unwrap_or(PIECE_SECONDS);
            provider.vibrate(
                &device.id,
                request.vibration.strength,
                seconds,
                request.vibration.frequency,
            );
            *playing = Some(Playing {
                generation: request.generation,
                left: seconds,
                open_ended: request.left.is_none(),
            });
        }
    }

    fn follow_devices(&mut self, providers: &[&mut dyn HapticProvider]) {
        let mut changed = false;
        for reported in providers.iter().flat_map(|provider| provider.haptic_devices()) {
            match self.devices.iter_mut().find(|device| device.id == reported.id) {
                Some(device) if device == reported => {}
                Some(device) => {
                    *device = reported.clone();
                    changed = true;
                }
                None => {
                    self.devices.push(reported.clone());
                    self.playing.push(None);
                    changed = true;
                }
            }
        }
        for device in self.devices.iter_mut().filter(|device| device.connected) {
            let reported = providers
                .iter()
                .flat_map(|provider| provider.haptic_devices())
                .any(|reported| reported.id == device.id);
            if !reported {
                device.connected = false;
                changed = true;
            }
        }
        if changed {
            DEVICES.with_borrow_mut(|devices| devices.clone_from(&self.devices));
        }
    }

    /// Lists a device no provider has, for scene tests.
    #[cfg(test)]
    pub(crate) fn add_test_device(&mut self, device: HapticDevice) {
        self.devices.push(device);
        self.playing.push(None);
        DEVICES.with_borrow_mut(|devices| devices.clone_from(&self.devices));
    }

    /// The ids of the devices with a vibration requested, connected or not.
    #[cfg(test)]
    pub(crate) fn requested_devices(&self, world: &World) -> Vec<String> {
        self.devices
            .iter()
            .enumerate()
            .filter(|(index, device)| {
                self.requests
                    .iter()
                    .any(|request| drives(world, request.component, *index, device))
            })
            .map(|(_, device)| device.id.clone())
            .collect()
    }
}

fn drives(world: &World, component: ComponentId, index: usize, device: &HapticDevice) -> bool {
    world
        .get_component_by_id_as::<HapticActuatorComponent>(component)
        .is_some_and(|actuator| match &actuator.device {
            HapticDeviceSelector::Number(number) => *number == index,
            HapticDeviceSelector::Id(id) => *id == device.id,
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Fake {
        devices: Vec<HapticDevice>,
        sent: Vec<String>,
    }

    impl HapticProvider for Fake {
        fn provider_name(&self) -> &'static str {
            "fake"
        }
        fn haptic_devices(&self) -> &[HapticDevice] {
            &self.devices
        }
        fn vibrate(&mut self, id: &str, strength: f32, _: f32, _: Option<f32>) {
            self.sent.push(format!("{id} {strength}"));
        }
        fn stop(&mut self, id: &str) {
            self.sent.push(format!("{id} stop"));
        }
    }

    fn device(id: &str) -> HapticDevice {
        HapticDevice {
            id: id.into(),
            name: id.into(),
            provider: "fake",
            hand: None,
            connected: true,
        }
    }

    fn actuator(world: &mut World, device: HapticDeviceSelector) -> ComponentId {
        world.add_component(HapticActuatorComponent { device })
    }

    fn vibration(strength: f32, seconds: Option<f32>) -> Option<HapticVibration> {
        Some(HapticVibration {
            seconds,
            strength,
            frequency: None,
        })
    }

    fn tick(system: &mut HapticSystem, world: &World, fake: &mut Fake) -> Vec<String> {
        system.tick(world, 0.02, &mut [fake]);
        std::mem::take(&mut fake.sent)
    }

    #[test]
    fn the_strongest_vibration_plays_and_the_one_under_it_carries_on() {
        let mut world = World::default();
        let hum = actuator(&mut world, HapticDeviceSelector::Number(0));
        let shot = actuator(&mut world, HapticDeviceSelector::Id("a".into()));
        let mut fake = Fake {
            devices: vec![device("a"), device("b")],
            ..Default::default()
        };
        let mut system = HapticSystem::default();
        system.set_vibration(hum, vibration(0.2, None));
        assert_eq!(tick(&mut system, &world, &mut fake), ["a 0.2"]);
        assert!(tick(&mut system, &world, &mut fake).is_empty(), "sent once");
        system.set_vibration(shot, vibration(0.8, Some(0.03)));
        assert_eq!(tick(&mut system, &world, &mut fake), ["a 0.8"]);
        assert!(tick(&mut system, &world, &mut fake).is_empty());
        assert_eq!(tick(&mut system, &world, &mut fake), ["a 0.2"]);
        // Open-ended, it is renewed while it lasts.
        let renewed: Vec<_> = (0..25)
            .flat_map(|_| tick(&mut system, &world, &mut fake))
            .collect();
        assert!((1..=2).contains(&renewed.len()), "{renewed:?}");
        system.set_vibration(hum, None);
        assert_eq!(tick(&mut system, &world, &mut fake), ["a stop"]);
        assert!(tick(&mut system, &world, &mut fake).is_empty());
    }

    #[test]
    fn devices_keep_their_numbers_and_come_back() {
        let mut world = World::default();
        let second = actuator(&mut world, HapticDeviceSelector::Number(1));
        let mut fake = Fake {
            devices: vec![device("a"), device("b")],
            ..Default::default()
        };
        let mut system = HapticSystem::default();
        system.set_vibration(second, vibration(0.5, None));
        assert_eq!(tick(&mut system, &world, &mut fake), ["b 0.5"]);
        fake.devices = vec![device("c")];
        assert!(tick(&mut system, &world, &mut fake).is_empty());
        let listed: Vec<_> = devices().into_iter().map(|d| (d.id, d.connected)).collect();
        assert_eq!(
            listed,
            [
                ("a".to_string(), false),
                ("b".to_string(), false),
                ("c".to_string(), true)
            ]
        );
        fake.devices = vec![device("b")];
        assert_eq!(tick(&mut system, &world, &mut fake), ["b 0.5"]);
    }
}
