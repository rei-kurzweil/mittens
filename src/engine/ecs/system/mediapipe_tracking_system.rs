//! MediaPipe body tracking: the engine end of tools/mediapipe/pose_sidecar.py.
//!
//! Each frame, before avatar control and IK: poll one typed channel socket per
//! `MediaPipeTracking` component, decode the latest `mediapipe.body.v1` record
//! straight into fixed storage, filter it once per camera sample (One Euro),
//! extrapolate to the current frame, and express it in the component's Transform
//! space (calibrated facing, floor at y = 0). No MMS dispatch and no per-frame
//! allocation. Consumers read `pose(id)`; nothing here writes bones yet.
use super::TransformSystem;
use super::ik::debug_draw;
use crate::engine::ecs::component::MediaPipeTrackingComponent;
use crate::engine::ecs::{ComponentId, IntentValue, SignalEmitter, World};
use crate::engine::udp::UdpSystem;
use crate::engine::udp_channels::{ChannelEvent, ChannelSocket, Schema, SubscriptionId};
use crate::utils::math::{mat4_mul_vec4, quat_rotate_vec3, quat_rotation_y, vec3_add, vec3_len};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::time::{Duration, Instant};

pub const BODY_CHANNEL: &str = "mediapipe.body.v1";
/// Wire field names in `BodyLandmark` order; see tools/mediapipe/body_channel.py.
pub const BODY_LANDMARKS: [&str; LANDMARKS] = [
    "nose",
    "left_shoulder",
    "right_shoulder",
    "left_elbow",
    "right_elbow",
    "left_wrist",
    "right_wrist",
    "left_hip",
    "right_hip",
    "left_knee",
    "right_knee",
    "left_ankle",
    "right_ankle",
    "left_heel",
    "right_heel",
    "left_foot_index",
    "right_foot_index",
];
const AGE_FIELD: &str = "age_ms";
pub const LANDMARKS: usize = 17;
const LANES: usize = LANDMARKS * 4 + 1;

/// Index into `BodyPose::points`. After the nose, left/right alternate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub enum BodyLandmark {
    Nose,
    LeftShoulder,
    RightShoulder,
    LeftElbow,
    RightElbow,
    LeftWrist,
    RightWrist,
    LeftHip,
    RightHip,
    LeftKnee,
    RightKnee,
    LeftAnkle,
    RightAnkle,
    LeftHeel,
    RightHeel,
    LeftFootIndex,
    RightFootIndex,
}
use BodyLandmark as L;

const VISIBLE: f32 = 0.5;
/// No sample for this long: tracking is lost and consumers release.
const TRACK_TIMEOUT: Duration = Duration::from_millis(500);
/// A capture gap this long restarts the filters instead of smoothing across it.
const FILTER_RESET: f32 = 0.5;
const MAX_EXTRAPOLATION: f32 = 0.1;
const D_CUTOFF: f32 = 1.0;
/// A failed bind retries (an avatar swap can briefly hold the old port).
const BIND_RETRY: Duration = Duration::from_secs(1);
/// Floor below the hips when no foot is visible and nothing is calibrated.
const DEFAULT_FLOOR: f32 = -0.9;
const FEET: [L; 6] = [
    L::LeftAnkle,
    L::RightAnkle,
    L::LeftHeel,
    L::RightHeel,
    L::LeftFootIndex,
    L::RightFootIndex,
];
const SEGMENTS: [(L, L); 18] = [
    (L::LeftShoulder, L::RightShoulder),
    (L::LeftHip, L::RightHip),
    (L::LeftShoulder, L::LeftHip),
    (L::RightShoulder, L::RightHip),
    (L::LeftShoulder, L::LeftElbow),
    (L::LeftElbow, L::LeftWrist),
    (L::RightShoulder, L::RightElbow),
    (L::RightElbow, L::RightWrist),
    (L::LeftHip, L::LeftKnee),
    (L::LeftKnee, L::LeftAnkle),
    (L::RightHip, L::RightKnee),
    (L::RightKnee, L::RightAnkle),
    (L::LeftAnkle, L::LeftHeel),
    (L::LeftHeel, L::LeftFootIndex),
    (L::LeftAnkle, L::LeftFootIndex),
    (L::RightAnkle, L::RightHeel),
    (L::RightHeel, L::RightFootIndex),
    (L::RightAnkle, L::RightFootIndex),
];
const LEFT_COLOR: [f32; 4] = [0.3, 0.75, 1.0, 1.0];
const RIGHT_COLOR: [f32; 4] = [1.0, 0.55, 0.25, 1.0];
const CENTER_COLOR: [f32; 4] = [0.9, 0.9, 0.9, 1.0];
const BEAM: f32 = 0.018;

