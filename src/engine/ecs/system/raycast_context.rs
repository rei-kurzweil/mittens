//! Raycast contexts: a vehicle's ray targets kept in its frame's coordinates,
//! out of the world index (see `RaycastContextComponent` and
//! docs/task/raycast-contexts.md). Each context is a small local tree built
//! once; moving its frame changes none of its bounds, so a moving vehicle
//! refits nothing. A ray searches a context only when it starts inside the
//! context's reach zone. Only the candidate search is local: candidates come
//! back with the ray's world parameter, and the narrow phase runs on them as
//! on world candidates (each target's own world matrix).
use super::{RenderableAabb, TargetKind, ray_aabb};
use crate::engine::ecs::component::{
    QueryRootMode, RaycastContextComponent, ZoneComponent, resolve_component_ref,
};
use crate::engine::ecs::system::pointer_system::nearest_ancestor_transform;
use crate::engine::ecs::system::{TransformSystem, ZoneRelation, classify_zone_point};
use crate::engine::ecs::{ComponentId, World};
use crate::utils::math::{mat4_inverse, mat4_mul_vec4};
use bvh::bvh::BVH;
use bvh::ray::Ray;
use bvh::{Point3, Vector3};
use std::collections::{HashMap, HashSet};

/// One context's targets, bounded in its frame's coordinates.
#[derive(Debug)]
struct ContextTargets {
    frame: ComponentId,
    shapes: Vec<RenderableAabb>,
    index: HashMap<ComponentId, usize>,
    bvh: Option<BVH>,
    /// Shapes added or removed: rebuild at the end of the flush.
    dirty: bool,
    /// Shapes whose local bounds changed (a door sliding in its car).
    changed: HashSet<usize>,
}

#[derive(Debug, Default)]
pub(super) struct RaycastContexts {
    sets: HashMap<ComponentId, ContextTargets>,
    by_target: HashMap<ComponentId, ComponentId>,
}

/// The enabled RaycastContext a target lives in (its nearest ancestor that
/// is one), and that context's frame (the nearest transform above it).
fn home_context(world: &World, target: ComponentId) -> Option<(ComponentId, ComponentId)> {
    let mut current = world.parent_of(target);
    while let Some(id) = current {
        if world
            .get_component_by_id_as::<RaycastContextComponent>(id)
            .is_some_and(|context| context.enabled)
        {
            return Some((id, nearest_ancestor_transform(world, id)?));
        }
        current = world.parent_of(id);
    }
    None
}

fn is_at_or_below(world: &World, node: ComponentId, ancestor: ComponentId) -> bool {
    let mut current = Some(node);
    while let Some(id) = current {
        if id == ancestor {
            return true;
        }
        current = world.parent_of(id);
    }
    false
}

impl RaycastContexts {
    pub(super) fn is_empty(&self) -> bool {
        self.sets.is_empty()
    }

    pub(super) fn len(&self) -> usize {
        self.by_target.len()
    }

    pub(super) fn contains(&self, target: ComponentId) -> bool {
        self.by_target.contains_key(&target)
    }

    /// Put a newly registered target in its context, if it has one: true
    /// when it went there (and not in the world index). Zones framed by a
    /// `frame_source` stay in the world, which refits them every flush.
    pub(super) fn add(&mut self, world: &World, target: ComponentId, kind: TargetKind) -> bool {
        if world
            .get_component_by_id_as::<ZoneComponent>(target)
            .is_some_and(|zone| zone.frame_source.is_some())
        {
            return false;
        }
        let Some((context, frame)) = home_context(world, target) else {
            return false;
        };
        let to_frame = TransformSystem::world_model(world, frame).and_then(mat4_inverse);
        let aabb = to_frame
            .and_then(|to_frame| super::BvhSystem::compute_aabb_in(world, target, Some(to_frame)))
            .unwrap_or_else(super::BvhSystem::placeholder_aabb);
        let set = self.sets.entry(context).or_insert_with(|| ContextTargets {
            frame,
            shapes: Vec::new(),
            index: HashMap::new(),
            bvh: None,
            dirty: true,
            changed: HashSet::new(),
        });
        let mut shape = RenderableAabb::new(target, [0.0; 3], [0.0; 3]);
        shape.aabb = aabb;
        shape.kind = kind;
        set.index.insert(target, set.shapes.len());
        set.shapes.push(shape);
        set.dirty = true;
        self.by_target.insert(target, context);
        true
    }

    /// Drop a target from its context: true when it was in one.
    pub(super) fn remove(&mut self, target: ComponentId) -> bool {
        let Some(context) = self.by_target.remove(&target) else {
            return false;
        };
        if let Some(set) = self.sets.get_mut(&context)
            && let Some(index) = set.index.remove(&target)
        {
            set.shapes.swap_remove(index);
            if let Some(swapped) = set.shapes.get(index) {
                set.index.insert(swapped.component, index);
            }
            set.dirty = true;
            set.changed.clear();
            if set.shapes.is_empty() {
                self.sets.remove(&context);
            }
        }
        true
    }

