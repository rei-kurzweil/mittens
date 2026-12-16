//! Level of detail: each frame, every LOD (LodComponent without a level)
//! draws the level its distance from the viewer calls for and switches the
//! rest off (World::set_subtree_rendered); nothing is rebuilt. Level 0 is
//! the LOD's children other than its `LOD.level(d)` children; level k is
//! its k-th nearest `LOD.level` child, drawn from that distance on.
//!
//! The graphics settings' LOD distance scale multiplies every boundary
//! (set_distance_scale): above 1 levels switch farther away.
//!
//! A level changes only once the viewer is past its boundary by the LOD's
//! hysteresis, either way, so standing on a boundary doesn't flicker.
//! LODs are evaluated outermost first, and one under a switched-off
//! subtree (an outer LOD's other level, a room that isn't drawn) is
//! skipped: an inner LOD revealed this frame picks its level in the same
//! pass, never showing a stale level for a frame.
use super::TransformSystem;
use crate::engine::ecs::component::LodComponent;
use crate::engine::ecs::{ComponentId, World};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Default)]
pub struct LodSystem {
    /// Each LOD's drawn level.
    shown: HashMap<ComponentId, usize>,
    /// LODs, outermost first.
    order: Vec<ComponentId>,
    /// The world's query revision `order` was built for.
    revision: Option<u64>,
    warned: HashSet<ComponentId>,
    /// Multiplies every boundary; None is 1.
    distance_scale: Option<f32>,
}

/// An LOD's levels: its body (level 0) and its `LOD.level` children,
/// nearest first, with their distances.
pub(super) struct Levels {
    pub body: Vec<ComponentId>,
    pub levels: Vec<(ComponentId, f32)>,
}

pub(super) fn levels_of(world: &World, lod: ComponentId) -> Levels {
    let mut body = Vec::new();
    let mut levels = Vec::new();
    for &child in world.children_of(lod) {
        match world
            .get_component_by_id_as::<LodComponent>(child)
            .and_then(|c| c.level)
        {
            Some(distance) => levels.push((child, distance)),
            None => body.push(child),
        }
    }
    levels.sort_by(|a, b| a.1.total_cmp(&b.1));
    Levels { body, levels }
}

fn is_lod(world: &World, id: ComponentId) -> bool {
    world
        .get_component_by_id_as::<LodComponent>(id)
        .is_some_and(|c| c.level.is_none())
}

/// The level drawn at `distance`: with `current` known, a boundary must be
/// passed by its margin to leave the current level.
pub(crate) fn pick_level(
    lod: &LodComponent,
    distances: &[f32],
    distance: f32,
    current: Option<usize>,
) -> usize {
    distances
        .iter()
        .enumerate()
        .filter(|&(index, &boundary)| {
            let level = index + 1;
            let edge = match current {
                Some(current) if current < level => boundary + lod.margin(boundary),
                Some(_) => boundary - lod.margin(boundary),
                None => boundary,
            };
            distance >= edge
        })
        .count()
}

impl LodSystem {
    /// Every boundary times `scale` (the graphics settings' LOD distance
    /// scale). Applies from the next tick.
    pub fn set_distance_scale(&mut self, scale: f32) {
        self.distance_scale = (scale.is_finite() && scale > 0.0 && scale != 1.0).then_some(scale);
    }

    /// `viewer`: the viewer's world position (the XR or window camera), or
    /// None, which leaves every LOD at its current level (new ones at 0).
    pub fn tick(&mut self, world: &mut World, viewer: Option<[f32; 3]>) {
        if self.revision != Some(world.query_revision()) {
            self.rebuild(world);
        }
        let Some(viewer) = viewer else {
            return;
        };
        for index in 0..self.order.len() {
            let lod = self.order[index];
            if world.render_hidden_under(lod) {
                continue;
            }
            let Some(config) = world.get_component_by_id_as::<LodComponent>(lod).copied() else {
                continue;
            };
            let Some(position) = TransformSystem::world_position(world, lod) else {
                continue;
            };
            let distance = (0..3)
                .map(|i| (position[i] - viewer[i]).powi(2))
                .sum::<f32>()
                .sqrt();
            // Measured against boundaries scaled up: the same as the
            // distance scaled down.
            let distance = (distance - config.radius).max(0.0) / self.distance_scale.unwrap_or(1.0);
            let levels = levels_of(world, lod);
            let distances: Vec<f32> = levels.levels.iter().map(|level| level.1).collect();
            let current = self.shown.get(&lod).copied();
            let level = pick_level(&config, &distances, distance, current);
            if Some(level) != current {
                show(world, &levels, level);
                self.shown.insert(lod, level);
            }
        }
    }

