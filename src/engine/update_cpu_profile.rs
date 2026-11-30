//! Opt-in test-only update timings. Fixed counters; no logging in timed stages.
use meow_meow_script as mms;
use std::{cell::RefCell, time::Instant};
#[derive(Clone, Copy)]
#[repr(usize)]
pub(crate) enum Phase {
    UniverseStart,
    SystemsTick,
    RuntimeCallbacks,
    FinalCommands,
    UniverseTail,
    SystemInput,
    GltfImports,
    PreFrameFlush,
    FrameDispatch,
    VisualsAudioClock,
    Animation,
    AnimationFlush,
    TransformOperators,
    TransformTick,
    Skinning,
    Bvh,
    ContactBeforeVelocity,
    VelocityIntegrate,
    VelocityFlush,
    VelocityContact,
    CameraXr,
    XrInputContact,
    RayGestureInput,
    AvatarIk,
    HandTracking,
    SecondaryMotion,
    SpringPropagation,
    SpringVisualsSkin,
    LayoutTail,
    VisualPublication,
    HostQuery,
    HostValidation,
    HostMethod,
    HostOther,
    CallbackLeaseEnter,
    CallbackInvoke,
    CallbackLeaseExit,
    FinalFlush,
    FinalSignals,
    FinalFlushAfterSignals,
    FinalMaterialAudio,
}
const COUNT: usize = 41;
const NAMES: [&str; COUNT] = [
    "universe_start",
    "systems_tick_total",
    "runtime_callbacks",
    "final_commands",
    "universe_tail",
    "input_and_signals",
    "gltf_imports_and_flush",
    "pre_frame_flush",
    "frame_tick_dispatch",
    "visualization_audio_clock",
    "animation",
    "animation_signals_transitions",
    "transform_operators",
    "transform_tick",
    "initial_skinning",
    "initial_bvh",
    "contact_before_velocity",
    "velocity_integrate",
    "velocity_command_flush",
    "velocity_contacts",
    "camera_xr",
    "xr_input_and_contact",
    "ray_gesture_input",
    "avatar_ik_and_flush",
    "hand_tracking",
    "secondary_motion",
    "spring_propagation",
    "spring_visuals_and_skinning",
    "layout_and_final_flush",
    "visual_publication",
    "host_query",
    "host_validation",
    "host_method",
    "host_other",
    "callback_lease_enter",
    "callback_invoke",
    "callback_lease_exit",
    "final_command_flush",
    "final_signal_drain",
    "final_command_flush_after_signals",
    "final_material_audio_settings",
];
struct State {
    enabled: bool,
    milliseconds: [f64; COUNT],
    velocity_steps: usize,
    counters: [u64; 17],
    callback_labels: std::collections::BTreeMap<u64, String>,
    callback_samples: std::collections::BTreeMap<u64, (u64, f64)>,
    transform_sites: std::collections::BTreeMap<(&'static str, u32), SiteSample>,
    transform_targets: std::collections::BTreeMap<String, (u64, u64)>,
    walked_below: std::collections::BTreeMap<crate::engine::ecs::ComponentId, u64>,
    query_sites: std::collections::BTreeMap<(&'static str, u32), QuerySite>,
    spring_rebinds: std::collections::BTreeMap<(&'static str, String), u64>,
}
thread_local! {static STATE: RefCell<State> = const {RefCell::new(State {enabled:false,milliseconds:[0.;COUNT],velocity_steps:0,counters:[0;17],callback_labels:std::collections::BTreeMap::new(),callback_samples:std::collections::BTreeMap::new(),transform_sites:std::collections::BTreeMap::new(),transform_targets:std::collections::BTreeMap::new(),walked_below:std::collections::BTreeMap::new(),query_sites:std::collections::BTreeMap::new(),spring_rebinds:std::collections::BTreeMap::new()})};}
pub(crate) fn enable(enabled: bool) {
    STATE.with_borrow_mut(|s| s.enabled = enabled);
}
pub(crate) fn velocity_steps(count: usize) {
    STATE.with_borrow_mut(|s| {
        if s.enabled {
            s.velocity_steps += count;
        }
    });
}
pub(crate) fn snapshot() -> serde_json::Value {
    STATE.with_borrow(|s|serde_json::json!({"stages_ms":NAMES.iter().enumerate().map(|(i,&name)|(name,s.milliseconds[i])).collect::<std::collections::BTreeMap<_,_>>(),"velocity_steps":s.velocity_steps,"host_counters":s.counters,"transform_change_sites":s.transform_sites.iter().map(|(&(file,line),site)|serde_json::json!({"site":format!("{file}:{line}"),"count":site.calls,"propagate_nodes":site.propagate_nodes,"bvh_nodes":site.bvh_nodes,"rewalked_nodes":site.rewalked_nodes,"ms":site.ms})).collect::<Vec<_>>(),"transform_change_targets":s.transform_targets.iter().map(|(name,&(calls,nodes))|serde_json::json!({"target":name,"count":calls,"propagate_nodes":nodes})).collect::<Vec<_>>(),"world_query_sites":s.query_sites.iter().map(|(&(file,line),site)|serde_json::json!({"site":format!("{file}:{line}"),"count":site.calls,"ms":site.ms,"selector":site.selector})).collect::<Vec<_>>(),"secondary_motion_rebinds":s.spring_rebinds.iter().map(|((trigger,name),&count)|serde_json::json!({"trigger":trigger,"component":name,"count":count})).collect::<Vec<_>>(),"callbacks":s.callback_samples.iter().filter(|(_,v)|v.0>0).map(|(id,&(count,ms))|serde_json::json!({"id":id,"label":s.callback_labels.get(id),"count":count,"ms":ms})).collect::<Vec<_>>()}))
}
pub(crate) struct Timer {
    last: Option<Instant>,
}
impl Timer {
    pub(crate) fn begin_frame() -> Self {
        STATE.with_borrow_mut(|s| {
            s.milliseconds.fill(0.);
            s.velocity_steps = 0;
            s.counters.fill(0);
            for sample in s.callback_samples.values_mut() {
                *sample = (0, 0.);
            }
            s.transform_sites.clear();
            s.transform_targets.clear();
            s.walked_below.clear();
            s.query_sites.clear();
            s.spring_rebinds.clear();
        });
        Self::new()
    }
    pub(crate) fn new() -> Self {
        Self {
            last: STATE.with_borrow(|s| s.enabled.then(Instant::now)),
        }
    }
    pub(crate) fn mark(&mut self, phase: Phase) {
        if let Some(previous) = self.last {
            let now = Instant::now();
            self.last = Some(now);
            STATE.with_borrow_mut(|s| {
                s.milliseconds[phase as usize] += now.duration_since(previous).as_secs_f64() * 1000.
            });
        }
    }
}

// Counter order: callbacks, queries, validations, validated handles, methods,
// other requests, pickup queries, VelocityChanged callbacks, world queries
// (`World::run_query`, any caller), then the transform fan-out counters
// below. Host timings nest inside callback timings.
pub(crate) fn callbacks(count: usize) {
    STATE.with_borrow_mut(|s| {
        if s.enabled {
            s.counters[0] += count as u64;
        }
    });
}
/// Calls and time for one `World` selector query call site; `selector` is
/// the first one it ran this frame.
#[derive(Default)]
pub(crate) struct QuerySite {
    calls: u64,
    ms: f64,
    selector: String,
}
/// Start timing one `World` selector query; pass the result to
/// `world_query_site`. None when profiling is off.
pub(crate) fn world_query_begin() -> Option<Instant> {
    STATE.with_borrow(|s| s.enabled.then(Instant::now))
}
/// Count a `World` selector query (`find_component`, `find_all_components`,
/// `component_matches_selector`) and charge it to its call site.
pub(crate) fn world_query_site(
    site: &'static std::panic::Location<'static>,
    started: Option<Instant>,
    selector: &str,
) {
    let Some(at) = started else {
        return;
    };
    STATE.with_borrow_mut(|s| {
        s.counters[8] += 1;
        let sample = s.query_sites.entry((site.file(), site.line())).or_default();
        if sample.calls == 0 {
            sample.selector = selector.to_string();
        }
        sample.calls += 1;
        sample.ms += at.elapsed().as_secs_f64() * 1000.;
    });
}

/// Transform fan-out (docs/bugs/transform-change-fan-out.md).
#[derive(Clone, Copy)]
pub(crate) enum TransformCount {
    /// `SystemWorld::transform_changed` calls.
    Changes = 9,
    /// Nodes visited by `TransformSystem::propagate_subtree`.
    PropagateNodes = 10,
    /// Nodes visited by `BvhSystem::queue_transform_subtree`, or BVH targets
    /// (renderables and zones) queued from the transform tree's list.
    BvhNodes = 11,
    /// Light and skinning ancestor-index rebuilds.
    IndexRebuilds = 12,
    /// Batched `transform_changed` calls skipped because a batched ancestor
    /// covers them.
    BatchSkipped = 13,
    /// Light/skinning subtree walks while their index was stale (after the
    /// frame's one rebuild).
    IndexFallbackWalks = 14,
    /// Transform tree rebuilds (docs/task/compact-transform-tree.md).
    TreeRebuilds = 15,
    /// Propagations that walked the world because the transform tree was
    /// stale after its one rebuild this frame.
    TreeFallbacks = 16,
}
pub(crate) fn transform_count(counter: TransformCount, count: usize) {
    add_counter(counter as usize, count as u64);
}
/// Calls, nodes visited and time for one `transform_changed` call site.
#[derive(Default)]
pub(crate) struct SiteSample {
    calls: u64,
    propagate_nodes: u64,
    bvh_nodes: u64,
    /// Nodes this site's calls propagated again after a call on a
    /// descendant had already propagated them earlier in the frame (an
    /// upper bound: walks under nested descendants are counted for each).
    rewalked_nodes: u64,
    ms: f64,
}
/// Start timing one `SystemWorld::transform_changed` call; pass the result to
/// `transform_change_site`. None when profiling is off.
pub(crate) fn transform_change_begin() -> Option<(Instant, u64, u64)> {
    STATE.with_borrow(|s| {
        s.enabled.then(|| {
            (
                Instant::now(),
                s.counters[TransformCount::PropagateNodes as usize],
                s.counters[TransformCount::BvhNodes as usize],
            )
        })
    })
}
/// Charge a `SystemWorld::transform_changed` call on `component` to its call
/// site and to the component's name.
pub(crate) fn transform_change_site(
    site: &'static std::panic::Location<'static>,
    started: Option<(Instant, u64, u64)>,
    world: &crate::engine::ecs::World,
    component: crate::engine::ecs::ComponentId,
) {
    let Some((at, propagate, bvh)) = started else {
        return;
    };
    STATE.with_borrow_mut(|s| {
        let propagate = s.counters[TransformCount::PropagateNodes as usize].saturating_sub(propagate);
        let bvh = s.counters[TransformCount::BvhNodes as usize].saturating_sub(bvh);
        let rewalked = s.walked_below.remove(&component).unwrap_or(0).min(propagate);
        let mut ancestor = world.parent_of(component);
        while let Some(id) = ancestor {
            *s.walked_below.entry(id).or_default() += propagate;
            ancestor = world.parent_of(id);
        }
        let target = s.transform_targets.entry(display_name(world, component)).or_default();
        target.0 += 1;
        target.1 += propagate;
        let sample = s.transform_sites.entry((site.file(), site.line())).or_default();
        sample.calls += 1;
        sample.propagate_nodes += propagate;
        sample.bvh_nodes += bvh;
        sample.rewalked_nodes += rewalked;
        sample.ms += at.elapsed().as_secs_f64() * 1000.;
    });
}
/// Component label, or its type and nearest labelled ancestor.
fn display_name(world: &crate::engine::ecs::World, component: crate::engine::ecs::ComponentId) -> String {
    let label = |id| world.component_label(id).filter(|n| !n.is_empty());
    label(component).map(str::to_string).unwrap_or_else(|| {
        let kind = world.component_name(component).unwrap_or("?");
        let mut ancestor = world.parent_of(component);
        while let Some(id) = ancestor {
            if let Some(owner) = label(id) {
                return format!("{kind} in {owner}");
            }
            ancestor = world.parent_of(id);
        }
        format!("{kind} (unlabelled)")
    })
}
/// Charge `binds` SecondaryMotion chain rebinds to the hook that ran them
/// (`trigger`) and the component it was called for.
pub(crate) fn secondary_motion_rebinds(
    trigger: &'static str,
    world: &crate::engine::ecs::World,
    component: crate::engine::ecs::ComponentId,
    binds: u64,
) {
    if binds == 0 {
        return;
    }
    STATE.with_borrow_mut(|s| {
        if s.enabled {
            *s.spring_rebinds.entry((trigger, display_name(world, component))).or_default() += binds;
        }
    });
}
fn add_counter(index: usize, count: u64) {
    STATE.with_borrow_mut(|s| {
        if s.enabled {
            s.counters[index] += count;
        }
    });
}
pub(crate) struct Scope {
    started: Option<Instant>,
    phase: Phase,
}
impl Drop for Scope {
    fn drop(&mut self) {
        if let Some(started) = self.started {
            let elapsed = started.elapsed().as_secs_f64() * 1000.;
            STATE.with_borrow_mut(|s| s.milliseconds[self.phase as usize] += elapsed);
        }
    }
}
pub(crate) fn host_request(request: &mms::HostRequest) -> Scope {
    let phase = STATE.with_borrow_mut(|s| {
        if !s.enabled {
            return Phase::HostOther;
        }
        match request {
            mms::HostRequest::Query { selector, .. } => {
                s.counters[1] += 1;
                if selector == "#pickup_truck" {
                    s.counters[6] += 1;
                }
                Phase::HostQuery
            }
            mms::HostRequest::ValidateComponents { components } => {
                s.counters[2] += 1;
                s.counters[3] += components.len() as u64;
                Phase::HostValidation
            }
            mms::HostRequest::InvokeComponentMethod { .. }
            | mms::HostRequest::InvokeComponentMethodByName { .. } => {
                s.counters[4] += 1;
                Phase::HostMethod
            }
            _ => {
                s.counters[5] += 1;
                Phase::HostOther
            }
        }
    });
    Scope {
        started: STATE.with_borrow(|s| s.enabled.then(Instant::now)),
        phase,
    }
}

pub(crate) fn register_callback(id: u64, label: impl FnOnce() -> String) {
    STATE.with_borrow_mut(|s| {
        if s.enabled {
            s.callback_labels.insert(id, label());
        }
    });
}
pub(crate) struct CallbackScope {
    id: u64,
    started: Option<Instant>,
}
pub(crate) fn callback_scope(id: u64, args: &[mms::TransportValue]) -> CallbackScope {
    let enabled = STATE.with_borrow_mut(|s| {
        if s.enabled {
            s.callback_samples.entry(id).or_default();
            if matches!(args.first(),Some(mms::TransportValue::String(name)) if name=="VelocityChanged") {s.counters[7]+=1;}
        }
        s.enabled
    });
    CallbackScope {
        id,
        started: enabled.then(Instant::now),
    }
}
impl Drop for CallbackScope {
    fn drop(&mut self) {
        if let Some(started) = self.started {
            let elapsed = started.elapsed().as_secs_f64() * 1000.;
            STATE.with_borrow_mut(|s| {
                let sample = s.callback_samples.get_mut(&self.id).unwrap();
                sample.0 += 1;
                sample.1 += elapsed;
            });
        }
    }
}
