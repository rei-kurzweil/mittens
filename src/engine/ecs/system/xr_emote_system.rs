mod rig;

use super::{ExpressionStick, XrGamepadState};
use crate::engine::ecs::component::{
    AvatarControlComponent, ControllerHand, TransformComponent, XrAxisControl,
};
use crate::engine::ecs::{
    CommandQueue, ComponentId, EventSignal, IntentValue, RxWorld, Signal, SignalEmitter, World,
};
use crate::engine::graphics::{CameraTarget, RenderAssets, VisualWorld};
use crate::engine::transform::TransformTrs;
use crate::scripting::host::MittensHost;
use crate::scripting::runner::RuntimeSpecSession;
use crate::utils::math::{quat_rotate_vec3, vec3_add};
use rig::{EmoteRig, EmoteRigCache};

const OPEN: f32 = 0.35;
const RELEASE: f32 = 0.24;
// The right grip counts as held from here, for ExpressionStick::Grip.
const GRIP_HELD: f32 = 0.5;

#[derive(Default)]
pub(super) struct XrEmoteSystem {
    rig_cache: EmoteRigCache,
    mounted: Option<MountedWheel>,
    require_neutral: bool,
}

struct MountedWheel {
    rig: EmoteRig,
    anchor: ComponentId,
    session: RuntimeSpecSession,
    aim: Option<[f32; 2]>,
}

impl std::fmt::Debug for XrEmoteSystem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("XrEmoteSystem")
            .field("rig", &self.mounted.as_ref().map(|wheel| wheel.rig))
            .finish()
    }
}

pub(super) struct Scene<'a> {
    pub world: &'a mut World,
    pub visuals: &'a VisualWorld,
    pub render_assets: &'a mut RenderAssets,
    pub queue: &'a mut CommandQueue,
    pub rx: &'a mut RxWorld,
}

impl XrEmoteSystem {
    /// The input whose right stick the wheel owns this frame (the gamepad
    /// system leaves it alone), if any. With `ExpressionStick::Grip` the
    /// wheel has the stick only while the right grip is held; letting go of
    /// the grip closes an open wheel without playing anything. With `Off` the
    /// stick keeps its own job.
    pub(super) fn tick(
        &mut self,
        gamepad: &XrGamepadState,
        setting: ExpressionStick,
        mut scene: Scene<'_>,
    ) -> Option<ComponentId> {
        if setting == ExpressionStick::Off {
            self.clear(&mut scene);
            return None;
        }
        let stick = gamepad.hands[1]
            .thumbstick
            .filter(|value| gamepad.active && value.iter().all(|v| v.is_finite()));
        let rig = stick
            .and_then(|_| scene.visuals.active_xr_camera())
            .and_then(|camera| self.rig_cache.resolve(scene.world, camera));
        let grip = gamepad.hands[1]
            .grip_pressed
            .map(|(pressed, _)| pressed)
            .or(gamepad.hands[1].grip_value.map(|value| value >= GRIP_HELD))
            .unwrap_or(false);
        if setting == ExpressionStick::Grip && !grip {
            self.cancel(&mut scene);
            self.update(&mut scene, rig, None);
            return None;
        }
        self.update(&mut scene, rig, stick);
        rig.map(|rig| rig.input)
    }

    /// Closes an open wheel without playing the highlighted expression.
    fn cancel(&mut self, scene: &mut Scene<'_>) {
        if let Some(wheel) = &mut self.mounted
            && wheel.aim.take().is_some()
        {
            scene.deliver(wheel, command("Cancel"));
        }
    }

