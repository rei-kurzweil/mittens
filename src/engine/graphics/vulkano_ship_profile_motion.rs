// Test-only native locomotion/mounting scenarios. No authored scene changes.
use super::*;
use crate::engine::ecs::component::{MirrorComponent, PointerComponent, TextComponent};
use crate::engine::ecs::system::TransformSystem;
use crate::engine::ecs::system::external_xr_frame::ExternalXrFrame;
use crate::engine::ecs::{EventSignal, SignalEmitter};

pub(super) struct ShipMotion {
    mode: String,
    player: ComponentId,
    truck: ComponentId,
    mirror: ComponentId,
    power_text: ComponentId,
    background: [ComponentId; 4],
}
#[derive(serde::Serialize)]
pub(super) struct MotionSample {
    pub player_position: [f32; 3],
    pub truck_position: [f32; 3],
    pub mounted: bool,
    pub mirror_enabled: bool,
    pub powered: bool,
}
impl ShipMotion {
    pub(super) fn setup(scene: &mut Universe, mode: &str) -> Result<Self, Box<dyn Error>> {
        let player = named(scene, "ship_player_root");
        let truck = named(scene, "pickup_truck");
        assert_eq!(
            scene
                .world
                .all_components()
                .filter(|&id| scene.world.component_label(id) == Some("pickup_truck"))
                .count(),
            1,
            "walking/driving fixture requires exactly one pickup"
        );
        let state = Self {
            mode: mode.into(),
            player,
            truck,
            mirror: named(scene, "ship_womens_washroom_mirror"),
            power_text: named(scene, "pickup_power_readout"),
            background: [
                named(scene, "ship_control_room"),
                named(scene, "ship_barracks"),
                named(scene, "ship_womens_washroom"),
                named(scene, "ship_mall_cafeteria"),
            ],
        };
        if mode == "driving" {
            let camera = named(scene, "ship_mitten_xr_camera");
            let pointer = scene
                .world
                .children_of(camera)
                .iter()
                .copied()
                .find(|&id| {
                    scene
                        .world
                        .get_component_by_id_as::<PointerComponent>(id)
                        .is_some()
                })
                .ok_or("XR camera pointer unavailable")?;
            let eye = TransformSystem::world_position(&scene.world, camera)
                .ok_or("XR eye pose unavailable")?;
            let entry =
                TransformSystem::world_position(&scene.world, named(scene, "pickup_entry_frame"))
                    .ok_or("truck entry pose unavailable")?;
            let delta = [entry[0] - eye[0], entry[1] - eye[1], entry[2] - eye[2]];
            let local_delta = scene
                .world
                .parent_of(player)
                .and_then(|p| TransformSystem::world_model(&scene.world, p))
                .and_then(mat4_inverse)
                .map(|inverse| {
                    crate::utils::math::mat4_mul_vec4(inverse, [delta[0], delta[1], delta[2], 0.])
                })
                .unwrap_or([delta[0], delta[1], delta[2], 0.]);
            let transform = scene
                .world
                .get_component_by_id_as_mut::<TransformComponent>(player)
                .unwrap();
            for axis in 0..3 {
                transform.transform.translation[axis] += local_delta[axis];
            }
            transform.transform.recompute_model();
            scene
                .systems
                .transform_changed(&mut scene.world, &mut scene.visuals, player);
            assert!(
                scene.systems.attachment.try_mount_from_hit(
                    &mut scene.world,
                    pointer,
                    truck,
                    &mut scene.command_queue
                ),
                "driving benchmark must use the existing mount transaction"
            );
            let button = named(scene, "pickup_power_button");
            scene.command_queue.push_event(
                button,
                EventSignal::Click {
                    raycaster: pointer,
                    renderable: button,
                    hit_point: entry,
                    screen_pos_px: None,
                },
            );
            // Process mount/power events before warmup and preserve the existing controls.
            for _ in 0..3 {
                scene.update(1. / 75., &Default::default());
            }
            assert!(
                scene
                    .systems
                    .attachment
                    .is_movement_root_mounted(&scene.world, player)
            );
            assert_eq!(
                scene
                    .world
                    .get_component_by_id_as::<TextComponent>(state.power_text)
                    .unwrap()
                    .text,
                "POWER ON"
            );
        }
        state.sample(scene);
        Ok(state)
    }
    pub(super) fn input(&self, scene: &mut Universe, view: openxr::View, frame: usize) {
        let mut tracked = view;
        // A small head turn stays in both scenarios; locomotion comes from input.
        let yaw = (frame as f32 / 75.).sin() * 0.06;
        let extra = quat_rotation_y(yaw);
        let original = [
            view.pose.orientation.x,
            view.pose.orientation.y,
            view.pose.orientation.z,
            view.pose.orientation.w,
        ];
        let rotation = quat_mul(original, extra);
        tracked.pose.orientation = openxr::Quaternionf {
            x: rotation[0],
            y: rotation[1],
            z: rotation[2],
            w: rotation[3],
        };
        let mut external = ExternalXrFrame {
            views: Some([tracked, tracked]),
            ..Default::default()
        };
        external.gamepad.active = true;
        external.gamepad.head_pose_rotation = Some(rotation);
        external.gamepad.hands[0].thumbstick = Some(if self.mode == "driving" {
            let direction = if (frame / 135) % 2 == 0 { 1. } else { -1. };
            [0.20, 0.32 * direction]
        } else {
            let direction = if (frame / 150) % 2 == 0 { 1. } else { -1. };
            [0., 0.60 * direction]
        });
        scene.systems.xr.set_external_frame(Some(external));
    }
    pub(super) fn sample(&self, scene: &Universe) -> MotionSample {
        for &id in &self.background {
            assert!(
                scene.world.component_label(id).is_some(),
                "background room unloaded during measurement"
            );
        }
        let mirror = scene
            .world
            .get_component_by_id_as::<MirrorComponent>(self.mirror)
            .expect("washroom mirror must remain loaded");
        assert!(
            !mirror.enabled,
            "cafeteria route unexpectedly enabled the washroom mirror"
        );
        let mounted = scene
            .systems
            .attachment
            .is_movement_root_mounted(&scene.world, self.player);
        assert_eq!(
            mounted,
            self.mode == "driving",
            "mount state changed during benchmark"
        );
        let powered = scene
            .world
            .get_component_by_id_as::<TextComponent>(self.power_text)
            .unwrap()
            .text
            == "POWER ON";
        assert_eq!(powered, self.mode == "driving");
        MotionSample {
            player_position: TransformSystem::world_position(&scene.world, self.player).unwrap(),
            truck_position: TransformSystem::world_position(&scene.world, self.truck).unwrap(),
            mounted,
            mirror_enabled: mirror.enabled,
            powered,
        }
    }
    pub(super) fn validate(&self, rows: &[serde_json::Value]) {
        let key = if self.mode == "driving" {
            "truck_position"
        } else {
            "player_position"
        };
        let positions: Vec<[f64; 3]> = rows
            .iter()
            .map(|row| std::array::from_fn(|i| row["motion_state"][key][i].as_f64().unwrap()))
            .collect();
        let range = |axis: usize| {
            positions
                .iter()
                .map(|p| p[axis])
                .fold(f64::NEG_INFINITY, f64::max)
                - positions
                    .iter()
                    .map(|p| p[axis])
                    .fold(f64::INFINITY, f64::min)
        };
        assert!(
            range(0) + range(2) > 0.6,
            "scenario did not produce meaningful physical movement"
        );
        for p in positions {
            assert!(
                p[0] > -11.5 && p[0] < 11.5 && p[2] > 6. && p[2] < 19.,
                "scenario left cafeteria: {p:?}"
            );
        }
    }
}

