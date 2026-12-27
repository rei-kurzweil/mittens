//! Which writes concern combined meshes (`CombineMeshSystem`), noted as they
//! happen so nothing has to look for them each frame.
//!
//! The system watches the components its batches were baked from and the
//! transforms they are placed by. Every mutable access to a transform tells
//! this one: `edit` for an ordinary one, which may change the part's own
//! place, and `carried` where propagation only refreshes a world matrix (a
//! train moving all its panels), which can't.
use std::collections::{HashMap, HashSet};

use crate::engine::ecs::ComponentId;

#[derive(Debug, Default)]
struct Watched {
    /// A mesh or transform baked into a batch.
    part: bool,
    /// The transform a batch is placed by.
    frame: bool,
}

#[derive(Debug, Default)]
pub(crate) struct BatchWatch {
    watched: HashMap<ComponentId, Watched>,
    changes: BatchChanges,
}

/// What was noted since the last take, each component once.
#[derive(Debug, Default)]
pub(crate) struct BatchChanges {
    /// Parts written to.
    pub edited: HashSet<ComponentId>,
    /// Frames whose world matrix may have changed.
    pub moved: HashSet<ComponentId>,
    /// Written inputs that hang on a part or a batch (UVs, mesh keys, cut
    /// markers, occlusion settings, the batch component), watched or not.
    pub inputs: HashSet<ComponentId>,
}

impl BatchWatch {
    pub(crate) fn edit(&mut self, id: ComponentId) {
        if let Some(watched) = self.watched.get(&id) {
            if watched.part {
                self.changes.edited.insert(id);
            }
            if watched.frame {
                self.changes.moved.insert(id);
            }
        }
    }

    pub(crate) fn carried(&mut self, id: ComponentId) {
        if self.watched.get(&id).is_some_and(|watched| watched.frame) {
            self.changes.moved.insert(id);
        }
    }

    pub(crate) fn input(&mut self, id: ComponentId) {
        self.changes.inputs.insert(id);
    }

    pub(crate) fn watch_part(&mut self, id: ComponentId, on: bool) {
        self.set(id, |watched| watched.part = on);
    }

    pub(crate) fn watch_frame(&mut self, id: ComponentId, on: bool) {
        self.set(id, |watched| watched.frame = on);
    }

    fn set(&mut self, id: ComponentId, change: impl FnOnce(&mut Watched)) {
        let watched = self.watched.entry(id).or_default();
        change(watched);
        if !watched.part && !watched.frame {
            self.watched.remove(&id);
        }
    }

    pub(crate) fn take(&mut self) -> BatchChanges {
        std::mem::take(&mut self.changes)
    }
}
