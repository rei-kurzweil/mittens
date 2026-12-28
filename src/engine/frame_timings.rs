//! Live per-frame timings: where a frame's time goes, averaged over the last
//! whole second, for `Performance.get_timings_per_frame()` (and a `[Frame]`
//! line a second with `MITTENS_PROFILE=1`).
//!
//! CPU parts are always counted (a few clock reads a frame): the update
//! (systems plus scripts), the scripts alone (MMS callbacks and keyframes),
//! render prep (uploads, visual sync) and command recording (every view:
//! eyes, camera captures, the window). GPU time is measured only once asked
//! for (the API's first call, or the variable): timestamps bracket each
//! view's submitted commands, read back a few frames later without waiting,
//! and summed per frame. It stops again when nothing has asked for
//! timings for GPU_LAPSE (a hidden readout costs nothing).
use crate::engine::ecs::SignalKind;
use crate::engine::update_phases::{COUNT as PHASES, NAMES as PHASE_NAMES, Phase};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const GPU_LAPSE: Duration = Duration::from_millis(2500);
/// Signal kinds kept per second in `FrameTimings::signals_top`.
pub const SIGNALS_TOP: usize = 6;

/// What a dispatched signal was: an event (by its routing kind) or an
/// intent (by its kind name).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignalKey {
    Event(SignalKind),
    Intent(&'static str),
}

impl SignalKey {
    pub fn name(&self) -> String {
        match self {
            SignalKey::Event(kind) => format!("{kind:?}"),
            SignalKey::Intent(name) => (*name).to_string(),
        }
    }
}

/// One signal kind's share of a second: dispatches and time (handlers and
/// intent execution included) per frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SignalShare {
    pub key: SignalKey,
    pub per_frame: f64,
    pub ms: f64,
}

/// Signals one `process_signals` call dispatched, by kind, handed over once
/// when it ends (one lock a call, not one a signal).
#[derive(Default)]
pub struct SignalTally(Vec<(SignalKey, u32, Duration)>);
impl SignalTally {
    pub fn add(&mut self, key: SignalKey, elapsed: Duration) {
        match self.0.iter_mut().find(|(k, _, _)| *k == key) {
            Some((_, count, time)) => {
                *count += 1;
                *time += elapsed;
            }
            None => self.0.push((key, 1, elapsed)),
        }
    }
}
impl Drop for SignalTally {
    fn drop(&mut self) {
        if self.0.is_empty() {
            return;
        }
        if let Ok(mut state) = STATE.lock() {
            for &(key, count, elapsed) in &self.0 {
                let signals = &mut state.window.signals;
                match signals.iter_mut().find(|(k, _, _)| *k == key) {
                    Some((_, total, time)) => {
                        *total += u64::from(count);
                        *time += elapsed;
                    }
                    None => signals.push((key, u64::from(count), elapsed)),
                }
            }
        }
    }
}

