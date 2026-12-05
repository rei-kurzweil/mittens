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
use crate::engine::update_phases::{COUNT as PHASES, NAMES as PHASE_NAMES};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const GPU_LAPSE: Duration = Duration::from_millis(2500);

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
    /// The update's phases (update_phases::NAMES), ms per frame: where the
    /// systems' time goes. Zero in test builds (the test profile has them).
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
}

#[derive(Default)]
struct Window {
    started: Option<Instant>,
    frames: u32,
    parts: [Duration; 5],
    gpu_ms: f64,
    gpu_samples: u32,
    views: u32,
    worst: Duration,
    skins: u64,
    joints: u64,
    phases: PhaseSums,
}

struct State {
    window: Window,
    latest: FrameTimings,
    /// When the timings were last asked for (GPU timing runs until GPU_LAPSE after).
    asked: Option<Instant>,
    last_frame: Option<Instant>,
}

static STATE: Mutex<State> = Mutex::new(State {
    window: Window { started: None, frames: 0, parts: [Duration::ZERO; 5], gpu_ms: 0.0, gpu_samples: 0, views: 0, worst: Duration::ZERO, skins: 0, joints: 0,
        phases: PhaseSums([Duration::ZERO; PHASES]) },
    latest: FrameTimings { fps: 0.0, frame_ms: 0.0, worst_frame_ms: 0.0, update_ms: 0.0, script_ms: 0.0, prep_ms: 0.0, record_ms: 0.0, wait_ms: 0.0, gpu_ms: None, views: 0.0, components: 0, renderables: 0, drawn: 0,
        lights: 0, drawn_lights: 0, skinned: 0, drawn_skinned: 0, skins_updated: 0.0, joints_updated: 0.0,
        phases_ms: PhaseTimes([0.0; PHASES]) },
    asked: None,
    last_frame: None,
});

fn print_enabled() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var("MITTENS_PROFILE").is_ok_and(|v| v == "1"))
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

/// One tick's phase times (update_phases order).
pub fn add_phases(sums: &[Duration; PHASES]) {
    if let Ok(mut state) = STATE.lock() {
        for (total, add) in state.window.phases.0.iter_mut().zip(sums) {
            *total += *add;
        }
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
            "[Frame] {:.1} fps {:.2} ms (worst {:.1}) | update {:.2} (scripts {:.2}) | prep {:.2} | record {:.2} | wait {:.2} | gpu {gpu} over {:.1} views | {} components, {} of {} renderables drawn | lights {} of {} | skinned {} of {}, {:.0} rigs {:.0} joints posed",
            latest.fps, latest.frame_ms, latest.worst_frame_ms, latest.update_ms, latest.script_ms, latest.prep_ms, latest.record_ms, latest.wait_ms, latest.views,
            latest.components, latest.drawn, latest.renderables, latest.drawn_lights, latest.lights,
            latest.drawn_skinned, latest.skinned, latest.skins_updated, latest.joints_updated
        );
        eprintln!("[Frame] systems: {}", top.join(" | "));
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
        gpu_ms,
        views,
        skins_updated: window.skins as f64 / frames,
        joints_updated: window.joints as f64 / frames,
        phases_ms: PhaseTimes(std::array::from_fn(|i| window.phases.0[i].as_secs_f64() * 1000.0 / frames)),
        ..FrameTimings::default()
    }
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
        let timings = summarize(&window, 1.0, None, true);
        assert!((timings.fps - 90.0).abs() < 1e-9);
        assert!((timings.script_ms - 2.0).abs() < 1e-9);
        assert!((timings.views - 3.0).abs() < 1e-9);
        // 3 ms a view, three views a frame.
        assert!((timings.gpu_ms.unwrap() - 9.0).abs() < 1e-9);
    }
}