pub fn body_schema() -> Schema {
    use meow_meow_script::{RecordType, TypeTag};
    let mut fields: std::collections::BTreeMap<String, TypeTag> = BODY_LANDMARKS
        .iter()
        .map(|name| (name.to_string(), TypeTag::Vec4))
        .collect();
    fields.insert(AGE_FIELD.into(), TypeTag::F32);
    Schema::record(RecordType(fields)).expect("body record fits the channel limits")
}

/// The tracked body in the component's Transform space, metres, floor at y = 0.
#[derive(Debug, Clone, Copy, Default)]
pub struct BodyPose {
    pub points: [[f32; 3]; LANDMARKS],
    pub valid: [bool; LANDMARKS],
    pub tracking: bool,
}

impl BodyPose {
    pub fn point(&self, landmark: BodyLandmark) -> Option<[f32; 3]> {
        let i = landmark as usize;
        self.valid[i].then_some(self.points[i])
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct OneEuro {
    x: [f32; 3],
    dx: [f32; 3],
    primed: bool,
}

impl OneEuro {
    fn update(&mut self, raw: [f32; 3], dt: f32, min_cutoff: f32, beta: f32) {
        if !self.primed {
            *self = Self {
                x: raw,
                dx: [0.; 3],
                primed: true,
            };
            return;
        }
        let a_d = alpha(D_CUTOFF, dt);
        for i in 0..3 {
            let speed = (raw[i] - self.x[i]) / dt;
            self.dx[i] += a_d * (speed - self.dx[i]);
        }
        let a = alpha(min_cutoff + beta * vec3_len(self.dx), dt);
        for i in 0..3 {
            self.x[i] += a * (raw[i] - self.x[i]);
        }
    }
    fn at(&self, horizon: f32) -> [f32; 3] {
        std::array::from_fn(|i| self.x[i] + self.dx[i] * horizon)
    }
}

fn alpha(cutoff: f32, dt: f32) -> f32 {
    let tau = 1.0 / (2.0 * std::f32::consts::PI * cutoff.max(1e-3));
    1.0 / (1.0 + tau / dt)
}

/// Lane offsets of each landmark and of `age_ms` in canonical field order.
#[derive(Debug, Clone, Copy)]
struct Layout {
    landmarks: [usize; LANDMARKS],
    age: usize,
}

impl Layout {
    fn new() -> Self {
        let mut names: Vec<&str> = BODY_LANDMARKS.iter().copied().collect();
        names.push(AGE_FIELD);
        names.sort_unstable();
        let mut layout = Self {
            landmarks: [0; LANDMARKS],
            age: 0,
        };
        let mut offset = 0;
        for name in names {
            if name == AGE_FIELD {
                layout.age = offset;
                offset += 1;
            } else {
                let i = BODY_LANDMARKS.iter().position(|n| *n == name).unwrap();
                layout.landmarks[i] = offset;
                offset += 4;
            }
        }
        layout
    }
}

#[derive(Debug, Clone, Copy)]
struct Calibration {
    facing: [f32; 4],
    /// Floor height below the hips, before scale.
    floor: f32,
}

struct DebugFigure {
    root: ComponentId,
    segments: [ComponentId; SEGMENTS.len() + 1],
    visible: bool,
}

struct Tracker {
    socket: Option<ChannelSocket>,
    subscription: Option<SubscriptionId>,
    /// Listen and sidecar addresses the socket was made for.
    addresses: (String, String),
    next_bind: Option<Instant>,
    reported_error: bool,
    layout: Layout,
    lanes: [f32; LANES],
    last_sequence: u64,
    filters: [OneEuro; LANDMARKS],
    visibility: [f32; LANDMARKS],
    capture: Option<Instant>,
    received: Option<Instant>,
    calibration: Option<Calibration>,
    pose: BodyPose,
    debug: Option<DebugFigure>,
}

impl Tracker {
    fn new() -> Self {
        Self {
            socket: None,
            subscription: None,
            addresses: (String::new(), String::new()),
            next_bind: None,
            reported_error: false,
            layout: Layout::new(),
            lanes: [0.; LANES],
            last_sequence: 0,
            filters: [OneEuro::default(); LANDMARKS],
            visibility: [0.; LANDMARKS],
            capture: None,
            received: None,
            calibration: None,
            pose: BodyPose::default(),
            debug: None,
        }
    }
}

#[derive(Default)]
pub struct MediaPipeTrackingSystem {
    trackers: HashMap<ComponentId, Tracker>,
    removed: Vec<ComponentId>,
    /// Debug figures of removed components, deleted on the next tick.
    orphaned: Vec<ComponentId>,
}

impl std::fmt::Debug for MediaPipeTrackingSystem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MediaPipeTrackingSystem")
            .field("trackers", &self.trackers.len())
            .finish()
    }
}