/// Milliseconds per frame, averaged over the last whole second.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct FrameTimings {
    pub fps: f64,
    pub frame_ms: f64,
    /// The longest frame of the second (a hitch shows here, not in the mean).
    pub worst_frame_ms: f64,
    /// The whole update (systems, scripts and their commands).
    pub update_ms: f64,
    /// MMS callbacks and keyframe callbacks (part of the update).
    pub script_ms: f64,
    /// Before recording: mesh/texture uploads and visual sync.
    pub prep_ms: f64,
    /// Building every view's command buffers.
    pub record_ms: f64,
    /// Blocked on the XR runtime: its frame wait (the pacing it asks for)
    /// and the swapchain image wait.
    pub wait_ms: f64,
    /// The XR views' whole render (frame wait, recording, submit) and the
    /// window's (recording, present); Record and Wait are inside these.
    pub xr_ms: f64,
    /// Inside xr_ms: blocked until the GPU finished the views (the CPU and
    /// GPU don't overlap while it waits; with frame overlap it is
    /// what's left of the last frame's), and the runtime's end of frame.
    pub gpu_done_ms: f64,
    pub end_frame_ms: f64,
    /// From reading a frame's head and hand poses to the time the XR runtime
    /// predicts it is displayed; None without XR or the runtime's clock.
    pub display_lead_ms: Option<f64>,
    /// Share of frames whose GPU work was left running into the next update.
    pub overlapped: f64,
    pub window_ms: f64,
    /// The rest of the frame, in no part: the event loop and whatever runs
    /// between one frame's render and the next update.
    pub between_ms: f64,
    /// GPU busy time over every view; None until timestamps arrive.
    pub gpu_ms: Option<f64>,
    /// Views (eyes, captures, window) per frame.
    pub views: f64,
    /// Read once a second, all stored counts: components in the world,
    /// renderables (the renderer's instances) and how many of those are in
    /// a draw stream (not hidden by rooms, LOD or set_rendered, not
    /// invisible proxies), tallied when the draw cache rebuilds.
    pub components: usize,
    pub renderables: usize,
    pub drawn: usize,
    /// Lights registered, and those in the light buffer (not under a hidden
    /// subtree; the shader takes the first 64).
    pub lights: usize,
    pub drawn_lights: usize,
    /// Skinned renderables, and those drawn.
    pub skinned: usize,
    pub drawn_skinned: usize,
    /// Rigs posed and joint matrices computed per frame (hidden ones too:
    /// posing doesn't look at drawing).
    pub skins_updated: f64,
    pub joints_updated: f64,
    /// Transform writes in the avatar IK phase per frame, and the distinct
    /// transforms they touched (with IK deferral on; both 0 when it's off).
    pub ik_transform_writes: f64,
    pub ik_transforms_written: f64,
    /// Signals dispatched per frame (events and intents, every
    /// process_signals call), and the kinds that took the most time.
    pub signals: f64,
    pub signals_top: [Option<SignalShare>; SIGNALS_TOP],
    /// Zone observation per frame: event-enabled sensor zones, moving
    /// colliders observed, sensor/mover pairs whose bounds met (the broad
    /// phase passes; each then gets the exact overlap and sweep tests) and
    /// overlaps held.
    pub zone_sensors: f64,
    pub zone_movers: f64,
    pub zone_pairs: f64,
    pub zone_overlaps: f64,
    /// Fixed physics steps per frame, and per step: enabled bodies, those
    /// grounded and still as it started (they could sleep) and those it moved.
    pub physics_steps: f64,
    pub step_bodies: f64,
    pub step_resting: f64,
    pub step_moved: f64,
    /// Physics.raycast calls per frame (scripts' line-of-sight checks).
    pub raycasts: f64,
    /// Transform tree upkeep per frame: full rebuilds, patches (only the
    /// world roots that changed rebuilt) and world components their walks
    /// visited.
    pub tree_rebuilds: f64,
    pub tree_patches: f64,
    pub tree_nodes: f64,
    /// The update's and the render's phases (update_phases::NAMES), ms per
    /// frame: where the CPU's time goes. The update's are zero in test builds
    /// (the test profile has them).
    pub phases_ms: PhaseTimes,
}

/// Per-phase figures in update_phases order (an array this long has no
/// derived Default).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhaseTimes(pub [f64; PHASES]);
impl Default for PhaseTimes {
    fn default() -> Self {
        Self([0.0; PHASES])
    }
}

struct PhaseSums([Duration; PHASES]);
impl Default for PhaseSums {
    fn default() -> Self {
        Self([Duration::ZERO; PHASES])
    }
}

impl FrameTimings {
    /// The `count` most expensive phases, [(name, ms per frame)], most first.
    pub fn top_phases(&self, count: usize) -> Vec<(&'static str, f64)> {
        let mut all: Vec<_> = PHASE_NAMES.iter().copied().zip(self.phases_ms.0.iter().copied()).filter(|(_, ms)| *ms > 0.0).collect();
        all.sort_by(|a, b| b.1.total_cmp(&a.1));
        all.truncate(count);
        all
    }

    /// One phase's ms per frame by its update_phases name (0 if unknown).
    pub fn phase_ms(&self, name: &str) -> f64 {
        PHASE_NAMES
            .iter()
            .position(|&phase| phase == name)
            .map_or(0.0, |i| self.phases_ms.0[i])
    }
}

/// What `end_frame` counts once a second.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct WorldCounts {
    pub components: usize,
    pub renderables: usize,
    pub drawn: usize,
    pub lights: usize,
    pub drawn_lights: usize,
    pub skinned: usize,
    pub drawn_skinned: usize,
}

#[derive(Clone, Copy)]
pub enum Part {
    Update,
    Script,
    Prep,
    Record,
    Wait,
    Xr,
    Window,
    /// Blocked until the GPU finished the XR views (the completion fence).
    GpuDone,
    /// The XR runtime's end of frame (submitting the projection layer).
    EndFrame,
}
const PARTS: usize = 9;