// Render-only camera replay isolates pixel workload from vehicle/input state.
// It deliberately does not move the player's ECS transform or tracked inputs.
pub(super) struct CameraReplay {
    pub path: String,
    views: Vec<[[f32; 4]; 4]>,
}
impl CameraReplay {
    pub(super) fn from_env() -> Result<Option<Self>, Box<dyn Error>> {
        let Ok(path) = std::env::var("SHIP_PROFILE_CAMERA_REFERENCE") else {
            return Ok(None);
        };
        let rows: Vec<serde_json::Value> = serde_json::from_str(&std::fs::read_to_string(&path)?)?;
        let views = rows
            .into_iter()
            .map(|r| serde_json::from_value(r["eye0_view"].clone()))
            .collect::<Result<Vec<_>, _>>()?;
        assert!(!views.is_empty());
        Ok(Some(Self { path, views }))
    }
    pub(super) fn apply(&self, scene: &mut Universe, frame: usize, warmup: usize) {
        set_xr_view(scene, self.views[frame.saturating_sub(warmup) % self.views.len()]);
    }
}

/// Overrides both XR eyes with one world-to-view matrix, after prepare.
fn set_xr_view(scene: &mut Universe, view: [[f32; 4]; 4]) {
    let model = mat4_inverse(view).expect("reference camera invertible");
    let trs = crate::engine::transform::TransformTrs::from_matrix(model).unwrap();
    let mut eyes = scene
        .visuals
        .visual_camera(crate::engine::graphics::CameraTarget::Xr)
        .unwrap()
        .eyes
        .clone();
    for eye in &mut eyes {
        eye.view = view;
        eye.transform.translation = trs.translation;
        eye.transform.rotation = trs.rotation_quat_xyzw;
        eye.transform.scale = trs.scale;
        eye.transform.model = model;
        eye.transform.set_matrix_world(model);
    }
    scene.visuals.set_xr_camera(eyes);
}