/// Settings copied out of the component so the world stays free to borrow.
#[derive(Clone, Copy)]
struct Settings {
    mirror: bool,
    scale: f32,
    min_cutoff: f32,
    beta: f32,
    prediction: f32,
    debug: bool,
    calibrate: bool,
}

impl MediaPipeTrackingSystem {
    pub fn register(&mut self, id: ComponentId) {
        self.trackers.entry(id).or_insert_with(Tracker::new);
    }

    pub fn remove(&mut self, id: ComponentId) {
        if let Some(tracker) = self.trackers.remove(&id) {
            self.orphaned.extend(tracker.debug.map(|figure| figure.root));
        }
    }

    /// The latest tracked body for a `MediaPipeTracking` component.
    pub fn pose(&self, id: ComponentId) -> Option<&BodyPose> {
        self.trackers.get(&id).map(|tracker| &tracker.pose)
    }

    pub fn tick_with_udp(&mut self, world: &mut World, emit: &mut dyn SignalEmitter, udp: &UdpSystem) {
        for root in self.orphaned.drain(..) {
            emit.push_intent_now(root, IntentValue::RemoveSubtree { component_id: root });
        }
        if self.trackers.is_empty() {
            return;
        }
        let now = Instant::now();
        for (&id, tracker) in &mut self.trackers {
            let Some(component) = world.get_component_by_id_as_mut::<MediaPipeTrackingComponent>(id)
            else {
                self.removed.push(id);
                continue;
            };
            let settings = Settings {
                mirror: component.mirror,
                scale: component.scale,
                min_cutoff: component.min_cutoff,
                beta: component.beta,
                prediction: component.prediction_ms.max(0.) / 1000.,
                debug: component.debug,
                calibrate: std::mem::take(&mut component.calibrate_requested),
            };
            if tracker.addresses.0 != component.listen || tracker.addresses.1 != component.sidecar {
                tracker.addresses = (component.listen.clone(), component.sidecar.clone());
                tracker.next_bind = Some(now);
            }
            if tracker.next_bind.is_some_and(|at| now >= at) {
                connect(tracker, udp, now);
            }
            receive(tracker, settings, now);
            solve(tracker, settings, now);
            if let Some(component) = world.get_component_by_id_as_mut::<MediaPipeTrackingComponent>(id)
            {
                component.tracking = tracker.pose.tracking;
                component.calibrated = tracker.calibration.is_some();
                component.latency_ms = tracker.lanes[tracker.layout.age];
            }
            draw(world, emit, id, tracker, settings.debug);
        }
        for id in self.removed.drain(..) {
            if let Some(tracker) = self.trackers.remove(&id) {
                if let Some(figure) = tracker.debug {
                    emit.push_intent_now(
                        figure.root,
                        IntentValue::RemoveSubtree {
                            component_id: figure.root,
                        },
                    );
                }
            }
        }
    }
}

