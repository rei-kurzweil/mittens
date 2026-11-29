//! Reverse index from a node to the tracked keys at or below it.
//!
//! A transform change at `root` affects the tracked components in `root`'s
//! subtree. Instead of walking that subtree on every change, consumers keep
//! this index (node → keys whose nodes are its descendants) and do one
//! lookup per change. It is rebuilt when `World::query_revision` changes,
//! which covers every add, remove, attach, detach and reparent; typed
//! component writes such as transform updates do not change it.
//! See docs/bugs/transform-change-fan-out.md.

use std::collections::HashMap;

use crate::engine::ecs::{ComponentId, World};

#[derive(Debug)]
pub(crate) struct AncestorIndex<K> {
    built_at: Option<u64>,
    below: HashMap<ComponentId, Vec<K>>,
}

impl<K> Default for AncestorIndex<K> {
    fn default() -> Self {
        Self {
            built_at: None,
            below: HashMap::new(),
        }
    }
}

impl<K: Copy + PartialEq> AncestorIndex<K> {
    /// Force a rebuild on next use, e.g. when the tracked set changes.
    pub(crate) fn invalidate(&mut self) {
        self.built_at = None;
    }

    pub(crate) fn is_current(&self, world: &World) -> bool {
        self.built_at == Some(world.query_revision())
    }

    /// Rebuild from `targets`, one entry per key with every node that key
    /// lives at. Each node's ancestors (all parents, so shared attachments
    /// count) map to the key; with `include_self` the node itself does too.
    pub(crate) fn rebuild(
        &mut self,
        world: &World,
        targets: impl IntoIterator<Item = (K, Vec<ComponentId>)>,
        include_self: bool,
    ) {
        self.below.clear();
        let mut stack = Vec::new();
        for (key, nodes) in targets {
            for node in nodes {
                if include_self && !self.mark(node, key) {
                    continue;
                }
                stack.extend(world.parents_of(node));
                while let Some(ancestor) = stack.pop() {
                    // A node already marked for this key had its ancestors
                    // climbed then; keys are processed one at a time.
                    if self.mark(ancestor, key) {
                        stack.extend(world.parents_of(ancestor));
                    }
                }
            }
        }
        self.built_at = Some(world.query_revision());
        crate::engine::update_cpu_profile::transform_count(
            crate::engine::update_cpu_profile::TransformCount::IndexRebuilds,
            1,
        );
    }

    fn mark(&mut self, node: ComponentId, key: K) -> bool {
        let keys = self.below.entry(node).or_default();
        if keys.last() == Some(&key) {
            return false;
        }
        keys.push(key);
        true
    }

    /// Keys whose nodes are in `node`'s subtree (including `node` itself
    /// only if the index was built with `include_self`).
    pub(crate) fn keys_below(&self, node: ComponentId) -> &[K] {
        self.below.get(&node).map_or(&[], Vec::as_slice)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::ecs::component::TransformComponent;

    #[test]
    fn maps_ancestors_to_keys_and_rebuilds_after_reparent() {
        let mut world = World::default();
        let [root, arm, hand, other] =
            [(); 4].map(|_| world.add_component(TransformComponent::new()));
        world.add_child(root, arm).unwrap();
        world.add_child(arm, hand).unwrap();

        let mut index = AncestorIndex::default();
        index.rebuild(&world, [(7u32, vec![hand])], false);
        assert_eq!(index.keys_below(root), &[7]);
        assert_eq!(index.keys_below(arm), &[7]);
        assert!(index.keys_below(hand).is_empty());
        assert!(index.keys_below(other).is_empty());

        index.rebuild(&world, [(7u32, vec![hand, arm])], true);
        assert_eq!(index.keys_below(hand), &[7]);
        assert_eq!(index.keys_below(root), &[7]);

        assert!(index.is_current(&world));
        world.set_parent(hand, Some(other)).unwrap();
        assert!(!index.is_current(&world));
        index.rebuild(&world, [(7u32, vec![hand])], false);
        assert_eq!(index.keys_below(other), &[7]);
        assert!(index.keys_below(arm).is_empty());
    }
}
