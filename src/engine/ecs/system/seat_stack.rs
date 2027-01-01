//! Sitting on whatever is on the seat (docs/task/sit-on-whats-on-the-seat.md).
//!
//! A seat with a `Mountable.cushion` box lifts its rider onto the highest
//! loose item in that box. Any Grabbable counts, whatever it is; what someone
//! wears or holds, and hinged parts such as doors, don't. The items are looked
//! up once, as the rider sits down: one put in their lap later doesn't raise
//! them, and one taken from under them lets them down.
//!
//! On the bare cushion the hips are their own thighs' thickness above it, so
//! small and large riders both touch it, whatever height the seat's hips
//! transform is at.
//!
//! Someone already in the seat counts too: the next sits in their lap, as far
//! up as both their thighs are thick, and ahead of their chest. The seat says
//! who's in it, a peer's copy included, so nothing is tested for overlap.
use super::{
    ActiveMount, AttachmentSystem, avatars_under, effective_parent_world, is_descendant_or_self,
    resolve_required,
};
use crate::engine::ecs::component::{
    AvatarControlComponent, GrabbableComponent, MountableComponent, MultiplayerRole,
    MultiplayerSessionComponent, RiderComponent, TransformComponent,
};
use crate::engine::ecs::system::bounds_system::BoundsSystem;
use crate::engine::ecs::system::grabbable_system::is_hinged;
use crate::engine::ecs::system::model::collision_types::CollisionShape;
use crate::engine::ecs::system::pointer_system::nearest_ancestor_transform;
use crate::engine::ecs::system::{TransformSystem, zone_query};
use crate::engine::ecs::{AttachmentRef, ComponentId, IntentValue, SignalEmitter, World};
use crate::engine::graphics::RenderAssets;
use crate::engine::graphics::bounds::Aabb;
use crate::utils::math::{mat4_inverse, mat4_mul, mat4_mul_vec4, vec3_normalize};

/// Metres an item must reach over the cushion box's sides to be under the
/// rider rather than beside them.
const MIN_REACH: f32 = 0.04;
/// Metres per second a rider comes down once what was under them is gone.
const EASE_MPS: f32 = 0.4;
/// A thigh's thickness, bone to skin, as a share of its length. Measured on
/// three VRoid bodies: 0.19 to 0.20.
const THIGH_RADIUS: f32 = 0.2;
/// For this long after sitting down, a head that comes up higher than it can
/// be with the hips on the seat (they leaned in to grab it) takes the rider
/// down instead of lifting them off it.
const SETTLE_SEC: f32 = 2.0;
/// Metres of that left alone.
const SETTLED: f32 = 0.002;
/// How far along a lap someone sits, as a share of the thigh: about a torso's
/// depth, so their back clears the chest behind.
const LAP_FORWARD: f32 = 0.5;
/// Hip to knee, in metres, of an avatar that isn't measured yet.
const TYPICAL_THIGH: f32 = 0.42;

/// Where a rider's hips are from the seat, in metres: along the cushion's up,
/// and along the seat's -Z.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Perch {
    lift: f32,
    forward: f32,
}

/// What one mounted rider sits on.
#[derive(Debug)]
pub(super) struct SeatStack {
    attachment: AttachmentRef,
    /// Items under the rider, with their bounds in their own frame.
    under: Vec<(ComponentId, Aabb)>,
    /// The avatar whose lap they're in.
    lap: Option<ComponentId>,
    perch: Perch,
    /// The lift on the bare cushion.
    bare: f32,
    /// Seconds since they sat down.
    age: f32,
}

impl SeatStack {
    /// On the cushion itself, where nothing changes any more.
    fn is_down(&self) -> bool {
        self.under.is_empty()
            && self.lap.is_none()
            && self.perch == Perch { lift: self.bare, forward: 0.0 }
    }
}

/// The avatars in `seat`, each with its perch and thigh length in metres:
/// those under `root` (the rider's own), and everyone else's.
struct Sitters {
    own: Option<ComponentId>,
    /// None until their avatar is measured.
    own_thigh: Option<f32>,
    others: Vec<(ComponentId, Perch, f32)>,
}

