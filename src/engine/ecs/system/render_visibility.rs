//! The components whose drawing is switched off: everything at or below a
//! hidden root (`World::set_subtree_rendered`, unloaded rooms).
//!
//! In a scene streamed by rooms that's most of the world, so the set follows
//! the world's topology log and the change in hidden roots, one patch per
//! changed node, and is rebuilt only at first or when the log moved past it.
//! Rebuilding it on every add or remove walked every unloaded room each time.

use std::collections::HashSet;

use crate::engine::ecs::{ComponentId, World};

/// Changes patched one at a time up to this many; more rebuild instead.
const PATCH_LIMIT: usize = 4096;

/// What the hidden set was last synced to.
#[derive(Debug, Clone, Default)]
pub(crate) struct HiddenSync {
    /// Position in the world's topology log; `None` until built.
    cursor: Option<u64>,
    revision: u64,
    roots: HashSet<ComponentId>,
}

impl HiddenSync {
    /// Bring `hidden` up to date with `world`; true if it changed.
    pub(crate) fn update(&mut self, world: &World, hidden: &mut HashSet<ComponentId>) -> bool {
        let cursor = world.topology_cursor();
        let revision = world.render_hidden_revision();
        let same_roots = self.revision == revision;
        if self.cursor == Some(cursor) && same_roots {
            return false;
        }
        let changes = self
            .cursor
            .and_then(|cursor| world.topology_changes_since(cursor))
            .filter(|changes| changes.len() <= PATCH_LIMIT);
        let changed = if let Some(changes) = changes {
            let mut touched = changes.to_vec();
            if !same_roots {
                let roots: HashSet<_> = world.render_hidden_roots().collect();
                touched.extend(self.roots.symmetric_difference(&roots).copied());
                self.roots = roots;
            }
            touched.sort_unstable();
            touched.dedup();
            let mut changed = false;
            for id in touched {
                changed |= patch(world, hidden, id);
            }
            changed
        } else {
            self.roots = world.render_hidden_roots().collect();
            let rebuilt = hidden_below(world, self.roots.iter().copied());
            let changed = rebuilt != *hidden;
            *hidden = rebuilt;
            changed
        };
        self.cursor = Some(cursor);
        self.revision = revision;
        changed
    }
}

/// Everything at or below `roots`.
fn hidden_below(world: &World, roots: impl Iterator<Item = ComponentId>) -> HashSet<ComponentId> {
    let mut hidden = HashSet::new();
    let mut stack: Vec<_> = roots.collect();
    while let Some(id) = stack.pop() {
        if hidden.insert(id) {
            stack.extend(world.children_of(id).iter().copied());
        }
    }
    hidden
}

/// Whether `id` or anything above it (through every parent of a shared
/// declaration) is a hidden root.
fn hidden_now(world: &World, id: ComponentId) -> bool {
    let mut stack = vec![id];
    while let Some(id) = stack.pop() {
        if world.is_render_hidden_root(id) {
            return true;
        }
        stack.extend(world.parents_of(id));
    }
    false
}

/// Correct `hidden` at a changed node, and below it if it switched. Nodes
/// below that changed too have patches of their own.
fn patch(world: &World, hidden: &mut HashSet<ComponentId>, id: ComponentId) -> bool {
    if world.get_component_record(id).is_none() {
        return hidden.remove(&id);
    }
    let now = hidden_now(world, id);
    if now == hidden.contains(&id) {
        return false;
    }
    let mut stack = vec![id];
    if now {
        while let Some(node) = stack.pop() {
            if hidden.insert(node) {
                stack.extend(world.children_of(node).iter().copied());
            }
        }
        return true;
    }
    hidden.remove(&id);
    while let Some(node) = stack.pop() {
        for &child in world.children_of(node) {
            if !hidden.contains(&child) {
                continue;
            }
            // `node` is drawn, so an only child of it is hidden just by
            // being a root itself; a shared one may hang elsewhere too.
            let still = world.is_render_hidden_root(child)
                || (world.parent_of(child) != Some(node) && hidden_now(world, child));
            if !still {
                hidden.remove(&child);
                stack.push(child);
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::ecs::component::TransformComponent;

    fn node(world: &mut World, parent: Option<ComponentId>) -> ComponentId {
        let id = world.add_component(TransformComponent::new());
        if let Some(parent) = parent {
            world.add_child(parent, id).unwrap();
        }
        id
    }

    fn check(sync: &mut HiddenSync, world: &World, hidden: &mut HashSet<ComponentId>) -> bool {
        let changed = sync.update(world, hidden);
        assert_eq!(*hidden, hidden_below(world, world.render_hidden_roots()));
        changed
    }

    #[test]
    fn patches_match_a_rebuild_through_adds_moves_switches_and_removals() {
        let mut world = World::default();
        let mut sync = HiddenSync::default();
        let mut hidden = HashSet::new();
        let near = node(&mut world, None);
        let far = node(&mut world, None);
        let shelf = node(&mut world, Some(far));
        let item = node(&mut world, Some(shelf));
        world.set_subtree_rendered(far, false);
        assert!(check(&mut sync, &world, &mut hidden));
        assert_eq!(hidden.len(), 3);
        assert!(!check(&mut sync, &world, &mut hidden));

        // Something added where it's drawn changes nothing.
        let shot = node(&mut world, Some(near));
        assert!(!check(&mut sync, &world, &mut hidden));

        // A subtree built apart, then attached under a hidden one.
        let crate_ = node(&mut world, None);
        let lid = node(&mut world, Some(crate_));
        world.add_child(shelf, crate_).unwrap();
        assert!(check(&mut sync, &world, &mut hidden));
        assert!(hidden.contains(&lid));

        // A switch inside a hidden subtree shows only once that's drawn.
        world.set_subtree_rendered(item, false);
        assert!(!check(&mut sync, &world, &mut hidden));
        world.set_subtree_rendered(far, true);
        assert!(check(&mut sync, &world, &mut hidden));
        assert_eq!(hidden, HashSet::from([item]));

        // Moved out from under a hidden root, and removed.
        world.set_subtree_rendered(far, false);
        check(&mut sync, &world, &mut hidden);
        world.detach_all_parents(crate_);
        world.add_child(near, crate_).unwrap();
        assert!(check(&mut sync, &world, &mut hidden));
        assert!(!hidden.contains(&lid));
        world.remove_component_subtree(shelf).unwrap();
        world.remove_component_subtree(shot).unwrap();
        assert!(check(&mut sync, &world, &mut hidden));
        assert_eq!(hidden, HashSet::from([far]));
    }
}