#[derive(Default)]
struct Window {
    started: Option<Instant>,
    frames: u32,
    parts: [Duration; PARTS],
    gpu_ms: f64,
    gpu_samples: u32,
    display_lead_ms: f64,
    display_leads: u32,
    overlapped: u32,
    views: u32,
    worst: Duration,
    skins: u64,
    joints: u64,
    ik_writes: u64,
    ik_written: u64,
    phases: PhaseSums,
    signals: Vec<(SignalKey, u64, Duration)>,
    zones: [u64; 4],
    velocity: [u64; 4],
    raycasts: u64,
    tree: [u64; 3],
}

struct State {
    window: Window,
    latest: FrameTimings,
    /// When the timings were last asked for (GPU timing runs until GPU_LAPSE after).
    asked: Option<Instant>,
    last_frame: Option<Instant>,
}

static STATE: Mutex<State> = Mutex::new(State {
    window: Window { started: None, frames: 0, parts: [Duration::ZERO; PARTS], gpu_ms: 0.0, gpu_samples: 0, display_lead_ms: 0.0, display_leads: 0, overlapped: 0, views: 0, worst: Duration::ZERO, skins: 0, joints: 0, ik_writes: 0, ik_written: 0,
        phases: PhaseSums([Duration::ZERO; PHASES]), signals: Vec::new(), zones: [0; 4], velocity: [0; 4], raycasts: 0, tree: [0; 3] },
    latest: FrameTimings { fps: 0.0, frame_ms: 0.0, worst_frame_ms: 0.0, update_ms: 0.0, script_ms: 0.0, prep_ms: 0.0, record_ms: 0.0, wait_ms: 0.0, xr_ms: 0.0, gpu_done_ms: 0.0, end_frame_ms: 0.0, display_lead_ms: None, overlapped: 0.0, window_ms: 0.0, between_ms: 0.0, gpu_ms: None, views: 0.0, components: 0, renderables: 0, drawn: 0,
        lights: 0, drawn_lights: 0, skinned: 0, drawn_skinned: 0, skins_updated: 0.0, joints_updated: 0.0, ik_transform_writes: 0.0, ik_transforms_written: 0.0,
        signals: 0.0, signals_top: [None; SIGNALS_TOP], zone_sensors: 0.0, zone_movers: 0.0, zone_pairs: 0.0, zone_overlaps: 0.0,
        physics_steps: 0.0, step_bodies: 0.0, step_resting: 0.0, step_moved: 0.0, raycasts: 0.0,
        tree_rebuilds: 0.0, tree_patches: 0.0, tree_nodes: 0.0,
        phases_ms: PhaseTimes([0.0; PHASES]) },
    asked: None,
    last_frame: None,
});

fn print_enabled() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var("MITTENS_PROFILE").is_ok_and(|v| v == "1"))
}

/// Whether `MITTENS_PROFILE=1` asked for printed timings.
pub fn profile_printing() -> bool {
    print_enabled()
}

/// Whether the renderer should time views on the GPU.
pub fn gpu_wanted() -> bool {
    print_enabled() || STATE.lock().is_ok_and(|state| asked_recently(&state))
}

fn asked_recently(state: &State) -> bool {
    state.asked.is_some_and(|at| at.elapsed() < GPU_LAPSE)
}

pub fn add(part: Part, elapsed: Duration) {
    if let Ok(mut state) = STATE.lock() {
        state.window.parts[part as usize] += elapsed;
    }
}

/// Times its scope into `part`.
pub struct Scope(Part, Instant);
impl Drop for Scope {
    fn drop(&mut self) {
        add(self.0, self.1.elapsed());
    }
}
pub fn scope(part: Part) -> Scope {
    Scope(part, Instant::now())
}

/// One view's GPU span, whenever it was read back.
pub fn add_gpu_ms(ms: f64) {
    if let Ok(mut state) = STATE.lock() {
        state.window.gpu_ms += ms;
        state.window.gpu_samples += 1;
    }
}

/// One XR frame's time from reading its poses to its predicted display.
pub fn add_display_lead_ms(ms: f64) {
    if let Ok(mut state) = STATE.lock() {
        state.window.display_lead_ms += ms;
        state.window.display_leads += 1;
    }
}

/// A frame ended with its GPU work still running (frame overlap).
pub fn add_overlapped_frame() {
    if let Ok(mut state) = STATE.lock() {
        state.window.overlapped += 1;
    }
}