impl Sitters {
    fn of(world: &World, root: ComponentId, seat: ComponentId) -> Self {
        let mut sitters = Self {
            own: None,
            own_thigh: None,
            others: Vec::new(),
        };
        for id in world.ids_of::<AvatarControlComponent>() {
            let Some(avatar) = world
                .get_component_by_id_as::<AvatarControlComponent>(id)
                .filter(|avatar| avatar.seat == Some(seat))
            else {
                continue;
            };
            let thigh = thigh_length(world, avatar);
            if is_descendant_or_self(world, root, id) {
                sitters.own = Some(id);
                sitters.own_thigh = thigh;
            } else {
                let thigh = thigh.unwrap_or(TYPICAL_THIGH);
                let perch = Perch {
                    lift: avatar.seat_lift,
                    forward: avatar.seat_forward,
                };
                sitters.others.push((id, perch, thigh));
            }
        }
        sitters
    }

    /// Hip joints rest a thigh's thickness above what they sit on, so from
    /// theirs to ours is both thighs.
    fn hips_apart(&self, thigh: f32) -> f32 {
        THIGH_RADIUS * (thigh + self.own_thigh.unwrap_or(TYPICAL_THIGH))
    }

    fn lap_of(&self, avatar: ComponentId) -> Option<Perch> {
        let &(_, perch, thigh) = self.others.iter().find(|(id, ..)| *id == avatar)?;
        Some(Perch {
            lift: perch.lift + self.hips_apart(thigh),
            forward: perch.forward + LAP_FORWARD * thigh,
        })
    }

    /// Whoever is on top of everyone else there.
    fn top(&self) -> Option<ComponentId> {
        self.others
            .iter()
            .max_by(|a, b| a.1.lift.total_cmp(&b.1.lift))
            .map(|&(id, ..)| id)
    }

    /// Someone in the same place as us: both sat down before hearing of the
    /// other.
    fn clashing(&self, at: Perch) -> Option<ComponentId> {
        self.others
            .iter()
            .find(|(_, perch, thigh)| {
                (perch.lift - at.lift).abs() < 0.5 * self.hips_apart(*thigh)
                    && (perch.forward - at.forward).abs() < 0.5 * LAP_FORWARD * thigh
            })
            .map(|&(id, ..)| id)
    }
}

fn thigh_length(world: &World, avatar: &AvatarControlComponent) -> Option<f32> {
    let model = TransformSystem::world_model(world, avatar.model_root_id?)?;
    let [x, y, z, _] = model[0];
    let length = avatar.thigh_length? * (x * x + y * y + z * z).sqrt();
    (length.is_finite() && length > 0.0).then_some(length)
}