// Render-only vantage sweep over the interceptor hangar: the XR camera holds
// each named vantage for `frames_per` frames, the first `settle` of them
// unsampled. NPCs, input and scene logic run as usual. North is -Z; the
// players' spawn (-2.5, 7.6) is just inside the south opening, so "forward"
// is north into the hangar. Yaw is degrees left of north, pitch degrees up.
pub(super) const VANTAGES: [(&str, [f32; 2], f32, f32); 6] = [
    ("spawn forward", [-2.5, 7.6], 0., 0.),
    ("spawn forward, up 45", [-2.5, 7.6], 0., 45.),
    ("spawn left 25, up 45", [-2.5, 7.6], 25., 45.),
    ("spawn right 25, up 45", [-2.5, 7.6], -25., 45.),
    ("south-west corner forward", [-9.0, 11.0], 0., 0.),
    ("south-east corner forward", [9.0, 11.0], 0., 0.),
];
pub(super) struct VantageSweep {
    pub frames_per: usize,
    pub settle: usize,
    eye_y: f32,
}
impl VantageSweep {
    pub(super) fn new(eye_y: f32) -> Result<Self, Box<dyn Error>> {
        let frames_per: usize = std::env::var("SHIP_PROFILE_VANTAGE_FRAMES")
            .unwrap_or("150".into())
            .parse()?;
        let settle = (frames_per / 4).max(2);
        assert!(frames_per > settle);
        Ok(Self {
            frames_per,
            settle,
            eye_y,
        })
    }
    pub(super) fn total_frames(&self) -> usize {
        VANTAGES.len() * self.frames_per
    }
    /// Points the camera for sweep frame `index` and describes the vantage.
    pub(super) fn apply(&self, scene: &mut Universe, index: usize) -> serde_json::Value {
        let (name, [x, z], yaw, pitch) = VANTAGES[index / self.frames_per];
        let rotation = crate::utils::math::quat_mul(
            crate::utils::math::quat_from_axis_angle([0., 1., 0.], yaw.to_radians()),
            crate::utils::math::quat_from_axis_angle([1., 0., 0.], pitch.to_radians()),
        );
        let model = crate::engine::transform::TransformTrs::new([x, self.eye_y, z], rotation, [1., 1., 1.])
            .to_matrix()
            .expect("vantage pose");
        set_xr_view(scene, mat4_inverse(model).expect("vantage pose invertible"));
        serde_json::json!({
            "name": name,
            "position": [x, z],
            "yaw": yaw,
            "pitch": pitch,
            "settling": index % self.frames_per < self.settle,
        })
    }
}

