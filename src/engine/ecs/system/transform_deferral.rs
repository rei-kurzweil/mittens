//! Matrices-only transform changes during the physics substeps.
//!
//! A frame runs several fixed physics steps, and each step moves bodies
//! whose whole subtrees used to be propagated in full: world matrices, plus
//! renderable models, cameras, lights, skinning and BVH refits. Only the
//! matrices are read before the frame's last step (contacts, sweeps, carry
//! decks); everything else was overwritten by the next step.
//!
//! Inside `defer_visuals` a transform change updates world matrices only and
//! records the changed component. `finish` hands the recorded components
//! back, so the caller runs one full change for each after the steps.
//! The avatar IK phase uses the same: its solvers write bones one after
//! another and read only world matrices, so each write would otherwise
//! re-propagate the visuals of everything under it (fingers, held guns).
//!
//! The physics steps can also hold back whole parts of a moved body: what's
//! under a `CollisionContext.step_barrier` keeps its world matrices from
//! before the steps (`hold_barriers`), and `finish`'s full change brings them
//! up to date. Contacts there use the context's own coordinates. A write to a
//! held part during a step starts at the part's top transform under the
//! barrier, whose parent is current (`held_top`).
//! The update runs on one thread, so the state is thread-local.
use crate::engine::ecs::component::{CollisionContextComponent, TransformComponent};
use crate::engine::ecs::{ComponentId, World};
use std::cell::{Cell, RefCell};

thread_local! {
    static ACTIVE: Cell<bool> = const { Cell::new(false) };
    static HOLDING: Cell<bool> = const { Cell::new(false) };
    static SETTLING: Cell<bool> = const { Cell::new(false) };
    static CHANGED: RefCell<Vec<ComponentId>> = const { RefCell::new(Vec::new()) };
}

/// Whether transform changes are matrices-only right now.
pub(crate) fn matrices_only() -> bool {
    ACTIVE.with(Cell::get)
}

/// Start deferring the visual side of transform changes.
pub(crate) fn defer_visuals() {
    ACTIVE.with(|active| active.set(true));
}

/// Until `finish`, leave what's under step barriers alone when the body above
/// moves. Call after `defer_visuals`.
pub(crate) fn hold_barriers(hold: bool) {
    HOLDING.with(|holding| holding.set(hold));
}

/// Whether what's under step barriers is being held back right now.
pub(crate) fn holding() -> bool {
    HOLDING.with(Cell::get)
}

/// Whether the full change after held steps is running (`finish` to
/// `settled`): held parts get the matrices they missed. None moved in its
/// context, so the contact index isn't told (`World::ridden_transform_mut`).
pub(crate) fn settling() -> bool {
    SETTLING.with(Cell::get)
}

/// The full change after `finish` is done.
pub(crate) fn settled() {
    SETTLING.with(|settling| settling.set(false));
}

/// Step barriers work unless `MITTENS_STEP_BARRIER=0`, for comparison.
pub(crate) fn barriers_enabled() -> bool {
    #[cfg(test)]
    if BARRIERS_OFF.with(Cell::get) {
        return false;
    }
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| !std::env::var("MITTENS_STEP_BARRIER").is_ok_and(|v| v == "0"))
}

#[cfg(test)]
thread_local! {
    /// Tests compare a ride with and without barriers.
    pub(crate) static BARRIERS_OFF: Cell<bool> = const { Cell::new(false) };
}

/// Whether `node` is a context whose contents the steps hold back.
pub(crate) fn is_barrier(world: &World, node: ComponentId) -> bool {
    world
        .get_component_by_id_as::<CollisionContextComponent>(node)
        .is_some_and(|context| context.enabled && context.step_barrier)
}

/// Where a write to `component` must propagate from: itself, or while
/// barriers hold, the topmost transform between it and the outermost barrier
/// above it, since those in between may be stale.
pub(crate) fn held_top(world: &World, component: ComponentId) -> ComponentId {
    if !holding() {
        return component;
    }
    let mut top = component;
    let mut held = component;
    let mut cursor = Some(component);
    while let Some(node) = cursor {
        if is_barrier(world, node) {
            held = top;
        } else if world.get_component_by_id_as::<TransformComponent>(node).is_some() {
            top = node;
        }
        cursor = world.parent_of(node);
    }
    held
}

/// Note a component whose change was matrices-only.
pub(crate) fn record(component: ComponentId) {
    CHANGED.with_borrow_mut(|changed| changed.push(component));
}

/// `finish`, and how many changes were recorded before repeats were
/// dropped (a component written several times counts each time).
pub(crate) fn finish_counted() -> (Vec<ComponentId>, usize) {
    let recorded = CHANGED.with_borrow(Vec::len);
    (finish(), recorded)
}

/// Whether the avatar IK phase defers its visual side. Off by default
/// while it's measured (examples/profile-npc-skinning.rs);
/// `MITTENS_DEFER_IK_VISUALS=1` turns it on.
pub(crate) fn ik_deferral_enabled() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var("MITTENS_DEFER_IK_VISUALS").is_ok_and(|v| v == "1"))
}

/// Stop deferring; the components changed meanwhile, in order, each once.
/// Call `settled` after changing them in full if barriers held.
pub(crate) fn finish() -> Vec<ComponentId> {
    ACTIVE.with(|active| active.set(false));
    SETTLING.with(|settling| settling.set(holding()));
    hold_barriers(false);
    let mut changed = CHANGED.with_borrow_mut(std::mem::take);
    let mut seen = std::collections::HashSet::with_capacity(changed.len());
    changed.retain(|&id| seen.insert(id));
    changed
}