/// The host keeps its place when two players took a seat at once.
fn gives_way(world: &World) -> bool {
    world.ids_of::<MultiplayerSessionComponent>().any(|id| {
        world
            .get_component_by_id_as::<MultiplayerSessionComponent>(id)
            .is_some_and(|session| session.enabled && session.role == MultiplayerRole::Client)
    })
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

    /// The lift that puts thighs of this length on the cushion, for a rider
    /// whose hips go at `hips`.
    fn bare_lift(&self, hips: [f32; 3], thigh: f32) -> f32 {
        let [x, y, z] = hips;
        let over = mat4_mul_vec4(self.inverse, [x, y, z, 1.0])[1] + self.half[1];
        let lift = THIGH_RADIUS * thigh - over;
        if lift.is_finite() { lift.clamp(-2.0 * self.half[1], 2.0 * self.half[1]) } else { 0.0 }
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
        if by_rider.is_empty() {
            return;
        }
        let gives_way = gives_way(world);
        for (&rider, &edge) in by_rider {
            let known = self.stacks.get_mut(&rider);
            let settling = known.as_ref().is_some_and(|stack| stack.age < SETTLE_SEC);
            if !gives_way && !settling && known.as_ref().is_some_and(|stack| stack.is_down()) {
                continue;
            }
            let Some(cushion) = Cushion::of(world, edge.mountable) else {
                continue;
            };
            let seat = world
                .get_component_by_id_as::<RiderComponent>(rider)
                .and_then(|rider| rider.seat);
            let sitters = seat.map(|(root, seat)| Sitters::of(world, root, seat));
            let bare = known.as_ref().map(|stack| stack.bare).unwrap_or_else(|| {
                let thigh = sitters.as_ref().and_then(|all| all.own_thigh);
                let hips = seat.and_then(|(_, seat)| TransformSystem::world_position(world, seat));
                thigh.zip(hips).map_or(0.0, |(thigh, hips)| cushion.bare_lift(hips, thigh))
            });
            let on = |lap: Option<ComponentId>, under: &[(ComponentId, Aabb)]| {
                let sat = Perch { lift: bare + cushion.lift(world, under), forward: 0.0 };
                lap.and_then(|avatar| sitters.as_ref()?.lap_of(avatar)).map_or(sat, |lap| Perch {
                    lift: lap.lift.max(sat.lift).min(bare.max(0.0) + 2.0 * cushion.half[1]),
                    forward: lap.forward,
                })
            };
            let mut excess = 0.0;
            let (before, perch) = if let Some(stack) = known {
                let dt = dt.max(0.0);
                stack.age += dt;
                if settling {
                    let avatar = sitters.as_ref().and_then(|all| all.own).and_then(|id| {
                        world.get_component_by_id_as::<AvatarControlComponent>(id)
                    });
                    excess = avatar
                        .map(|avatar| avatar.seat_excess)
                        .filter(|&excess| excess > SETTLED)
                        .map_or(0.0, |excess| excess.min(EASE_MPS * dt));
                }
                stack.under.retain(|&(item, bounds)| {
                    !is_on_someone(world, item)
                        && cushion.height_of(world, item, bounds).is_some()
                });
                stack.lap = stack
                    .lap
                    .filter(|&avatar| sitters.as_ref().is_some_and(|all| all.lap_of(avatar).is_some()));
                let before = stack.perch;
                let clash = sitters
                    .as_ref()
                    .filter(|_| gives_way && stack.lap.is_none())
                    .and_then(|all| all.clashing(before));
                if clash.is_some() {
                    stack.lap = clash;
                    stack.perch = on(stack.lap, &stack.under);
                } else {
                    let wanted = on(stack.lap, &stack.under);
                    let down = EASE_MPS * dt;
                    let ease = |from: f32, to: f32| (from - down).max(to.min(from));
                    stack.perch = Perch {
                        lift: ease(before.lift, wanted.lift),
                        forward: ease(before.forward, wanted.forward),
                    };
                }
                (before, stack.perch)
            } else {
                let under = cushion.items(world, assets);
                let lap = sitters.as_ref().and_then(Sitters::top);
                let perch = on(lap, &under);
                self.stacks.insert(
                    rider,
                    SeatStack {
                        attachment: edge.attachment,
                        under,
                        lap,
                        perch,
                        bare,
                        age: 0.0,
                    },
                );
                (Perch::default(), perch)
            };
            if excess > 0.0 {
                let up = vec3_normalize([cushion.frame[1][0], cushion.frame[1][1], cushion.frame[1][2]]);
                shift(world, emit, edge.attachment.child(), up.map(|v| -excess * v));
                // Measured afresh as the avatar is next posed.
                if let Some(avatar) = sitters
                    .as_ref()
                    .and_then(|all| all.own)
                    .and_then(|id| world.get_component_by_id_as_mut::<AvatarControlComponent>(id))
                {
                    avatar.seat_excess = 0.0;
                }
            }
            if perch != before {
                let ahead = seat.and_then(|(_, seat)| TransformSystem::world_model(world, seat));
                raise(world, emit, edge, &cushion, ahead, before, perch);
            }
        }
    }
}

