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
//! The update runs on one thread, so the state is thread-local.
use crate::engine::ecs::ComponentId;
use std::cell::{Cell, RefCell};

thread_local! {
    static ACTIVE: Cell<bool> = const { Cell::new(false) };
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

/// Note a component whose change was matrices-only.
pub(crate) fn record(component: ComponentId) {
    CHANGED.with_borrow_mut(|changed| changed.push(component));
}

/// Stop deferring; the components changed meanwhile, in order, each once.
pub(crate) fn finish() -> Vec<ComponentId> {
    ACTIVE.with(|active| active.set(false));
    let mut changed = CHANGED.with_borrow_mut(std::mem::take);
    let mut seen = std::collections::HashSet::with_capacity(changed.len());
    changed.retain(|&id| seen.insert(id));
    changed
}