    /// After the world's topology changed: the LODs again, outermost
    /// first; each one's current level applied again (a child added under
    /// a level that isn't drawn starts hidden); new ones at level 0.
    fn rebuild(&mut self, world: &mut World) {
        let mut lods: Vec<(usize, ComponentId)> = world
            .lod_ids()
            .filter(|&id| is_lod(world, id))
            .map(|id| {
                let mut depth = 0;
                let mut node = world.parent_of(id);
                while let Some(current) = node {
                    if is_lod(world, current) {
                        depth += 1;
                    }
                    node = world.parent_of(current);
                }
                (depth, id)
            })
            .collect();
        lods.sort_by_key(|entry| entry.0);
        self.order = lods.into_iter().map(|entry| entry.1).collect();
        let present: HashSet<_> = self.order.iter().copied().collect();
        self.shown.retain(|id, _| present.contains(id));
        self.warned.retain(|id| present.contains(id));
        for index in 0..self.order.len() {
            let lod = self.order[index];
            let levels = levels_of(world, lod);
            let level = *self.shown.entry(lod).or_insert(0);
            show(world, &levels, level.min(levels.levels.len()));
            self.warn_unreachable(world, lod, &levels);
        }
        self.revision = Some(world.query_revision());
    }

    /// An LOD in another's full detail can't show a level farther out than
    /// where the outer one stops drawing that detail: say so once.
    fn warn_unreachable(&mut self, world: &World, lod: ComponentId, levels: &Levels) {
        if self.warned.contains(&lod) {
            return;
        }
        let mut child = lod;
        let mut node = world.parent_of(lod);
        while let Some(current) = node {
            if is_lod(world, current) {
                let in_body = world
                    .get_component_by_id_as::<LodComponent>(child)
                    .is_none_or(|c| c.level.is_none());
                let outer = levels_of(world, current);
                if in_body {
                    if let (Some(&(_, limit)), Some(&(_, farthest))) =
                        (outer.levels.first(), levels.levels.last())
                    {
                        if farthest > limit {
                            eprintln!(
                                "[LOD] {lod:?}: a level from {farthest} m never shows, its outer LOD stops drawing it from {limit} m"
                            );
                            self.warned.insert(lod);
                        }
                    }
                }
                return;
            }
            child = current;
            node = world.parent_of(current);
        }
    }
}

