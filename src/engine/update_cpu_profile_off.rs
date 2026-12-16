//! Non-test stand-in for `update_cpu_profile`: the counters engine code
//! calls unconditionally (transform fan-out, world queries) do nothing
//! outside the profiling tests. Other profile hooks are `#[cfg(test)]` at
//! their call sites. The systems' phase marks (Timer) feed the live frame
//! timings: a clock read per mark, summed here and handed over once a tick.
pub(crate) use super::update_phases::{COUNT, Phase};
use std::time::{Duration, Instant};

pub(crate) struct Timer {
    last: Instant,
    sums: [Duration; COUNT],
}

impl Timer {
    pub(crate) fn new() -> Self {
        Self { last: Instant::now(), sums: [Duration::ZERO; COUNT] }
    }
    /// The time since the last mark (or new) goes to `phase`.
    pub(crate) fn mark(&mut self, phase: Phase) {
        let now = Instant::now();
        self.sums[phase as usize] += now.duration_since(self.last);
        self.last = now;
    }
}

impl Drop for Timer {
    fn drop(&mut self) {
        crate::engine::frame_timings::add_phases(&self.sums);
    }
}

/// Mirrors `update_cpu_profile::TransformCount`.
#[derive(Clone, Copy)]
#[allow(dead_code)]
pub(crate) enum TransformCount {
    Changes,
    PropagateNodes,
    BvhNodes,
    IndexRebuilds,
    BatchSkipped,
    IndexFallbackWalks,
    TreeRebuilds,
    TreeFallbacks,
    TreePatches,
}

#[inline(always)]
pub(crate) fn transform_count(_counter: TransformCount, _count: usize) {}

#[inline(always)]
pub(crate) fn world_query_begin() -> Option<()> {
    None
}

#[inline(always)]
pub(crate) fn world_query_site(
    _site: &'static std::panic::Location<'static>,
    _started: Option<()>,
    _selector: &str,
) {
}

#[inline(always)]
pub(crate) fn transform_change_begin() -> Option<()> {
    None
}

#[inline(always)]
pub(crate) fn transform_change_site(
    _site: &'static std::panic::Location<'static>,
    _started: Option<()>,
    _world: &crate::engine::ecs::World,
    _component: crate::engine::ecs::ComponentId,
) {
}

#[inline(always)]
pub(crate) fn secondary_motion_rebinds(
    _trigger: &'static str,
    _world: &crate::engine::ecs::World,
    _component: crate::engine::ecs::ComponentId,
    _binds: u64,
) {
}