/// Move a mounted rider's movement root by world metres.
fn shift(world: &mut World, emit: &mut dyn SignalEmitter, root: ComponentId, by: [f32; 3]) {
    let parent = effective_parent_world(world, world.parent_of(root));
    let Some(inverse) = mat4_inverse(parent) else {
        return;
    };
    let moved = mat4_mul_vec4(inverse, [by[0], by[1], by[2], 0.0]);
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
}

/// Move a mounted rider from one perch to another, along the cushion's up and
/// the -Z of `seat`, and tell their avatar where its hips are.
fn raise(
    world: &mut World,
    emit: &mut dyn SignalEmitter,
    edge: ActiveMount,
    cushion: &Cushion,
    seat: Option<[[f32; 4]; 4]>,
    from: Perch,
    to: Perch,
) {
    let root = edge.attachment.child();
    let up = cushion.frame[1];
    let back = seat.map_or([0.0; 3], |seat| vec3_normalize([seat[2][0], seat[2][1], seat[2][2]]));
    let (rise, ahead) = (to.lift - from.lift, to.forward - from.forward);
    let by: [f32; 3] = std::array::from_fn(|i| up[i] * rise - back[i] * ahead);
    shift(world, emit, root, by);
    if let Some(rider) = world.get_component_by_id_as_mut::<RiderComponent>(edge.rider) {
        rider.seat_lift = to.lift;
        rider.seat_forward = to.forward;
    }
    for id in avatars_under(world, root) {
        if let Some(avatar) = world.get_component_by_id_as_mut::<AvatarControlComponent>(id) {
            avatar.seat_lift = to.lift;
            avatar.seat_forward = to.forward;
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

    /// The rider's own avatar, and one already in the same seat, whose thighs
    /// are 0.4 m. Returns the other.
    fn with_someone_seated(world: &mut World, root: ComponentId, mountable: ComponentId) -> ComponentId {
        let seat = world.parent_of(mountable).unwrap();
        // The cushion is at -0.6, and 0.08 m is how thick their thighs are.
        let hips = place(world, Some(seat), [5.0, -0.52, 0.0]);
        let hips_ref = guid(world, hips);
        world
            .get_component_by_id_as_mut::<MountableComponent>(mountable)
            .unwrap()
            .seat = Some(hips_ref);
        let body = place(world, None, [0.0; 3]);
        let mut avatar = |parent, model| {
            let mut avatar = AvatarControlComponent::new();
            avatar.model_root_id = Some(model);
            avatar.thigh_length = Some(0.4);
            let id = world.add_component(avatar);
            world.add_child(parent, id).unwrap();
            id
        };
        avatar(root, root);
        let other = avatar(body, body);
        world
            .get_component_by_id_as_mut::<AvatarControlComponent>(other)
            .unwrap()
            .seat = Some(hips);
        other
    }

    fn at(world: &World, root: ComponentId) -> [f32; 3] {
        world
            .get_component_by_id_as::<TransformComponent>(root)
            .unwrap()
            .transform
            .translation
    }

    #[test]
    fn a_rider_sits_in_the_lap_of_whoever_is_there_until_they_leave() {
        let (mut world, root, rider, mountable) = scene();
        let other = with_someone_seated(&mut world, root, mountable);
        let seated = |world: &mut World, lift, seat| {
            let avatar = world
                .get_component_by_id_as_mut::<AvatarControlComponent>(other)
                .unwrap();
            avatar.seat_lift = lift;
            if !seat {
                avatar.seat = None;
            }
        };
        // They sit on something themselves.
        seated(&mut world, 0.05, true);
        let assets = RenderAssets::new();
        let mut emit = CommandQueue::new();
        let mut system = AttachmentSystem::default();
        assert!(system.mount(&mut world, rider, mountable, true, &mut emit));
        let sat = at(&world, root);
        system.settle_seats(&mut world, &assets, &mut emit, 0.0);
        let on_lap = at(&world, root);
        assert!((on_lap[1] - sat[1] - 0.21).abs() < 1e-4, "{on_lap:?}");
        assert!((sat[2] - on_lap[2] - 0.2).abs() < 1e-4, "{on_lap:?}");
        let rider_state = world.get_component_by_id_as::<RiderComponent>(rider).unwrap();
        assert!((rider_state.seat_lift - 0.21).abs() < 1e-4);
        assert!((rider_state.seat_forward - 0.2).abs() < 1e-4);

        seated(&mut world, 0.0, false);
        system.settle_seats(&mut world, &assets, &mut emit, 0.1);
        let easing = at(&world, root);
        assert!(easing[1] < on_lap[1] && easing[1] > sat[1], "{easing:?}");
        system.settle_seats(&mut world, &assets, &mut emit, 1.0);
        for (now, then) in at(&world, root).into_iter().zip(sat) {
            assert!((now - then).abs() < 1e-4);
        }
    }

    #[test]
    fn short_legs_sit_lower_and_a_head_that_comes_up_does_not_lift_them() {
        let (mut world, root, rider, mountable) = scene();
        let other = with_someone_seated(&mut world, root, mountable);
        world
            .get_component_by_id_as_mut::<AvatarControlComponent>(other)
            .unwrap()
            .seat = None;
        let own = avatars_under(&world, root)[0];
        let set = |world: &mut World, excess| {
            let avatar = world
                .get_component_by_id_as_mut::<AvatarControlComponent>(own)
                .unwrap();
            avatar.thigh_length = Some(0.2);
            avatar.seat_excess = excess;
        };
        set(&mut world, 0.0);
        let assets = RenderAssets::new();
        let mut emit = CommandQueue::new();
        let mut system = AttachmentSystem::default();
        assert!(system.mount(&mut world, rider, mountable, true, &mut emit));
        let sat = height(&world, root);
        system.settle_seats(&mut world, &assets, &mut emit, 0.0);
        assert!((height(&world, root) - sat + 0.04).abs() < 1e-4);

        // They leaned in to grab the seat, then straightened up.
        set(&mut world, 0.05);
        for _ in 0..3 {
            system.settle_seats(&mut world, &assets, &mut emit, 0.5);
        }
        assert!((height(&world, root) - sat + 0.09).abs() < 1e-4, "once per pose");
        system.settle_seats(&mut world, &assets, &mut emit, 1.0);
        // Standing up in the seat later does lift them.
        set(&mut world, 0.05);
        system.settle_seats(&mut world, &assets, &mut emit, 0.5);
        assert!((height(&world, root) - sat + 0.09).abs() < 1e-4);
    }

    #[test]
    fn when_two_sit_at_once_the_client_moves_onto_the_hosts_lap() {
        for client in [false, true] {
            let (mut world, root, rider, mountable) = scene();
            let other = with_someone_seated(&mut world, root, mountable);
            let session = if client {
                MultiplayerSessionComponent::join("127.0.0.1:7010")
            } else {
                MultiplayerSessionComponent::host("0.0.0.0:7010")
            };
            world.add_component(session);
            let avatar = |world: &mut World, seat| {
                let avatar = world
                    .get_component_by_id_as_mut::<AvatarControlComponent>(other)
                    .unwrap();
                std::mem::replace(&mut avatar.seat, seat)
            };
            // Not heard of yet as we sit down.
            let hips = avatar(&mut world, None);
            let assets = RenderAssets::new();
            let mut emit = CommandQueue::new();
            let mut system = AttachmentSystem::default();
            assert!(system.mount(&mut world, rider, mountable, true, &mut emit));
            system.settle_seats(&mut world, &assets, &mut emit, 0.0);
            let sat = at(&world, root);
            avatar(&mut world, hips);
            for _ in 0..3 {
                system.settle_seats(&mut world, &assets, &mut emit, 0.01);
            }
            let rise = at(&world, root)[1] - sat[1];
            let wanted = if client { 0.16 } else { 0.0 };
            assert!((rise - wanted).abs() < 1e-4, "client {client}: {rise}");
        }
    }
}