fn show(world: &mut World, levels: &Levels, level: usize) {
    for &child in &levels.body {
        world.set_subtree_rendered(child, level == 0);
    }
    for (index, &(child, _)) in levels.levels.iter().enumerate() {
        world.set_subtree_rendered(child, level == index + 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::ecs::{CommandQueue, RxWorld};
    use crate::scripting::runner::RuntimeSpecSession;

    fn named(world: &World, label: &str) -> ComponentId {
        world
            .all_components()
            .find(|&id| world.component_label(id) == Some(label))
            .unwrap()
    }

    #[test]
    fn outer_levels_hide_inner_lods_which_pick_their_level_when_revealed() {
        let source = r#"
            T {
                LOD.hysteresis(1.0) {
                    T {
                        name = "full"
                        LOD.hysteresis(1.0) {
                            T { name = "inner_full" }
                            LOD.level(20.0) { T { name = "inner_far" } }
                        }
                    }
                    LOD.level(40.0) { T { name = "far" } }
                    LOD.level(150.0) {}
                }
            }
        "#;
        let mut world = World::default();
        let mut rx = RxWorld::default();
        let mut queue = CommandQueue::new();
        RuntimeSpecSession::start_at_path(source, "examples/lod-test.mms", &mut world, &mut rx, None, &mut queue)
            .unwrap();
        let [full, far, inner_full, inner_far] =
            ["full", "far", "inner_full", "inner_far"].map(|label| named(&world, label));
        let hidden = |world: &World, id| world.render_hidden_under(id);
        let mut lods = LodSystem::default();

        // No viewer yet: every LOD at its full detail.
        lods.tick(&mut world, None);
        assert!(!hidden(&world, full) && hidden(&world, far));
        assert!(!hidden(&world, inner_full) && hidden(&world, inner_far));

        // Far off: the outer LOD's simpler level, the inner one hidden with
        // the full detail.
        lods.tick(&mut world, Some([0.0, 0.0, 60.0]));
        assert!(hidden(&world, full) && !hidden(&world, far));
        assert!(hidden(&world, inner_full) && hidden(&world, inner_far));

        // Coming in to 30 m: the full detail again, and in the same tick the
        // inner LOD at its own far level (never its full one first).
        lods.tick(&mut world, Some([0.0, 0.0, 30.0]));
        assert!(!hidden(&world, full) && hidden(&world, far));
        assert!(hidden(&world, inner_full) && !hidden(&world, inner_far));

        // Close: everything at full detail. Past the last level: nothing.
        lods.tick(&mut world, Some([0.0, 0.0, 5.0]));
        assert!(!hidden(&world, inner_full) && hidden(&world, inner_far));
        lods.tick(&mut world, Some([0.0, 0.0, 200.0]));
        assert!(hidden(&world, full) && hidden(&world, far));
    }

    #[test]
    fn the_distance_scale_moves_every_boundary() {
        let source = r#"
            T {
                LOD.hysteresis(0.0) {
                    T { name = "near" }
                    LOD.level(40.0) { T { name = "far" } }
                }
            }
        "#;
        let mut world = World::default();
        let mut rx = RxWorld::default();
        let mut queue = CommandQueue::new();
        RuntimeSpecSession::start_at_path(source, "examples/lod-scale-test.mms", &mut world, &mut rx, None, &mut queue)
            .unwrap();
        let far = named(&world, "far");
        let mut lods = LodSystem::default();
        lods.tick(&mut world, Some([0.0, 0.0, 60.0]));
        assert!(!world.render_hidden_under(far));
        // Doubled: full detail out to 80 m.
        lods.set_distance_scale(2.0);
        lods.tick(&mut world, Some([0.0, 0.0, 60.0]));
        assert!(world.render_hidden_under(far));
        lods.tick(&mut world, Some([0.0, 0.0, 85.0]));
        assert!(!world.render_hidden_under(far));
        // Halved: the far level from 20 m.
        lods.set_distance_scale(0.5);
        lods.tick(&mut world, Some([0.0, 0.0, 25.0]));
        assert!(!world.render_hidden_under(far));
    }

    #[test]
    fn levels_change_past_their_boundaries_by_the_margin() {
        let lod = LodComponent { hysteresis: Some(2.0), ..LodComponent::new() };
        let distances = [40.0, 150.0];
        assert_eq!(pick_level(&lod, &distances, 10.0, None), 0);
        assert_eq!(pick_level(&lod, &distances, 41.0, None), 1);
        assert_eq!(pick_level(&lod, &distances, 200.0, None), 2);
        // Near level 0's boundary: it stays until 42 m out...
        assert_eq!(pick_level(&lod, &distances, 41.0, Some(0)), 0);
        assert_eq!(pick_level(&lod, &distances, 42.5, Some(0)), 1);
        // ...and level 1 until 38 m in.
        assert_eq!(pick_level(&lod, &distances, 39.0, Some(1)), 1);
        assert_eq!(pick_level(&lod, &distances, 37.5, Some(1)), 0);
        // Without a hysteresis: 5% of the boundary.
        let default = LodComponent::new();
        assert_eq!(pick_level(&default, &distances, 151.0, Some(1)), 1);
        assert_eq!(pick_level(&default, &distances, 158.0, Some(1)), 2);
    }
}