    /// Recompute a target's bounds in its context's frame, after something
    /// between the frame and the target moved.
    pub(super) fn refit(&mut self, world: &World, target: ComponentId) {
        if world
            .get_component_by_id_as::<crate::engine::ecs::component::RenderableComponent>(target)
            .is_none()
            && world.get_component_by_id_as::<ZoneComponent>(target).is_none()
        {
            self.remove(target);
            return;
        }
        let Some(&context) = self.by_target.get(&target) else {
            return;
        };
        let Some(set) = self.sets.get_mut(&context) else {
            return;
        };
        let Some(&index) = set.index.get(&target) else {
            return;
        };
        let to_frame = TransformSystem::world_model(world, set.frame).and_then(mat4_inverse);
        let aabb = to_frame
            .and_then(|to_frame| super::BvhSystem::compute_aabb_in(world, target, Some(to_frame)))
            .unwrap_or_else(super::BvhSystem::placeholder_aabb);
        set.shapes[index].aabb = aabb;
        if !set.dirty {
            set.changed.insert(index);
        }
    }

    /// Build or refit each context's tree after a flush's changes. A
    /// rebuilt context takes all its bounds afresh, from the world matrices
    /// as they stand at the end of the flush (a vehicle still being placed
    /// when its parts registered).
    pub(super) fn finish_flush(&mut self, world: &World) {
        for set in self.sets.values_mut() {
            if set.dirty {
                if let Some(to_frame) =
                    TransformSystem::world_model(world, set.frame).and_then(mat4_inverse)
                {
                    for shape in &mut set.shapes {
                        if let Some(aabb) =
                            super::BvhSystem::compute_aabb_in(world, shape.component, Some(to_frame))
                        {
                            shape.aabb = aabb;
                        }
                    }
                }
                set.bvh = (!set.shapes.is_empty()).then(|| BVH::build(&mut set.shapes));
                set.dirty = false;
                set.changed.clear();
            } else if !set.changed.is_empty() {
                if let Some(bvh) = set.bvh.as_mut() {
                    super::BvhSystem::refit_changed_shapes(bvh, &set.shapes, &set.changed);
                }
                set.changed.clear();
            }
        }
    }

    /// The targets a move of `moved` doesn't change: those in contexts whose
    /// frame is `moved` or below it keep their local bounds. Returns true if
    /// `target` is one of them. `riding` caches, per move, the contexts
    /// found to ride it (computed on the first context target seen).
    pub(super) fn rides(
        &self,
        world: &World,
        moved: ComponentId,
        target: ComponentId,
        riding: &mut Option<HashSet<ComponentId>>,
    ) -> bool {
        let Some(context) = self.by_target.get(&target) else {
            return false;
        };
        let riding = riding.get_or_insert_with(|| {
            self.sets
                .iter()
                .filter(|(_, set)| is_at_or_below(world, set.frame, moved))
                .map(|(&context, _)| context)
                .collect()
        });
        riding.contains(context)
    }