/// One skinning tick's posed rigs and joints.
pub fn add_skinning(skins: u32, joints: u32) {
    if skins == 0 {
        return;
    }
    if let Ok(mut state) = STATE.lock() {
        state.window.skins += u64::from(skins);
        state.window.joints += u64::from(joints);
    }
}

/// One avatar IK phase's transform writes and the distinct transforms.
pub fn add_ik_transforms(writes: usize, distinct: usize) {
    if let Ok(mut state) = STATE.lock() {
        state.window.ik_writes += writes as u64;
        state.window.ik_written += distinct as u64;
    }
}

/// One fixed physics step's bodies (VelocitySystem::step).
#[derive(Debug, Clone, Copy, Default)]
pub struct VelocityStepCounts {
    pub enabled: u32,
    pub resting: u32,
    pub moved: u32,
}
pub fn add_velocity_step(counts: VelocityStepCounts) {
    if let Ok(mut state) = STATE.lock() {
        let totals = &mut state.window.velocity;
        totals[0] += 1;
        totals[1] += u64::from(counts.enabled);
        totals[2] += u64::from(counts.resting);
        totals[3] += u64::from(counts.moved);
    }
}

/// One zone observation tick: sensors, movers, broad-phase pairs, overlaps held.
pub fn add_zone_observation(sensors: usize, movers: usize, pairs: usize, overlaps: usize) {
    if let Ok(mut state) = STATE.lock() {
        for (total, add) in state.window.zones.iter_mut().zip([sensors, movers, pairs, overlaps]) {
            *total += add as u64;
        }
    }
}

/// One tick's phase times (update_phases order).
pub fn add_phases(sums: &[Duration; PHASES]) {
    if let Ok(mut state) = STATE.lock() {
        for (total, add) in state.window.phases.0.iter_mut().zip(sums) {
            *total += *add;
        }
    }
}

/// Splits a stretch of rendering into phases: each `mark` gives the time
/// since the last one to a phase, and what's left when it drops (an early
/// return included) goes to `rest`.
pub(crate) struct PhaseLaps {
    last: Instant,
    rest: Phase,
    sums: [Duration; PHASES],
}
impl PhaseLaps {
    pub(crate) fn new(rest: Phase) -> Self {
        Self { last: Instant::now(), rest, sums: [Duration::ZERO; PHASES] }
    }
    pub(crate) fn mark(&mut self, phase: Phase) {
        let now = Instant::now();
        self.sums[phase as usize] += now.duration_since(self.last);
        self.last = now;
    }
}
impl Drop for PhaseLaps {
    fn drop(&mut self) {
        self.mark(self.rest);
        add_phases(&self.sums);
    }
}

/// One frame's transform tree upkeep: full rebuilds, patches, components visited.
pub fn add_transform_tree(rebuilds: usize, patches: usize, nodes: usize) {
    if let Ok(mut state) = STATE.lock() {
        for (total, add) in state.window.tree.iter_mut().zip([rebuilds, patches, nodes]) {
            *total += add as u64;
        }
    }
}

/// One Physics.raycast call.
pub fn add_raycast() {
    if let Ok(mut state) = STATE.lock() {
        state.window.raycasts += 1;
    }
}

pub fn add_view() {
    if let Ok(mut state) = STATE.lock() {
        state.window.views += 1;
    }
}