    fn update(&mut self, scene: &mut Scene<'_>, rig: Option<EmoteRig>, stick: Option<[f32; 2]>) {
        if self.mounted.as_ref().is_some_and(|wheel| {
            Some(wheel.rig) != rig || scene.world.get_component_record(wheel.anchor).is_none()
        }) {
            self.clear(scene);
        }
        if let Some(wheel) = &mut self.mounted {
            scene.service_callbacks(wheel);
        }
        let (Some(rig), Some([x, y])) = (rig, stick) else {
            self.require_neutral = true;
            return;
        };
        let length_squared = x * x + y * y;
        if length_squared < RELEASE * RELEASE {
            self.require_neutral = false;
            if let Some(wheel) = &mut self.mounted
                && wheel.aim.take().is_some()
            {
                scene.deliver(wheel, command("Commit"));
            }
            return;
        }
        if self.require_neutral {
            return;
        }
        let opening = self
            .mounted
            .as_ref()
            .is_none_or(|wheel| wheel.aim.is_none());
        if opening && length_squared < OPEN * OPEN {
            return;
        }
        let spawn = if opening {
            let Some(camera) = scene.visuals.visual_camera(CameraTarget::Xr) else {
                return;
            };
            let Some(eye) = camera.eyes.first() else {
                return;
            };
            // XR publication fills the world matrix, leaving the local TRS at identity.
            let Ok(world_pose) = TransformTrs::from_matrix(eye.transform.matrix_world()) else {
                return;
            };
            let rotation = world_pose.rotation_quat_xyzw;
            let translation = vec3_add(
                world_pose.translation,
                quat_rotate_vec3(rotation, [0.0, -0.13, -0.78]),
            );
            Some((translation, rotation))
        } else {
            None
        };
        if self.mounted.is_none() {
            match scene.mount(rig) {
                Ok(wheel) => self.mounted = Some(wheel),
                Err(error) => {
                    eprintln!("[XR emotes] {error}");
                    self.require_neutral = true;
                    return;
                }
            }
        }
        let Some(wheel) = &mut self.mounted else {
            return;
        };
        if let Some((translation, rotation)) = spawn {
            scene.queue.push_intent_now(
                wheel.anchor,
                IntentValue::UpdateTransform {
                    component_id: wheel.anchor,
                    translation,
                    rotation_quat_xyzw: rotation,
                    scale: [0.82; 3],
                },
            );
        }
        if wheel.aim != Some([x, y]) {
            wheel.aim = Some([x, y]);
            let source_component = wheel.anchor;
            scene.deliver(
                wheel,
                EventSignal::XrAxisChanged {
                    source_component,
                    hand: ControllerHand::Right,
                    control: XrAxisControl::RightStick,
                    value: [x, y],
                },
            );
        }
    }

    fn clear(&mut self, scene: &mut Scene<'_>) {
        let Some(mut wheel) = self.mounted.take() else {
            return;
        };
        if scene.world.get_component_record(wheel.anchor).is_some() {
            if scene.world.get_component_record(wheel.rig.model).is_some() {
                scene.deliver(&mut wheel, command("Clear"));
            }
            scene.remove(wheel.anchor);
        }
        wheel.session.close();
        self.require_neutral = true;
    }
}

impl Scene<'_> {
    fn host<'a>(&'a mut self, intents: &'a mut Vec<IntentValue>) -> MittensHost<'a, 'a> {
        MittensHost::runtime_lease(self.world, self.rx, self.render_assets, self.queue, intents)
    }

    fn remove(&mut self, root: ComponentId) {
        self.queue
            .push_intent_now(root, IntentValue::RemoveSubtree { component_id: root });
    }

    fn mount(&mut self, rig: EmoteRig) -> Result<MountedWheel, String> {
        let guid = |id| {
            self.world
                .get_component_record(id)
                .map(|record| record.guid)
        };
        let model = guid(rig.model).ok_or("avatar model disappeared")?;
        let avatar = guid(rig.avatar).ok_or("avatar controller disappeared")?;
        let voice_amount = self
            .world
            .get_component_by_id_as::<AvatarControlComponent>(rig.avatar)
            .filter(|avatar| avatar.mouth_open_amplitude.is_some())
            .map_or_else(
                || "null".to_owned(),
                |avatar| avatar.mouth_open_amount.to_string(),
            );
        let anchor = self.world.add_component_boxed_named(
            "xr_emote_runtime_root",
            Box::new(TransformComponent::new()),
        );
        let anchor_guid = self
            .world
            .get_component_record(anchor)
            .expect("new transform")
            .guid;
        self.world.init_component_tree(anchor, self.queue);
        let script = format!(
            r#"import {{ mount_xr_emote_wheel }} from "./default_xr_emote_wheel.mms"
mount_xr_emote_wheel(query("[guid='{anchor_guid}']"), query("[guid='{model}']"), query("[guid='{avatar}']"), {voice_amount})"#
        );
        let mut intents = Vec::new();
        let result = RuntimeSpecSession::start_at_path_with_host(
            &script,
            "assets/components/ui/default_xr_emote_entry.mms",
            self.host(&mut intents),
        );
        match result {
            Ok(session) => {
                self.enqueue(intents);
                Ok(MountedWheel {
                    rig,
                    anchor,
                    session,
                    aim: None,
                })
            }
            Err(error) => {
                self.remove(anchor);
                Err(error)
            }
        }
    }

    fn deliver(&mut self, wheel: &mut MountedWheel, event: EventSignal) {
        self.rx
            .dispatch_local_event(self.world, &Signal::event(wheel.anchor, event));
        self.service_callbacks(wheel);
    }

    fn service_callbacks(&mut self, wheel: &mut MountedWheel) {
        let mut intents = Vec::new();
        for error in wheel
            .session
            .service_callbacks_with_host(self.host(&mut intents))
        {
            eprintln!("[XR emotes] {error}");
        }
        self.enqueue(intents);
    }

    fn enqueue(&mut self, intents: Vec<IntentValue>) {
        for intent in intents {
            self.queue.push_intent_now(ComponentId::default(), intent);
        }
    }
}

fn command(name: &str) -> EventSignal {
    EventSignal::DataEvent {
        name: name.into(),
        payload: None,
    }
}