    /// Candidates from every context whose reach zone holds the ray's origin,
    /// as (target, world ray parameter, kind), appended to `out`.
    pub(super) fn candidates(
        &self,
        world: &World,
        origin: [f32; 3],
        dir: [f32; 3],
        max_distance: f32,
        out: &mut Vec<(ComponentId, f32, TargetKind)>,
    ) {
        for (&context, set) in &self.sets {
            let Some(component) = world
                .get_component_by_id_as::<RaycastContextComponent>(context)
                .filter(|component| component.enabled)
            else {
                continue;
            };
            if let Some(source) = &component.reach_zone {
                let inside = resolve_component_ref(
                    world,
                    source,
                    Some(context),
                    QueryRootMode::ParentScope { levels_up: 1 },
                )
                .is_some_and(|zone| {
                    matches!(
                        classify_zone_point(world, zone, origin),
                        Ok(ZoneRelation::Inside | ZoneRelation::Boundary)
                    )
                });
                if !inside {
                    continue;
                }
            }
            let Some(bvh) = &set.bvh else {
                continue;
            };
            let Some(to_frame) = TransformSystem::world_model(world, set.frame).and_then(mat4_inverse)
            else {
                continue;
            };
            // An affine map keeps the ray's parameter: o + t d in the world
            // is o' + t d' in the frame.
            let o = mat4_mul_vec4(to_frame, [origin[0], origin[1], origin[2], 1.0]);
            let d = mat4_mul_vec4(to_frame, [dir[0], dir[1], dir[2], 0.0]);
            let (o, d) = ([o[0], o[1], o[2]], [d[0], d[1], d[2]]);
            if d.iter().all(|v| v.abs() < 1e-9) {
                continue;
            }
            let ray = Ray::new(Point3::new(o[0], o[1], o[2]), Vector3::new(d[0], d[1], d[2]));
            for shape in bvh.traverse(&ray, &set.shapes) {
                let min = [shape.aabb.min.x, shape.aabb.min.y, shape.aabb.min.z];
                let max = [shape.aabb.max.x, shape.aabb.max.y, shape.aabb.max.z];
                let Some(t) = ray_aabb(o, d, min, max) else {
                    continue;
                };
                if t.is_finite() && t >= 0.0 && t <= max_distance {
                    out.push((shape.component, t, shape.kind));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::BvhSystem;
    use crate::engine::ecs::component::{
        CollisionShape, ComponentRef, RaycastContextComponent, RaycastableComponent,
        TransformComponent, ZoneComponent,
    };
    use crate::engine::ecs::system::{CameraSystem, LightSystem, TransformOperatorSystem, TransformSystem};
    use crate::engine::ecs::{ComponentId, World};

    fn propagate(world: &mut World, root: ComponentId) {
        TransformSystem::new().transform_changed(
            world,
            &mut crate::engine::graphics::VisualWorld::default(),
            root,
            &mut TransformOperatorSystem::new(),
            &mut CameraSystem::new(),
            &mut LightSystem::new(),
        );
    }

    fn at(world: &mut World, parent: ComponentId, position: [f32; 3]) -> ComponentId {
        let id = world.add_component(
            TransformComponent::new().with_position(position[0], position[1], position[2]),
        );
        world.add_child(parent, id).unwrap();
        id
    }

    fn zone(world: &mut World, parent: ComponentId, half: f32, raycastable: bool) -> ComponentId {
        let id = world.add_component(ZoneComponent::new(CollisionShape::cube_half_extents([half; 3])));
        world.add_child(parent, id).unwrap();
        if raycastable {
            let marker = world.add_component(RaycastableComponent::enabled());
            world.add_child(id, marker).unwrap();
        }
        id
    }

    /// A vehicle at x = 10 with a raycastable pole (a 1 m box, 1 m up) in
    /// its RaycastContext, which rays reach from within 2 m of the pole.
    fn fixture() -> (World, BvhSystem, ComponentId, ComponentId) {
        let mut world = World::default();
        let vehicle = world.add_component(TransformComponent::new().with_position(10.0, 0.0, 0.0));
        let reach_frame = at(&mut world, vehicle, [0.0, 1.0, 0.0]);
        let reach = zone(&mut world, reach_frame, 2.0, false);
        let guid = world.get_component_record(reach).unwrap().guid;
        let context = world.add_component(
            RaycastContextComponent::new().reach_zone(ComponentRef::Guid(guid)),
        );
        world.add_child(vehicle, context).unwrap();
        let pole_frame = world.add_component(TransformComponent::new().with_position(0.0, 1.0, 0.0));
        world.add_child(context, pole_frame).unwrap();
        let pole = zone(&mut world, pole_frame, 0.5, true);
        propagate(&mut world, vehicle);
        let mut bvh = BvhSystem::default();
        bvh.queue_renderable_added(pole);
        bvh.flush_pending(&world);
        (world, bvh, vehicle, pole)
    }

    fn hit(bvh: &BvhSystem, world: &World, origin: [f32; 3]) -> Option<(ComponentId, f32)> {
        bvh.raycast_target_candidates_in(world, origin, [0.0, 0.0, 1.0], 20.0)
            .first()
            .map(|&(id, t, _)| (id, t))
    }

    #[test]
    fn a_context_target_is_hit_only_by_rays_from_inside_its_reach() {
        let (world, bvh, _, pole) = fixture();
        assert_eq!(bvh.target_count(), 0, "the pole stays out of the world index");
        let (id, t) = hit(&bvh, &world, [10.0, 1.0, -1.5]).expect("a ray from within reach");
        assert_eq!(id, pole);
        assert!((t - 1.0).abs() < 1e-4, "{t}");
        assert!(hit(&bvh, &world, [10.0, 1.0, -10.0]).is_none(), "a ray from afar");
    }

    #[test]
    fn moving_the_vehicle_refits_nothing_and_rays_follow_it() {
        let (mut world, mut bvh, vehicle, pole) = fixture();
        let transform = world.get_component_by_id_as_mut::<TransformComponent>(vehicle).unwrap();
        transform.transform.translation = [20.0, 0.0, 0.0];
        transform.transform.recompute_model();
        propagate(&mut world, vehicle);
        bvh.take_flush_totals();
        bvh.queue_moved_targets(&world, vehicle, [pole]);
        bvh.flush_pending(&world);
        assert_eq!(bvh.take_flush_totals().0, 0, "the pole's local bounds didn't change");
        let (id, t) = hit(&bvh, &world, [20.0, 1.0, -1.5]).expect("the pole moved with it");
        assert_eq!(id, pole);
        assert!((t - 1.0).abs() < 1e-4, "{t}");
        assert!(hit(&bvh, &world, [10.0, 1.0, -1.5]).is_none(), "nothing left behind");
    }
}