/// Call once per frame, after it has been rendered. `counts` runs only when
/// a second's figures are summed up.
pub fn end_frame(counts: impl FnOnce() -> WorldCounts) {
    let Ok(mut state) = STATE.lock() else {
        return;
    };
    let now = Instant::now();
    let started = *state.window.started.get_or_insert(now);
    state.window.frames += 1;
    if let Some(last) = state.last_frame.replace(now) {
        let frame = now.duration_since(last);
        if frame > state.window.worst {
            state.window.worst = frame;
        }
    }
    let seconds = now.duration_since(started).as_secs_f64();
    if seconds < 1.0 {
        return;
    }
    let gpu_on = print_enabled() || asked_recently(&state);
    let mut latest = summarize(&state.window, seconds, state.latest.gpu_ms, gpu_on);
    let counted = counts();
    latest.components = counted.components;
    latest.renderables = counted.renderables;
    latest.drawn = counted.drawn;
    latest.lights = counted.lights;
    latest.drawn_lights = counted.drawn_lights;
    latest.skinned = counted.skinned;
    latest.drawn_skinned = counted.drawn_skinned;
    state.latest = latest;
    state.window = Window { started: Some(now), ..Window::default() };
    drop(state);
    if print_enabled() {
        let gpu = latest.gpu_ms.map_or("--".to_string(), |ms| format!("{ms:.2}"));
        let top: Vec<String> = latest.top_phases(6).iter().map(|(name, ms)| format!("{name} {ms:.2}")).collect();
        eprintln!(
            "[Frame] {:.1} fps {:.2} ms (worst {:.1}) | update {:.2} (scripts {:.2}) | prep {:.2} | record {:.2} | wait {:.2} | xr {:.2} | window {:.2} | between {:.2} | gpu {gpu} over {:.1} views | {} components, {} of {} renderables drawn | lights {} of {} | skinned {} of {}, {:.0} rigs {:.0} joints posed",
            latest.fps, latest.frame_ms, latest.worst_frame_ms, latest.update_ms, latest.script_ms, latest.prep_ms, latest.record_ms, latest.wait_ms, latest.xr_ms, latest.window_ms, latest.between_ms, latest.views,
            latest.components, latest.drawn, latest.renderables, latest.drawn_lights, latest.lights,
            latest.drawn_skinned, latest.skinned, latest.skins_updated, latest.joints_updated
        );
        eprintln!("[Frame] systems: {}", top.join(" | "));
        let signals: Vec<String> = latest.signals_top.iter().flatten()
            .map(|share| format!("{} {:.1}x {:.2}", share.key.name(), share.per_frame, share.ms)).collect();
        eprintln!(
            "[Frame] signals {:.0}/frame: {} | zones {:.0} sensors x {:.0} movers, {:.0} pairs, {:.0} overlaps",
            latest.signals, signals.join(" | "), latest.zone_sensors, latest.zone_movers, latest.zone_pairs, latest.zone_overlaps
        );
        eprintln!(
            "[Frame] physics {:.1} steps/frame, per step {:.0} bodies, {:.0} resting, {:.0} moved | {:.1} raycasts/frame",
            latest.physics_steps, latest.step_bodies, latest.step_resting, latest.step_moved, latest.raycasts
        );
    }
}

fn summarize(window: &Window, seconds: f64, previous_gpu: Option<f64>, gpu_on: bool) -> FrameTimings {
    let frames = window.frames.max(1) as f64;
    let per_frame = |d: Duration| d.as_secs_f64() * 1000.0 / frames;
    let views = window.views as f64 / frames;
    // Spans read back this second, scaled to the views drawn per frame (the
    // readback lags and can skip a span that wasn't ready).
    let gpu_ms = if window.gpu_samples > 0 {
        Some(window.gpu_ms / window.gpu_samples as f64 * views.max(1.0))
    } else if gpu_on {
        previous_gpu
    } else {
        None
    };
    FrameTimings {
        fps: frames / seconds,
        frame_ms: seconds * 1000.0 / frames,
        worst_frame_ms: window.worst.as_secs_f64() * 1000.0,
        update_ms: per_frame(window.parts[Part::Update as usize]),
        script_ms: per_frame(window.parts[Part::Script as usize]),
        prep_ms: per_frame(window.parts[Part::Prep as usize]),
        record_ms: per_frame(window.parts[Part::Record as usize]),
        wait_ms: per_frame(window.parts[Part::Wait as usize]),
        xr_ms: per_frame(window.parts[Part::Xr as usize]),
        gpu_done_ms: per_frame(window.parts[Part::GpuDone as usize]),
        end_frame_ms: per_frame(window.parts[Part::EndFrame as usize]),
        display_lead_ms: (window.display_leads > 0)
            .then(|| window.display_lead_ms / window.display_leads as f64),
        overlapped: window.overlapped as f64 / frames,
        window_ms: per_frame(window.parts[Part::Window as usize]),
        between_ms: (seconds * 1000.0 / frames
            - per_frame(window.parts[Part::Update as usize])
            - per_frame(window.parts[Part::Prep as usize])
            - per_frame(window.parts[Part::Xr as usize])
            - per_frame(window.parts[Part::Window as usize]))
        .max(0.0),
        gpu_ms,
        views,
        skins_updated: window.skins as f64 / frames,
        joints_updated: window.joints as f64 / frames,
        ik_transform_writes: window.ik_writes as f64 / frames,
        ik_transforms_written: window.ik_written as f64 / frames,
        phases_ms: PhaseTimes(std::array::from_fn(|i| window.phases.0[i].as_secs_f64() * 1000.0 / frames)),
        signals: window.signals.iter().map(|&(_, count, _)| count).sum::<u64>() as f64 / frames,
        signals_top: {
            let mut by_time: Vec<_> = window.signals.iter().collect();
            by_time.sort_by(|a, b| b.2.cmp(&a.2));
            std::array::from_fn(|i| {
                by_time.get(i).map(|&&(key, count, time)| SignalShare {
                    key,
                    per_frame: count as f64 / frames,
                    ms: per_frame(time),
                })
            })
        },
        zone_sensors: window.zones[0] as f64 / frames,
        zone_movers: window.zones[1] as f64 / frames,
        zone_pairs: window.zones[2] as f64 / frames,
        zone_overlaps: window.zones[3] as f64 / frames,
        physics_steps: window.velocity[0] as f64 / frames,
        step_bodies: window.velocity[1] as f64 / window.velocity[0].max(1) as f64,
        step_resting: window.velocity[2] as f64 / window.velocity[0].max(1) as f64,
        step_moved: window.velocity[3] as f64 / window.velocity[0].max(1) as f64,
        raycasts: window.raycasts as f64 / frames,
        tree_rebuilds: window.tree[0] as f64 / frames,
        tree_patches: window.tree[1] as f64 / frames,
        tree_nodes: window.tree[2] as f64 / frames,
        ..FrameTimings::default()
    }
}