fn connect(tracker: &mut Tracker, udp: &UdpSystem, now: Instant) {
    let retrying = tracker.next_bind.is_some() && tracker.socket.is_none() && tracker.reported_error;
    tracker.next_bind = None;
    tracker.socket = None;
    tracker.subscription = None;
    tracker.reported_error = false;
    tracker.last_sequence = 0;
    tracker.received = None;
    let (listen, sidecar) = &tracker.addresses;
    let result = (|| -> Result<(ChannelSocket, SubscriptionId), String> {
        let listen: SocketAddr = listen.parse().map_err(|e| format!("listen '{listen}': {e}"))?;
        let sidecar: SocketAddr = sidecar.parse().map_err(|e| format!("from '{sidecar}': {e}"))?;
        let mut socket = ChannelSocket::bind_on(udp, listen).map_err(|e| e.to_string())?;
        let subscription = socket
            .subscribe(sidecar, BODY_CHANNEL, body_schema())
            .map_err(|e| e.to_string())?;
        Ok((socket, subscription))
    })();
    match result {
        Ok((socket, subscription)) => {
            eprintln!("[MediaPipeTracking] listening on {listen} for sidecar {sidecar}");
            tracker.socket = Some(socket);
            tracker.subscription = Some(subscription);
        }
        Err(error) => {
            if !retrying {
                eprintln!("[MediaPipeTracking] {error}; retrying every second");
            }
            tracker.reported_error = true;
            tracker.next_bind = Some(now + BIND_RETRY);
        }
    }
}

fn receive(tracker: &mut Tracker, settings: Settings, now: Instant) {
    let (Some(socket), Some(subscription)) = (tracker.socket.as_mut(), tracker.subscription) else {
        return;
    };
    if let Err(error) = socket.poll(now) {
        if !tracker.reported_error {
            tracker.reported_error = true;
            eprintln!("[MediaPipeTracking] receive failed: {error}");
        }
    }
    for event in socket.drain_events() {
        match event {
            ChannelEvent::Ready(_) => eprintln!("[MediaPipeTracking] sidecar connected"),
            ChannelEvent::Lost(_) => eprintln!("[MediaPipeTracking] sidecar lost"),
            ChannelEvent::SchemaMismatch(_) => eprintln!(
                "[MediaPipeTracking] sidecar sends a different {BODY_CHANNEL} layout; update tools/mediapipe"
            ),
            _ => {}
        }
    }
    let Some(sample) = socket.sample(subscription) else {
        return;
    };
    if sample.sequence == tracker.last_sequence
        || sample.schema.decode_numeric(sample.bytes, &mut tracker.lanes).is_err()
    {
        return;
    }
    tracker.last_sequence = sample.sequence;
    let age = (tracker.lanes[tracker.layout.age] / 1000.).clamp(0., 1.);
    let capture = now.checked_sub(Duration::from_secs_f32(age)).unwrap_or(now);
    let dt = tracker
        .capture
        .map(|previous| capture.saturating_duration_since(previous).as_secs_f32())
        .unwrap_or(f32::INFINITY);
    let gap = tracker
        .received
        .is_none_or(|received| now.saturating_duration_since(received) > TRACK_TIMEOUT);
    if gap || dt > FILTER_RESET {
        tracker.filters = [OneEuro::default(); LANDMARKS];
    }
    let dt = dt.clamp(1. / 240., FILTER_RESET);
    for i in 0..LANDMARKS {
        // Mirror: your left side drives the avatar's right, reflected in X.
        let source = if settings.mirror && i > 0 { i + 1 - 2 * ((i + 1) % 2) } else { i };
        let at = tracker.layout.landmarks[source];
        let [x, y, z, visibility] = [0, 1, 2, 3].map(|k| tracker.lanes[at + k]);
        let raw = [if settings.mirror { -x } else { x }, y, z];
        tracker.filters[i].update(raw, dt, settings.min_cutoff, settings.beta);
        tracker.visibility[i] = visibility;
    }
    tracker.capture = Some(capture);
    tracker.received = Some(now);
}

