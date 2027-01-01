//! Sitting on whatever is on the seat (docs/task/sit-on-whats-on-the-seat.md).
//!
//! A seat with a `Mountable.cushion` box lifts its rider onto the highest
//! loose item in that box. Any Grabbable counts, whatever it is; what someone
//! wears or holds, and hinged parts such as doors, don't. The items are looked
//! up once, as the rider sits down: one put in their lap later doesn't raise
//! them, and one taken from under them lets them down.
use super::{
    ActiveMount, AttachmentSystem, avatars_under, effective_parent_world, is_descendant_or_self,
    resolve_required,
};
use crate::engine::ecs::component::{
    AvatarControlComponent, GrabbableComponent, MountableComponent, RiderComponent,
    TransformComponent,
};
use crate::engine::ecs::system::bounds_system::BoundsSystem;
use crate::engine::ecs::system::grabbable_system::is_hinged;
use crate::engine::ecs::system::model::collision_types::CollisionShape;
use crate::engine::ecs::system::pointer_system::nearest_ancestor_transform;
use crate::engine::ecs::system::{TransformSystem, zone_query};
use crate::engine::ecs::{AttachmentRef, ComponentId, IntentValue, SignalEmitter, World};
use crate::engine::graphics::RenderAssets;
use crate::engine::graphics::bounds::Aabb;
use crate::utils::math::{mat4_inverse, mat4_mul, mat4_mul_vec4};

/// Metres an item must reach over the cushion box's sides to be under the
/// rider rather than beside them.
const MIN_REACH: f32 = 0.04;
/// Metres per second a rider comes down once what was under them is gone.
const EASE_MPS: f32 = 0.4;

/// What one mounted rider sits on.
#[derive(Debug)]
pub(super) struct SeatStack {
    attachment: AttachmentRef,
    /// Items under the rider, with their bounds in their own frame.
    under: Vec<(ComponentId, Aabb)>,
    lift: f32,
}

/// A seat's cushion box: its floor is the cushion, and its height the most a
/// rider is lifted.
struct Cushion {
    zone: ComponentId,
    half: [f32; 3],
    frame: [[f32; 4]; 4],
    inverse: [[f32; 4]; 4],
}

impl Cushion {
    fn of(world: &World, mountable: ComponentId) -> Option<Self> {
        let source = world
            .get_component_by_id_as::<MountableComponent>(mountable)?
            .cushion
            .as_ref();
        let zone = resolve_required(world, mountable, source)?;
        let (shape, frame) = zone_query::zone_shape_frame(world, zone).ok()?;
        let CollisionShape::Cube { half_extents } = shape else {
            return None;
        };
        Some(Self {
            zone,
            half: half_extents,
            frame,
            inverse: mat4_inverse(frame)?,
        })
    }

    /// How far `bounds` of `item` stand over the cushion, in the box's own
    /// units; None while the item isn't on it.
    fn height_of(&self, world: &World, item: ComponentId, bounds: Aabb) -> Option<f32> {
        let model = TransformSystem::world_model(world, item)?;
        let on = bounds.transformed(mat4_mul(self.inverse, model));
        let across = [0, 2].into_iter().all(|axis| {
            on.min[axis] < self.half[axis] - MIN_REACH && on.max[axis] > MIN_REACH - self.half[axis]
        });
        let top = on.max[1] + self.half[1];
        (across && on.min[1] < self.half[1] && top > 0.0).then(|| top.min(2.0 * self.half[1]))
    }

    fn items(&self, world: &World, assets: &RenderAssets) -> Vec<(ComponentId, Aabb)> {
        world
            .ids_of::<GrabbableComponent>()
            .filter_map(|id| {
                let grabbable = world
                    .get_component_by_id_as::<GrabbableComponent>(id)
                    .filter(|grabbable| grabbable.enabled)?;
                let mut item = nearest_ancestor_transform(world, id)?;
                if grabbable.move_parent {
                    item = nearest_ancestor_transform(world, world.parent_of(item)?)?;
                }
                // The seat may itself be in something that can be picked up.
                if is_descendant_or_self(world, item, self.zone)
                    || is_hinged(world, item)
                    || is_on_someone(world, item)
                {
                    return None;
                }
                let bounds = item_bounds(world, assets, item)?;
                self.height_of(world, item, bounds)?;
                Some((item, bounds))
            })
            .collect()
    }

    fn lift(&self, world: &World, under: &[(ComponentId, Aabb)]) -> f32 {
        under
            .iter()
            .filter_map(|&(item, bounds)| self.height_of(world, item, bounds))
            .fold(0.0, f32::max)
    }
}