/// For probes that drive frames themselves (examples/profile-*.rs): the
/// figures gathered since the last drain, averaged over `frames` frames,
/// and a fresh window. Unlike end_frame it doesn't wait for a second of
/// wall time or count frames itself.
pub fn drain(frames: u32) -> FrameTimings {
    let Ok(mut state) = STATE.lock() else {
        return FrameTimings::default();
    };
    state.window.frames = frames.max(1);
    let seconds = state.window.started.map_or(1.0, |at| at.elapsed().as_secs_f64().max(1e-6));
    let drained = summarize(&state.window, seconds, None, false);
    state.window = Window { started: Some(Instant::now()), ..Window::default() };
    drained
}

/// The last second's timings; asking keeps GPU timing on for GPU_LAPSE.
pub fn ask() -> FrameTimings {
    let Ok(mut state) = STATE.lock() else {
        return FrameTimings::default();
    };
    state.asked = Some(Instant::now());
    state.latest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_of_frames_averages_per_frame() {
        let mut window = Window { frames: 90, views: 270, ..Window::default() };
        window.parts[Part::Script as usize] = Duration::from_millis(180);
        window.gpu_ms = 3.0 * 40.0;
        window.gpu_samples = 40;
        window.display_lead_ms = 45.0 * 30.0;
        window.display_leads = 45;
        window.overlapped = 45;
        let timings = summarize(&window, 1.0, None, true);
        assert!((timings.fps - 90.0).abs() < 1e-9);
        assert!((timings.script_ms - 2.0).abs() < 1e-9);
        assert!((timings.views - 3.0).abs() < 1e-9);
        // Averaged over the frames that had one.
        assert!((timings.display_lead_ms.unwrap() - 30.0).abs() < 1e-9);
        assert!((timings.overlapped - 0.5).abs() < 1e-9);
        // 3 ms a view, three views a frame.
        assert!((timings.gpu_ms.unwrap() - 9.0).abs() < 1e-9);
    }

    #[test]
    fn signal_kinds_rank_by_time_per_frame() {
        let mut window = Window { frames: 10, ..Window::default() };
        window.signals = vec![
            (SignalKey::Intent("update_transform"), 400, Duration::from_millis(20)),
            (SignalKey::Event(SignalKind::FrameTick), 10, Duration::from_millis(50)),
        ];
        window.zones = [30, 20, 100, 10];
        let timings = summarize(&window, 1.0, None, false);
        assert!((timings.signals - 41.0).abs() < 1e-9);
        let first = timings.signals_top[0].unwrap();
        assert_eq!(first.key, SignalKey::Event(SignalKind::FrameTick));
        assert!((first.ms - 5.0).abs() < 1e-9);
        let second = timings.signals_top[1].unwrap();
        assert_eq!(second.key.name(), "update_transform");
        assert!((second.per_frame - 40.0).abs() < 1e-9);
        assert!(timings.signals_top[2].is_none());
        assert!((timings.zone_pairs - 10.0).abs() < 1e-9);
    }
}