fn solve(tracker: &mut Tracker, settings: Settings, now: Instant) {
    let since = tracker
        .received
        .map(|received| now.saturating_duration_since(received));
    tracker.pose.tracking = since.is_some_and(|since| since <= TRACK_TIMEOUT);
    if !tracker.pose.tracking {
        tracker.pose.valid = [false; LANDMARKS];
        return;
    }
    // Fill the gap between camera samples, plus any requested lead.
    let horizon = (since.unwrap().as_secs_f32() + settings.prediction).min(MAX_EXTRAPOLATION);
    let raw: [[f32; 3]; LANDMARKS] = std::array::from_fn(|i| tracker.filters[i].at(horizon));
    let visible: [bool; LANDMARKS] = std::array::from_fn(|i| tracker.visibility[i] >= VISIBLE);
    if settings.calibrate {
        tracker.calibration = calibrate(&raw, &visible).or(tracker.calibration);
        match tracker.calibration {
            Some(c) => eprintln!(
                "[MediaPipeTracking] calibrated: facing {:.0} deg, hips {:.2} m above the floor",
                2. * c.facing[1].atan2(c.facing[3]).to_degrees(),
                -c.floor
            ),
            None => eprintln!("[MediaPipeTracking] calibrate: shoulders, hips and feet must be visible"),
        }
    }
    let facing = tracker.calibration.map_or([0., 0., 0., 1.], |c| c.facing);
    let turned = raw.map(|p| quat_rotate_vec3(facing, p));
    let floor = tracker
        .calibration
        .map(|c| c.floor)
        .or_else(|| lowest_foot(&turned, &visible))
        .unwrap_or(DEFAULT_FLOOR);
    for i in 0..LANDMARKS {
        tracker.pose.points[i] = vec3_add(
            turned[i].map(|v| v * settings.scale),
            [0., -floor * settings.scale, 0.],
        );
    }
    tracker.pose.valid = visible;
}

/// Facing that turns the body's left to +X (forward +Z), and the floor below.
fn calibrate(raw: &[[f32; 3]; LANDMARKS], visible: &[bool; LANDMARKS]) -> Option<Calibration> {
    let side = |l: L, r: L| {
        (visible[l as usize] && visible[r as usize])
            .then(|| [0, 2].map(|k| raw[l as usize][k] - raw[r as usize][k]))
    };
    let [x, z] = match (side(L::LeftShoulder, L::RightShoulder), side(L::LeftHip, L::RightHip)) {
        (Some(a), Some(b)) => [a[0] + b[0], a[1] + b[1]],
        (Some(a), None) | (None, Some(a)) => a,
        (None, None) => return None,
    };
    if x.hypot(z) < 0.05 {
        return None;
    }
    let facing = quat_rotation_y(-(-z).atan2(x));
    let turned = raw.map(|p| quat_rotate_vec3(facing, p));
    Some(Calibration {
        facing,
        floor: lowest_foot(&turned, visible)?,
    })
}

fn lowest_foot(points: &[[f32; 3]; LANDMARKS], visible: &[bool; LANDMARKS]) -> Option<f32> {
    FEET.iter()
        .filter(|&&foot| visible[foot as usize])
        .map(|&foot| points[foot as usize][1])
        .reduce(f32::min)
}

fn draw(world: &mut World, emit: &mut dyn SignalEmitter, id: ComponentId, tracker: &mut Tracker, debug: bool) {
    if !debug {
        if let Some(figure) = tracker.debug.take() {
            emit.push_intent_now(
                figure.root,
                IntentValue::RemoveSubtree {
                    component_id: figure.root,
                },
            );
        }
        return;
    }
    let figure = tracker.debug.get_or_insert_with(|| spawn_figure(world, emit));
    let pose = &tracker.pose;
    if !pose.tracking {
        if figure.visible {
            figure.visible = false;
            for segment in figure.segments {
                debug_draw::segment(emit, segment, None, BEAM);
            }
        }
        return;
    }
    figure.visible = true;
    let anchor = TransformSystem::world_model(world, id);
    let to_world = |p: [f32; 3]| match anchor {
        Some(m) => {
            let w = mat4_mul_vec4(m, [p[0], p[1], p[2], 1.]);
            [w[0], w[1], w[2]]
        }
        None => p,
    };
    for (k, (a, b)) in SEGMENTS.iter().enumerate() {
        let ends = pose.point(*a).zip(pose.point(*b)).map(|(a, b)| [to_world(a), to_world(b)]);
        debug_draw::segment(emit, figure.segments[k], ends, BEAM);
    }
    let neck = pose
        .point(L::LeftShoulder)
        .zip(pose.point(L::RightShoulder))
        .map(|(l, r)| -> [f32; 3] { std::array::from_fn(|k| (l[k] + r[k]) * 0.5) });
    let head = neck.zip(pose.point(L::Nose)).map(|(n, h)| [to_world(n), to_world(h)]);
    debug_draw::segment(emit, figure.segments[SEGMENTS.len()], head, BEAM);
}