/// Held, holstered or worn: under a player or an avatar.
fn is_on_someone(world: &World, item: ComponentId) -> bool {
    let someone = |id| {
        world.get_component_by_id_as::<RiderComponent>(id).is_some()
            || world
                .get_component_by_id_as::<AvatarControlComponent>(id)
                .is_some()
    };
    let mut current = world.parent_of(item);
    while let Some(id) = current {
        if someone(id) || world.children_of(id).iter().copied().any(someone) {
            return true;
        }
        current = world.parent_of(id);
    }
    false
}

/// An item's size in its own frame: its authored zones, which body slots and
/// cargo beds also go by, or else what it draws.
fn item_bounds(world: &World, assets: &RenderAssets, item: ComponentId) -> Option<Aabb> {
    let inverse = mat4_inverse(TransformSystem::world_model(world, item)?)?;
    zone_query::zones_in_subtree(world, item, None)
        .into_iter()
        .filter_map(|zone| {
            let (shape, frame) = zone_query::zone_shape_frame(world, zone).ok()?;
            let half = match shape {
                CollisionShape::Cube { half_extents } => half_extents,
                CollisionShape::Sphere { radius } => [radius; 3],
                CollisionShape::CapsuleY {
                    radius,
                    half_segment,
                } => [radius, radius + half_segment, radius],
            };
            let bounds = Aabb {
                min: half.map(|v| -v),
                max: half,
            };
            Some(bounds.transformed(mat4_mul(inverse, frame)))
        })
        .reduce(|a, b| a.union(&b))
        .or_else(|| BoundsSystem::calculate_subtree_local_bounds(world, assets, item))
}

impl AttachmentSystem {
    /// Lift riders who just sat down onto what's on their seat, and let down
    /// those it was taken from. After `tick`, in the frame of the mount, so
    /// nobody is seen sitting inside a book. Costs nothing with no one seated.
    pub(crate) fn settle_seats(
        &mut self,
        world: &mut World,
        assets: &RenderAssets,
        emit: &mut dyn SignalEmitter,
        dt: f32,
    ) {
        let by_rider = &self.by_rider;
        self.stacks.retain(|rider, stack| {
            by_rider
                .get(rider)
                .is_some_and(|edge| edge.attachment == stack.attachment)
        });
        for (&rider, &edge) in by_rider {
            let known = self.stacks.get_mut(&rider);
            if known.as_ref().is_some_and(|stack| stack.lift <= 0.0) {
                continue;
            }
            let Some(cushion) = Cushion::of(world, edge.mountable) else {
                continue;
            };
            let (before, lift) = if let Some(stack) = known {
                stack.under.retain(|&(item, bounds)| {
                    !is_on_someone(world, item)
                        && cushion.height_of(world, item, bounds).is_some()
                });
                let before = stack.lift;
                let wanted = cushion.lift(world, &stack.under).min(before);
                stack.lift = (before - EASE_MPS * dt.max(0.0)).max(wanted);
                (before, stack.lift)
            } else {
                let under = cushion.items(world, assets);
                let lift = cushion.lift(world, &under);
                self.stacks.insert(
                    rider,
                    SeatStack {
                        attachment: edge.attachment,
                        under,
                        lift,
                    },
                );
                (0.0, lift)
            };
            if lift != before {
                raise(world, emit, edge, &cushion, lift - before, lift);
            }
        }
    }
}