// Interceptor play: the right hand takes the spawn-side rocket launcher by
// its handle (a scripted GrabStart, as the grip gesture emits, so no ray has
// to find it), then walks about, looks around and sways the hand while firing
// one rocket every 10 s. Half a second before each shot the scene's bench hook
// chambers a round, so there is no reload. The rig is unrotated at spawn, so
// world-space deltas are also reference-space deltas.
pub(super) struct InterceptorPlay {
    pointer: ComponentId,
    grip: ComponentId,
    pickup: ComponentId,
    chamber: ComponentId,
    events: ComponentId,
}
const RIGHT: usize = 1;
const INTERCEPTOR_GRAB_FRAME: usize = 60;
// First shot 1 s after the grab, then every 10 s at 75 Hz; trigger held 10 frames.
const INTERCEPTOR_FIRST_SHOT: usize = INTERCEPTOR_GRAB_FRAME + 75;
const INTERCEPTOR_SHOT_PERIOD: usize = 750;
const INTERCEPTOR_LOAD_LEAD: usize = 38;
const INTERCEPTOR_HEAD: [f32; 3] = [0., 1.65, 0.];
impl InterceptorPlay {
    pub(super) fn setup(scene: &Universe) -> Self {
        let grip = named(scene, "interceptor_sta_launcher_grip");
        Self {
            pointer: named(scene, "local_right_pointer"),
            grip,
            // The invisible hand-sized pickup cube, the grip's first renderable.
            pickup: scene.world.find_component(grip, "renderable").expect("launcher pickup cube"),
            chamber: named(scene, "interceptor_sta_launcher_chamber"),
            events: named(scene, "profile_bench_events"),
        }
    }
    /// Frames since the first shot's trigger, within the 10 s period.
    fn shot_phase(frame: usize) -> Option<usize> {
        (frame >= INTERCEPTOR_FIRST_SHOT).then(|| (frame - INTERCEPTOR_FIRST_SHOT) % INTERCEPTOR_SHOT_PERIOD)
    }
    /// Whether the trigger goes down this frame.
    pub(super) fn shot_due(frame: usize) -> bool {
        Self::shot_phase(frame) == Some(0)
    }
    pub(super) fn input(&self, scene: &mut Universe, view: openxr::View, frame: usize) {
        if frame == INTERCEPTOR_GRAB_FRAME {
            let origin = TransformSystem::world_position(&scene.world, self.pointer).unwrap_or_default();
            let target = TransformSystem::world_position(&scene.world, self.grip).unwrap_or_default();
            let d = [target[0] - origin[0], target[1] - origin[1], target[2] - origin[2]];
            let length = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-6);
            scene.command_queue.push_event(
                self.pickup,
                EventSignal::GrabStart {
                    pointer: self.pointer,
                    raycaster: self.pointer,
                    renderable: self.pickup,
                    target: self.grip,
                    ray_origin_world: origin,
                    ray_dir_world: [d[0] / length, d[1] / length, d[2] / length],
                },
            );
        }
        if Self::shot_due(frame + INTERCEPTOR_LOAD_LEAD) {
            scene.command_queue.push_event(
                self.events,
                EventSignal::DataEvent { name: "LoadLauncher".into(), payload: None },
            );
        }
        // Sweep about ±70° left/right and ±15° up/down, hand following the view.
        let t = frame.saturating_sub(INTERCEPTOR_GRAB_FRAME) as f32 / 75.;
        let yaw = (t * 0.45).sin() * 1.2;
        let pitch = (t * 0.7).sin() * 0.25;
        let rotation = crate::utils::math::quat_mul(
            crate::utils::math::quat_from_axis_angle([0., 1., 0.], yaw),
            crate::utils::math::quat_from_axis_angle([1., 0., 0.], pitch),
        );
        // The hand sways a few centimetres around its place in view.
        let sway = [(t * 1.3).sin() * 0.06, (t * 1.7).sin() * 0.05, (t * 0.9).cos() * 0.04];
        let offset = crate::utils::math::quat_rotate_vec3(
            rotation,
            [0.22 + sway[0], -0.35 + sway[1], -0.40 + sway[2]],
        );
        let hand = [
            INTERCEPTOR_HEAD[0] + offset[0],
            INTERCEPTOR_HEAD[1] + offset[1],
            INTERCEPTOR_HEAD[2] + offset[2],
        ];
        let quaternion = |q: [f32; 4]| openxr::Quaternionf {
            x: q[0],
            y: q[1],
            z: q[2],
            w: q[3],
        };
        let mut tracked = view;
        tracked.pose.orientation = quaternion(rotation);
        let hand_pose = openxr::Posef {
            orientation: quaternion(rotation),
            position: openxr::Vector3f {
                x: hand[0],
                y: hand[1],
                z: hand[2],
            },
        };
        let mut external = ExternalXrFrame {
            views: Some([tracked, tracked]),
            ..Default::default()
        };
        external.aim[RIGHT] = Some(hand_pose);
        external.grip[RIGHT] = Some(hand_pose);
        external.gamepad.active = true;
        external.gamepad.head_pose_rotation = Some(rotation);
        // Walk with the left stick after the grab: slow zero-mean oscillations,
        // so the player wanders a few metres without leaving the deck.
        if frame >= INTERCEPTOR_GRAB_FRAME {
            external.gamepad.hands[0].thumbstick = Some([(t * 0.37).sin() * 0.5, (t * 0.5).sin() * 0.7]);
        }
        // The grip stays down for the hand pose but never presses: a press
        // would start a ray grab of its own.
        let holding = frame >= INTERCEPTOR_GRAB_FRAME;
        external.input.grip_down[RIGHT] = holding;
        external.gamepad.hands[RIGHT].grip_pressed = Some((holding, if holding { 1. } else { 0. }));
        let phase = Self::shot_phase(frame);
        let firing = phase.is_some_and(|p| p < 10);
        external.input.trigger_pressed[RIGHT] = phase == Some(0);
        external.input.trigger_down[RIGHT] = firing;
        external.input.trigger_released[RIGHT] = phase == Some(10);
        external.gamepad.hands[RIGHT].trigger_pressed = Some((firing, if firing { 1. } else { 0. }));
        external.gamepad.hands[RIGHT].trigger_value = Some(if firing { 1. } else { 0. });
        scene.systems.xr.set_external_frame(Some(external));
    }
    /// One line half a second after the grab: where the hand and the grip
    /// are, so a missed grab can be diagnosed from the log.
    pub(super) fn report_grab(&self, scene: &Universe, frame: usize) {
        if frame != INTERCEPTOR_GRAB_FRAME + 38 {
            return;
        }
        eprintln!(
            "INTERCEPTOR_GRAB pointer={:?} grip={:?} held={}",
            TransformSystem::world_position(&scene.world, self.pointer),
            TransformSystem::world_position(&scene.world, self.grip),
            self.holding(scene)
        );
    }
    /// The launcher is in the right hand when its grip sits at the pointer.
    pub(super) fn holding(&self, scene: &Universe) -> bool {
        let grip = TransformSystem::world_position(&scene.world, self.grip);
        let pointer = TransformSystem::world_position(&scene.world, self.pointer);
        match (grip, pointer) {
            (Some(g), Some(p)) => {
                let d = [g[0] - p[0], g[1] - p[1], g[2] - p[2]];
                (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() < 0.35
            }
            _ => false,
        }
    }
    /// A round sits in the chamber; a loaded-to-empty change is a launch.
    pub(super) fn loaded(&self, scene: &Universe) -> bool {
        scene.world.children_of(self.chamber).iter().any(|&child| {
            scene.world.component_label(child).is_some_and(|label| label.ends_with("_initial_round"))
        })
    }
}