fn spawn_figure(world: &mut World, emit: &mut dyn SignalEmitter) -> DebugFigure {
    let (root, parent) = debug_draw::canvas(world, "mediapipe_tracking_debug");
    let side = |l: L| BODY_LANDMARKS[l as usize].split('_').next();
    let color = |k: usize| match SEGMENTS.get(k) {
        Some(&(a, b)) if side(a) == side(b) => match side(a) {
            Some("left") => LEFT_COLOR,
            Some("right") => RIGHT_COLOR,
            _ => CENTER_COLOR,
        },
        _ => CENTER_COLOR,
    };
    let segments = std::array::from_fn(|k| debug_draw::beam(world, parent, color(k)).0);
    world.init_component_tree(root, emit);
    DebugFigure {
        root,
        segments,
        visible: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_matches_canonical_field_order() {
        let layout = Layout::new();
        // "age_ms" sorts first, then "left_ankle", "left_elbow", ...
        assert_eq!(layout.age, 0);
        assert_eq!(layout.landmarks[L::LeftAnkle as usize], 1);
        assert_eq!(layout.landmarks[L::LeftElbow as usize], 5);
        // Eight left_* fields precede "nose".
        assert_eq!(layout.landmarks[L::Nose as usize], 1 + 4 * 8);
        assert_eq!(layout.landmarks[L::RightWrist as usize], LANES - 4);
        assert_eq!(body_schema().numeric_len(), Some(LANES));
    }

    #[test]
    fn mirror_source_swaps_sides() {
        let source = |i: usize| if i > 0 { i + 1 - 2 * ((i + 1) % 2) } else { i };
        assert_eq!(source(L::Nose as usize), L::Nose as usize);
        assert_eq!(source(L::LeftShoulder as usize), L::RightShoulder as usize);
        assert_eq!(source(L::RightFootIndex as usize), L::LeftFootIndex as usize);
    }

    #[test]
    fn calibration_turns_left_to_plus_x_and_finds_the_floor() {
        let mut raw = [[0.; 3]; LANDMARKS];
        // Subject turned 90 degrees: their left points toward -Z.
        raw[L::LeftShoulder as usize] = [0., 0.5, -0.18];
        raw[L::RightShoulder as usize] = [0., 0.5, 0.18];
        raw[L::LeftHip as usize] = [0., 0., -0.1];
        raw[L::RightHip as usize] = [0., 0., 0.1];
        raw[L::LeftHeel as usize] = [0., -0.92, -0.1];
        raw[L::RightHeel as usize] = [0., -0.9, 0.1];
        let mut visible = [false; LANDMARKS];
        for l in [L::LeftShoulder, L::RightShoulder, L::LeftHip, L::RightHip, L::LeftHeel, L::RightHeel] {
            visible[l as usize] = true;
        }
        let c = calibrate(&raw, &visible).unwrap();
        let left = quat_rotate_vec3(c.facing, raw[L::LeftShoulder as usize]);
        assert!(left[0] > 0.17 && left[2].abs() < 1e-4, "{left:?}");
        assert!((c.floor + 0.92).abs() < 1e-4);
    }

    #[test]
    fn one_euro_tracks_a_step_and_extrapolates_motion() {
        let mut filter = OneEuro::default();
        filter.update([0.; 3], 1. / 30., 1.5, 0.5);
        for _ in 0..30 {
            filter.update([1., 0., 0.], 1. / 30., 1.5, 0.5);
        }
        assert!((filter.x[0] - 1.).abs() < 0.02, "{:?}", filter.x);
        let mut moving = OneEuro::default();
        for k in 0..30 {
            moving.update([k as f32 / 30., 0., 0.], 1. / 30., 1.5, 0.5);
        }
        assert!(moving.at(0.05)[0] > moving.x[0]);
    }
}