/// Move a mounted rider along the cushion's up, and tell their avatar how far
/// above the seat its hips are.
fn raise(
    world: &mut World,
    emit: &mut dyn SignalEmitter,
    edge: ActiveMount,
    cushion: &Cushion,
    by: f32,
    lift: f32,
) {
    let root = edge.attachment.child();
    let up = cushion.frame[1];
    let parent = effective_parent_world(world, world.parent_of(root));
    let Some(inverse) = mat4_inverse(parent) else {
        return;
    };
    let moved = mat4_mul_vec4(inverse, [up[0] * by, up[1] * by, up[2] * by, 0.0]);
    let Some(transform) = world.get_component_by_id_as_mut::<TransformComponent>(root) else {
        return;
    };
    let transform = &mut transform.transform;
    for axis in 0..3 {
        transform.translation[axis] += moved[axis];
    }
    transform.recompute_model();
    emit.push_intent_now(
        root,
        IntentValue::UpdateTransform {
            component_id: root,
            translation: transform.translation,
            rotation_quat_xyzw: transform.rotation,
            scale: transform.scale,
        },
    );
    if let Some(rider) = world.get_component_by_id_as_mut::<RiderComponent>(edge.rider) {
        rider.seat_lift = lift;
    }
    for id in avatars_under(world, root) {
        if let Some(avatar) = world.get_component_by_id_as_mut::<AvatarControlComponent>(id) {
            avatar.seat_lift = lift;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::ecs::CommandQueue;
    use crate::engine::ecs::component::{ComponentRef, ZoneComponent};

    fn place(world: &mut World, parent: Option<ComponentId>, at: [f32; 3]) -> ComponentId {
        let id = world.add_component(TransformComponent::new().with_position(at[0], at[1], at[2]));
        let transform = &mut world
            .get_component_by_id_as_mut::<TransformComponent>(id)
            .unwrap()
            .transform;
        transform.set_matrix_world(transform.model);
        if let Some(parent) = parent {
            world.add_child(parent, id).unwrap();
        }
        id
    }

    fn guid(world: &World, id: ComponentId) -> ComponentRef {
        ComponentRef::Guid(world.get_component_record(id).unwrap().guid)
    }

    /// A book 0.1 m thick, lying at `at`.
    fn book(world: &mut World, at: [f32; 3]) -> ComponentId {
        let book = place(world, None, at);
        let zone = world.add_component(ZoneComponent::cube([0.1, 0.05, 0.1]));
        world.add_child(book, zone).unwrap();
        let grabbable = world.add_component(GrabbableComponent::new());
        world.add_child(book, grabbable).unwrap();
        book
    }

    /// A rider, and a seat whose cushion is 0.6 m under the mount anchor.
    fn scene() -> (World, ComponentId, ComponentId, ComponentId) {
        let mut world = World::default();
        let root = place(&mut world, None, [0.0; 3]);
        let rider = RiderComponent::new()
            .anchor(guid(&world, root))
            .movement_root(guid(&world, root));
        let rider = world.add_component(rider);
        world.add_child(root, rider).unwrap();
        let car = place(&mut world, None, [0.0; 3]);
        let entry = world.add_component(ZoneComponent::sphere(2.0));
        world.add_child(car, entry).unwrap();
        let seat = place(&mut world, Some(car), [5.0, 0.0, 0.0]);
        let over = place(&mut world, Some(car), [5.0, -0.45, 0.0]);
        let cushion = world.add_component(ZoneComponent::cube([0.2, 0.15, 0.2]));
        world.add_child(over, cushion).unwrap();
        let mountable = MountableComponent::new()
            .entry_zone(guid(&world, entry))
            .mount_anchor(guid(&world, seat))
            .dismount_anchor(guid(&world, seat))
            .cushion(guid(&world, cushion));
        let mountable = world.add_component(mountable);
        world.add_child(car, mountable).unwrap();
        (world, root, rider, mountable)
    }

    fn height(world: &World, root: ComponentId) -> f32 {
        world
            .get_component_by_id_as::<TransformComponent>(root)
            .unwrap()
            .transform
            .translation[1]
    }

    #[test]
    fn a_rider_sits_on_the_book_and_comes_down_when_it_is_taken() {
        let (mut world, root, rider, mountable) = scene();
        let under = book(&mut world, [5.0, -0.55, 0.0]);
        book(&mut world, [5.5, -0.35, 0.0]); // beside the sitter
        let assets = RenderAssets::new();
        let mut emit = CommandQueue::new();
        let mut system = AttachmentSystem::default();
        assert!(system.mount(&mut world, rider, mountable, true, &mut emit));
        system.settle_seats(&mut world, &assets, &mut emit, 0.0);
        assert!((height(&world, root) - 0.1).abs() < 1e-4, "{}", height(&world, root));

        // One put in their lap leaves them where they are.
        book(&mut world, [5.0, -0.40, 0.0]);
        system.settle_seats(&mut world, &assets, &mut emit, 1.0);
        assert!((height(&world, root) - 0.1).abs() < 1e-4);

        world.remove_component_subtree(under).unwrap();
        system.settle_seats(&mut world, &assets, &mut emit, 0.1);
        let easing = height(&world, root);
        assert!(easing > 0.01 && easing < 0.09, "{easing}");
        system.settle_seats(&mut world, &assets, &mut emit, 1.0);
        assert!(height(&world, root).abs() < 1e-4);
    }

    #[test]
    fn a_book_in_someones_hand_is_not_on_the_seat() {
        let (mut world, root, rider, mountable) = scene();
        let held = book(&mut world, [5.0, -0.55, 0.0]);
        let other = place(&mut world, None, [0.0; 3]);
        let other_rider = world.add_component(RiderComponent::new());
        world.add_child(other, other_rider).unwrap();
        world.add_child(other, held).unwrap();
        let mut emit = CommandQueue::new();
        let mut system = AttachmentSystem::default();
        assert!(system.mount(&mut world, rider, mountable, true, &mut emit));
        system.settle_seats(&mut world, &RenderAssets::new(), &mut emit, 0.0);
        assert_eq!(height(&world, root), 0.0);
    }
}
