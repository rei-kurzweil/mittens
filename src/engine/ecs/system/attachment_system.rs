use crate::engine::ecs::component::{
    AvatarControlComponent, ComponentRef, ControllerHand, MountableComponent, QueryRootMode,
    RiderComponent, SerializeComponent, TransformComponent, TransformOperatorComponent,
    XRHandComponent, resolve_component_ref,
};
use crate::engine::ecs::system::grabbable_system::ensure_generated_raycastable;
use crate::engine::ecs::system::pointer_system::nearest_ancestor_transform;
use crate::engine::ecs::system::{TransformSystem, ZoneRelation, classify_zone_point};
use crate::engine::ecs::{
    AttachmentRef, ComponentId, EventSignal, IntentValue, SignalEmitter, World,
};
use crate::engine::transform::TransformTrs;
use crate::utils::math::{mat_to_quat, mat4_inverse, mat4_mul, quat_normalize, quat_rotate_vec3};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Copy)]
struct ActiveMount {
    rider: ComponentId,
    mountable: ComponentId,
    rider_anchor: ComponentId,
    mount_anchor: ComponentId,
    dismount_anchor: ComponentId,
    helper_serialize: ComponentId,
    attachment: AttachmentRef,
    original_parent: Option<ComponentId>,
    suspended_velocity: Option<(ComponentId, bool)>,
}

/// Validated view of a managed occupancy relationship. World owns `attachment`;
/// Rider/Mountable and mount frames are semantic endpoints, not its edge endpoints.
#[derive(Debug, Clone, Copy)]
pub struct MountedRelationship {
    pub rider: ComponentId,
    pub mountable: ComponentId,
    pub movement_root: ComponentId,
    pub rider_anchor: ComponentId,
    pub mount_anchor: ComponentId,
    pub attachment: AttachmentRef,
}

/// Owns live Rider -> Mountable relationships.
///
/// Zones stay passive: they are queried synchronously when a grip attempts a
/// mount. The per-frame work is validating active edges and one point test per
/// free auto-mount seat and unmounted Rider.
#[derive(Debug, Default)]
pub struct AttachmentSystem {
    by_rider: HashMap<ComponentId, ActiveMount>,
    rider_by_mountable: HashMap<ComponentId, ComponentId>,
    rider_by_root: HashMap<ComponentId, ComponentId>,
    mounted_this_frame: HashSet<ComponentId>,
    mounted_avatars: HashSet<ComponentId>,
    mounted_avatar_revision: Option<u64>,
    riders: HashSet<ComponentId>,
    mountables: HashSet<ComponentId>,
    /// Riders standing on a carry mountable's deck (see attachment_carry.rs).
    carries: HashMap<ComponentId, carry::ActiveCarry>,
    /// Each carry mountable's frame world matrix at the previous fixed step.
    carrier_frames: HashMap<ComponentId, [[f32; 4]; 4]>,
    carry_contacts: Vec<carry::CarryContact>,
    /// Riders who got up since the last fixed step, and the mount anchor of
    /// the seat they left. Their velocity is zero relative to its vehicle.
    left_seats: HashMap<ComponentId, ComponentId>,
    /// What each mounted rider sits on (seat_stack.rs).
    stacks: HashMap<ComponentId, seat_stack::SeatStack>,
    seat_button: seat_button::SeatButtonState,
}

#[path = "attachment_carry.rs"]
mod carry;
#[path = "seat_button.rs"]
mod seat_button;
#[path = "seat_stack.rs"]
mod seat_stack;
pub(crate) use carry::{AirFrame, CarryContact, carrier_of, carrier_velocity, rider_seat, rider_seat_offset, shared_carrier_named, shared_carrier_of, shared_seat_named};
pub(crate) use seat_button::seat_position;

impl AttachmentSystem {
    pub fn mounted_relationship(
        &self,
        world: &World,
        rider: ComponentId,
    ) -> Option<MountedRelationship> {
        let edge = *self.by_rider.get(&rider)?;
        edge_is_valid(world, edge).then_some(MountedRelationship {
            rider: edge.rider,
            mountable: edge.mountable,
            movement_root: edge.attachment.child(),
            rider_anchor: edge.rider_anchor,
            mount_anchor: edge.mount_anchor,
            attachment: edge.attachment,
        })
    }

    pub(crate) fn is_movement_root_mounted(&self, world: &World, target: ComponentId) -> bool {
        self.rider_by_root
            .get(&target)
            .is_some_and(|&rider| self.mounted_relationship(world, rider).is_some())
    }

    pub(crate) fn is_avatar_mounted(&self, avatar: ComponentId) -> bool {
        self.mounted_avatars.contains(&avatar)
    }

    pub(super) fn sync_mounted_avatars(&mut self, world: &World) {
        let revision = world.query_revision();
        if self.mounted_avatar_revision == Some(revision) {
            return;
        }
        self.mounted_avatar_revision = Some(revision);
        self.mounted_avatars.clear();
        let mut pending = Vec::new();
        for &edge in self.by_rider.values() {
            if !edge_is_valid(world, edge) {
                continue;
            }
            pending.push(edge.attachment.child());
            while let Some(id) = pending.pop() {
                if world
                    .get_component_by_id_as::<AvatarControlComponent>(id)
                    .is_some()
                {
                    self.mounted_avatars.insert(id);
                }
                pending.extend(
                    world
                        .children_of(id)
                        .iter()
                        .copied()
                        .filter(|&child| world.parent_of(child) == Some(id)),
                );
            }
        }
    }

    pub(super) fn on_mount_changed(&mut self, world: &World) {
        self.mounted_avatar_revision = None;
        self.sync_mounted_avatars(world);
    }

    /// Reconcile only the affected relationship at an interaction boundary.
    /// Periodic tick still handles endpoint changes without an interaction.
    fn reconcile_rider(
        &mut self,
        world: &mut World,
        rider: ComponentId,
        emit: &mut dyn SignalEmitter,
    ) {
        if self
            .by_rider
            .get(&rider)
            .is_some_and(|edge| !edge_is_valid(world, *edge))
        {
            let _ = self.dismount(world, rider, emit, false);
        }
    }

    pub fn register(
        &mut self,
        world: &mut World,
        mountable: ComponentId,
        emit: &mut dyn SignalEmitter,
    ) {
        let Some(component) = world.get_component_by_id_as::<MountableComponent>(mountable)
        else {
            return;
        };
        if !component.enabled {
            return;
        }
        // Builder calls may set the auto-mount zone after registration.
        self.mountables.insert(mountable);
        if component.carry {
            return;
        }
        let Some(owner) = world.parent_of(mountable).filter(|id| {
            world
                .get_component_by_id_as::<TransformComponent>(*id)
                .is_some()
        }) else {
            return;
        };
        ensure_generated_raycastable(world, owner, "mountable_generated_raycastable", emit);
    }

    pub fn register_rider(&mut self, rider: ComponentId) {
        self.riders.insert(rider);
    }

    pub fn begin_frame(&mut self) {
        self.mounted_this_frame.clear();
    }

    /// A new desktop grip (or a scripted left-hand one) in the mounted
    /// Rider's scope pops that Rider's current edge. XR riders get out with a
    /// button (seat_button.rs).
    pub fn try_dismount_for_pointer(
        &mut self,
        world: &mut World,
        pointer: ComponentId,
        emit: &mut dyn SignalEmitter,
    ) -> bool {
        if pointer_hand(world, pointer) == Some(ControllerHand::Right) {
            return false;
        }
        let Some(rider) = rider_for_pointer(world, pointer) else {
            return false;
        };
        self.reconcile_rider(world, rider, emit);
        if !self.by_rider.contains_key(&rider) {
            return false;
        }
        if self.mounted_this_frame.contains(&rider) {
            return true;
        }
        self.dismount(world, rider, emit, true)
    }

    /// Try to mount the pointer-associated Rider onto the Mountable resolved
    /// from a ray-hit renderable. Returns true only when the transaction commits.
    pub fn try_mount_from_hit(
        &mut self,
        world: &mut World,
        pointer: ComponentId,
        renderable: ComponentId,
        emit: &mut dyn SignalEmitter,
    ) -> bool {
        let Some(rider_id) = rider_for_pointer(world, pointer) else {
            return false;
        };
        self.reconcile_rider(world, rider_id, emit);
        if self.by_rider.contains_key(&rider_id) {
            return false;
        }
        // Several seats may share one grip surface (driver, passenger, bed):
        // pick the free one whose entry zone holds the rider. Otherwise the
        // first one runs the usual checks and rejects the mount as before.
        let probe = world
            .get_component_by_id_as::<RiderComponent>(rider_id)
            .and_then(|rider| resolve_required(world, rider_id, rider.anchor.as_ref()))
            .and_then(|id| nearest_ancestor_transform(world, id))
            .and_then(|id| TransformSystem::world_position(world, id));
        let candidates = mountables_for_hit(world, renderable);
        let Some(mountable_id) = candidates
            .iter()
            .copied()
            .find(|&id| {
                !self.rider_by_mountable.contains_key(&id)
                    && probe.is_some_and(|point| entry_zone_holds(world, id, point))
            })
            .or_else(|| candidates.first().copied())
        else {
            return false;
        };
        self.mount(world, rider_id, mountable_id, true, emit)
    }

    /// The mount transaction shared by grips and auto-mount zones. Returns
    /// true only when it commits.
    fn mount(
        &mut self,
        world: &mut World,
        rider_id: ComponentId,
        mountable_id: ComponentId,
        by_grip: bool,
        emit: &mut dyn SignalEmitter,
    ) -> bool {
        if let Some(&occupant) = self.rider_by_mountable.get(&mountable_id) {
            self.reconcile_rider(world, occupant, emit);
        }
        if self.rider_by_mountable.contains_key(&mountable_id) {
            return false;
        }

        let Some(rider) = world
            .get_component_by_id_as::<RiderComponent>(rider_id)
            .filter(|component| component.enabled)
            .cloned()
        else {
            return false;
        };
        let Some(mountable) = world
            .get_component_by_id_as::<MountableComponent>(mountable_id)
            .filter(|component| {
                component.enabled && !component.carry && (component.on_grip || !by_grip)
            })
            .cloned()
        else {
            return false;
        };

        let Some(rider_root) = resolve_required(world, rider_id, rider.movement_root.as_ref())
            .and_then(|id| nearest_ancestor_transform(world, id))
        else {
            return false;
        };
        if let Some(&occupant) = self.rider_by_root.get(&rider_root) {
            self.reconcile_rider(world, occupant, emit);
        }
        if self.rider_by_root.contains_key(&rider_root) {
            return false;
        }
        let Some(rider_anchor) = resolve_required(world, rider_id, rider.anchor.as_ref())
            .and_then(|id| nearest_ancestor_transform(world, id))
        else {
            return false;
        };
        let Some(entry_zone) = resolve_required(world, mountable_id, mountable.entry_zone.as_ref())
        else {
            return false;
        };
        let Some(mount_anchor) =
            resolve_required(world, mountable_id, mountable.mount_anchor.as_ref())
                .and_then(|id| nearest_ancestor_transform(world, id))
        else {
            return false;
        };
        let Some(dismount_anchor) =
            resolve_required(world, mountable_id, mountable.dismount_anchor.as_ref())
                .and_then(|id| nearest_ancestor_transform(world, id))
        else {
            return false;
        };

        if !is_descendant_or_self(world, rider_root, rider_anchor)
            || is_descendant_or_self(world, rider_root, mount_anchor)
        {
            return false;
        }
        let Some(probe) = TransformSystem::world_position(world, rider_anchor) else {
            return false;
        };
        if !matches!(
            classify_zone_point(world, entry_zone, probe),
            Ok(ZoneRelation::Inside | ZoneRelation::Boundary)
        ) {
            return false;
        }

        let Some(mount_world) = TransformSystem::world_model(world, mount_anchor) else {
            return false;
        };
        let seat = resolve_required(world, mountable_id, mountable.seat.as_ref())
            .and_then(|id| nearest_ancestor_transform(world, id));
        let Some(desired_root_world) = seat
            .and_then(|seat| seated_alignment(world, rider_root, seat, mount_world))
            .or_else(|| {
                horizontal_anchor_alignment(
                    world, rider_root, rider_anchor, mount_world, mount_world,
                )
            })
        else {
            return false;
        };

        let original_parent = world.parent_of(rider_root);
        let target_guid = match world.get_component_record(mount_anchor) {
            Some(record) => record.guid,
            None => return false,
        };
        let transform_parent = world.add_component_boxed_named(
            "mounted_transform_parent",
            Box::new(
                TransformOperatorComponent::parent().with_source(ComponentRef::Guid(target_guid)),
            ),
        );
        let serialize = world.add_component(SerializeComponent::off());
        let _ = world.add_child(transform_parent, serialize);
        if let Some(parent) = original_parent
            && world.add_child(parent, transform_parent).is_err()
        {
            let _ = world.remove_component_subtree(transform_parent);
            return false;
        }
        world.init_component_tree(transform_parent, emit);

        if set_parent_and_world(
            world,
            rider_root,
            Some(transform_parent),
            mount_world,
            desired_root_world,
            emit,
        )
        .is_err()
        {
            // Pose validation fails before reparenting. Do not replace the
            // original edge merely to roll back a transaction that never moved it.
            if world.parent_of(rider_root) == Some(transform_parent) {
                let _ = world.set_parent(rider_root, original_parent);
            }
            let _ = world.remove_component_subtree(transform_parent);
            return false;
        }
        // Walking is the vehicle script's decision (MountStarted); only the
        // seat's own motion freeze belongs to the connection.
        let suspended_velocity = original_parent.and_then(|owner| {
            let velocity = world
                .get_component_by_id_as_mut::<crate::engine::ecs::component::VelocityComponent>(
                    owner,
                )?;
            let enabled = velocity.enabled;
            velocity.enabled = false;
            velocity.linear_local_mps = [0.0; 3];
            velocity.grounded = false;
            Some((owner, enabled))
        });

        let edge = ActiveMount {
            rider: rider_id,
            mountable: mountable_id,
            rider_anchor,
            mount_anchor,
            dismount_anchor,
            helper_serialize: serialize,
            attachment: world
                .attachment_of(rider_root)
                .expect("committed mount has a structural attachment"),
            original_parent,
            suspended_velocity,
        };
        self.by_rider.insert(rider_id, edge);
        self.rider_by_mountable.insert(mountable_id, rider_id);
        self.rider_by_root.insert(rider_root, rider_id);
        self.mounted_this_frame.insert(rider_id);
        set_seat(world, rider_id, rider_root, seat);
        emit.push_event(
            mountable_id,
            EventSignal::MountStarted {
                rider: rider_id,
                mountable: mountable_id,
            },
        );
        true
    }

    pub fn tick(&mut self, world: &mut World, emit: &mut dyn SignalEmitter) {
        let invalid: Vec<ComponentId> = self
            .by_rider
            .iter()
            .filter_map(|(&rider, edge)| (!edge_is_valid(world, *edge)).then_some(rider))
            .collect();
        for rider in invalid {
            let _ = self.dismount(world, rider, emit, false);
        }
        if !self.mountables.is_empty() && !self.riders.is_empty() {
            self.auto_mount(world, emit);
        }
    }

    /// Mount each free Rider whose movement root stands in a free seat's
    /// auto-mount zone. Riders exist only for local players, so each peer
    /// mounts its own player, as a grip would.
    fn auto_mount(&mut self, world: &mut World, emit: &mut dyn SignalEmitter) {
        self.riders
            .retain(|&id| world.get_component_by_id_as::<RiderComponent>(id).is_some());
        self.mountables
            .retain(|&id| world.get_component_by_id_as::<MountableComponent>(id).is_some());
        let riders: Vec<ComponentId> = self
            .riders
            .iter()
            .copied()
            .filter(|rider| !self.by_rider.contains_key(rider))
            .collect();
        for rider in riders {
            let Some(root) = world
                .get_component_by_id_as::<RiderComponent>(rider)
                .filter(|component| component.enabled)
                .and_then(|component| {
                    resolve_required(world, rider, component.movement_root.as_ref())
                })
                .and_then(|id| nearest_ancestor_transform(world, id))
                .and_then(|id| TransformSystem::world_position(world, id))
            else {
                continue;
            };
            let seats: Vec<ComponentId> = self
                .mountables
                .iter()
                .copied()
                .filter(|seat| !self.rider_by_mountable.contains_key(seat))
                .filter(|seat| {
                    world
                        .get_component_by_id_as::<MountableComponent>(*seat)
                        .is_some_and(|mountable| !mountable.carry)
                })
                .collect();
            for seat in seats {
                let inside = world
                    .get_component_by_id_as::<MountableComponent>(seat)
                    .filter(|mountable| mountable.enabled)
                    .and_then(|mountable| {
                        resolve_required(world, seat, mountable.auto_mount_zone.as_ref())
                    })
                    .is_some_and(|zone| {
                        matches!(
                            classify_zone_point(world, zone, root),
                            Ok(ZoneRelation::Inside | ZoneRelation::Boundary)
                        )
                    });
                if inside && self.mount(world, rider, seat, false, emit) {
                    break;
                }
            }
        }
    }

    fn dismount(
        &mut self,
        world: &mut World,
        rider: ComponentId,
        emit: &mut dyn SignalEmitter,
        require_dismount_anchor: bool,
    ) -> bool {
        let Some(edge) = self.by_rider.get(&rider).copied() else {
            return false;
        };
        // A caller's detach/reparent/replacement wins over restoration. Only a
        // relationship that still owns the exact World edge may move its root.
        let owns_attachment = world.attachment_is_live(edge.attachment);
        let desired_world =
            TransformSystem::world_model(world, edge.dismount_anchor).and_then(|target| {
                let current_root = TransformSystem::world_model(world, edge.attachment.child())?;
                horizontal_anchor_alignment(
                    world,
                    edge.attachment.child(),
                    edge.rider_anchor,
                    target,
                    current_root,
                )
            });
        if require_dismount_anchor && owns_attachment && desired_world.is_none() {
            return false;
        }
        let desired_world =
            desired_world.or_else(|| TransformSystem::world_model(world, edge.attachment.child()));

        let original_parent = edge
            .original_parent
            .filter(|id| world.get_component_record(*id).is_some());
        if owns_attachment
            && world
                .get_component_record(edge.attachment.child())
                .is_some()
        {
            let parent_world = effective_parent_world(world, original_parent);
            let restored = desired_world.is_some_and(|desired| {
                set_parent_and_world(
                    world,
                    edge.attachment.child(),
                    original_parent,
                    parent_world,
                    desired,
                    emit,
                )
                .is_ok()
            });
            if !restored {
                let _ = world.set_parent(edge.attachment.child(), original_parent);
            }
        }
        if let Some((owner, enabled)) = edge.suspended_velocity
            && let Some(v) = world
                .get_component_by_id_as_mut::<crate::engine::ecs::component::VelocityComponent>(
                    owner,
                )
        {
            v.enabled = enabled;
            v.linear_local_mps = [0.0; 3];
            v.grounded = false;
        }
        // An external caller may have replaced an edge beneath our helper. Do
        // not delete its surviving subtree merely to retire a managed resource.
        if world
            .get_component_record(edge.attachment.parent())
            .is_some()
            && world
                .children_of(edge.attachment.parent())
                .iter()
                .all(|&child| child == edge.helper_serialize)
        {
            let _ = world.remove_component_subtree(edge.attachment.parent());
        }
        set_seat(world, rider, edge.attachment.child(), None);
        self.by_rider.remove(&rider);
        self.left_seats.insert(rider, edge.mount_anchor);
        self.rider_by_mountable.remove(&edge.mountable);
        self.rider_by_root.remove(&edge.attachment.child());
        emit.push_event(
            edge.mountable,
            EventSignal::MountEnded {
                rider: edge.rider,
                mountable: edge.mountable,
            },
        );
        true
    }
}

fn resolve_required(
    world: &World,
    owner: ComponentId,
    source: Option<&ComponentRef>,
) -> Option<ComponentId> {
    resolve_component_ref(
        world,
        source?,
        Some(owner),
        QueryRootMode::ParentScope { levels_up: 1 },
    )
}

fn rider_for_pointer(world: &World, pointer: ComponentId) -> Option<ComponentId> {
    let mut current = Some(pointer);
    while let Some(id) = current {
        if world
            .get_component_by_id_as::<RiderComponent>(id)
            .is_some_and(|rider| rider.enabled)
        {
            return Some(id);
        }
        if world
            .get_component_by_id_as::<TransformComponent>(id)
            .is_some()
        {
            let mut riders = world.children_of(id).iter().copied().filter(|child| {
                world
                    .get_component_by_id_as::<RiderComponent>(*child)
                    .is_some_and(|rider| rider.enabled)
            });
            let rider = riders.next();
            if rider.is_some() && riders.next().is_none() {
                return rider;
            }
            if rider.is_some() {
                return None;
            }
        }
        current = world.parent_of(id);
    }
    None
}

fn pointer_hand(world: &World, pointer: ComponentId) -> Option<ControllerHand> {
    let mut current = Some(pointer);
    while let Some(id) = current {
        if let Some(hand) = world.get_component_by_id_as::<XRHandComponent>(id) {
            return Some(hand.hand);
        }
        current = world.parent_of(id);
    }
    None
}

/// The grip-enabled Mountables on the first transform up the hit's ancestry
/// that has any, in child order. A grabbable part below them (a hinged truck
/// door, a pistol riding in the bed) owns the grip instead, so none.
fn mountables_for_hit(world: &World, renderable: ComponentId) -> Vec<ComponentId> {
    let grips = |id: ComponentId| {
        world
            .get_component_by_id_as::<MountableComponent>(id)
            .is_some_and(|mountable| mountable.enabled && mountable.on_grip)
    };
    let mut current = Some(renderable);
    while let Some(id) = current {
        if grips(id) {
            return vec![id];
        }
        if world
            .get_component_by_id_as::<TransformComponent>(id)
            .is_some()
        {
            let found: Vec<ComponentId> = world
                .children_of(id)
                .iter()
                .copied()
                .filter(|&child| grips(child))
                .collect();
            if !found.is_empty() {
                return found;
            }
            if world.children_of(id).iter().any(|&child| {
                world
                    .get_component_by_id_as::<crate::engine::ecs::component::GrabbableComponent>(
                        child,
                    )
                    .is_some_and(|grabbable| grabbable.enabled)
            }) {
                return Vec::new();
            }
        }
        current = world.parent_of(id);
    }
    Vec::new()
}

fn entry_zone_holds(world: &World, mountable: ComponentId, point: [f32; 3]) -> bool {
    world
        .get_component_by_id_as::<MountableComponent>(mountable)
        .and_then(|component| resolve_required(world, mountable, component.entry_zone.as_ref()))
        .is_some_and(|zone| {
            matches!(
                classify_zone_point(world, zone, point),
                Ok(ZoneRelation::Inside | ZoneRelation::Boundary)
            )
        })
}

fn relative_matrix(
    world: &World,
    root: ComponentId,
    descendant: ComponentId,
) -> Option<[[f32; 4]; 4]> {
    let root_world = TransformSystem::world_model(world, root)?;
    let descendant_world = TransformSystem::world_model(world, descendant)?;
    Some(mat4_mul(mat4_inverse(root_world)?, descendant_world))
}

/// Place the rider anchor at `target_world` while keeping the movement root
/// horizontal. `yaw_source_world` supplies heading independently from target
/// pitch/roll: the mount anchor supplies it on entry, while the current rider
/// root supplies it on exit.
fn horizontal_anchor_alignment(
    world: &World,
    rider_root: ComponentId,
    rider_anchor: ComponentId,
    target_world: [[f32; 4]; 4],
    yaw_source_world: [[f32; 4]; 4],
) -> Option<[[f32; 4]; 4]> {
    let anchor_from_root =
        TransformTrs::from_matrix(relative_matrix(world, rider_root, rider_anchor)?).ok()?;
    let root_world =
        TransformTrs::from_matrix(TransformSystem::world_model(world, rider_root)?).ok()?;
    let source_rotation = mat_to_quat(yaw_source_world);
    let yaw_rotation = quat_normalize([0.0, source_rotation[1], 0.0, source_rotation[3]]);
    let scaled_anchor_offset = [
        anchor_from_root.translation[0] * root_world.scale[0],
        anchor_from_root.translation[1] * root_world.scale[1],
        anchor_from_root.translation[2] * root_world.scale[2],
    ];
    let anchor_offset_world = quat_rotate_vec3(yaw_rotation, scaled_anchor_offset);
    TransformTrs::new(
        [
            target_world[3][0] - anchor_offset_world[0],
            target_world[3][1] - anchor_offset_world[1],
            target_world[3][2] - anchor_offset_world[2],
        ],
        yaw_rotation,
        root_world.scale,
    )
    .to_matrix()
    .ok()
}

/// The avatars under a movement root.
fn avatars_under(world: &World, root: ComponentId) -> Vec<ComponentId> {
    let mut found = Vec::new();
    let mut pending = vec![root];
    while let Some(id) = pending.pop() {
        if world
            .get_component_by_id_as::<AvatarControlComponent>(id)
            .is_some()
        {
            found.push(id);
        }
        pending.extend(
            world
                .children_of(id)
                .iter()
                .copied()
                .filter(|&child| world.parent_of(child) == Some(id)),
        );
    }
    found
}

/// Sit the rider's avatars on `seat`, or stand them up again.
fn set_seat(world: &mut World, rider: ComponentId, root: ComponentId, seat: Option<ComponentId>) {
    if let Some(component) = world.get_component_by_id_as_mut::<RiderComponent>(rider) {
        component.seat = seat.map(|seat| (root, seat));
        component.seat_lift = 0.0;
        component.seat_forward = 0.0;
    }
    for id in avatars_under(world, root) {
        if let Some(avatar) = world.get_component_by_id_as_mut::<AvatarControlComponent>(id) {
            avatar.seat = seat;
            avatar.seat_lift = 0.0;
            avatar.seat_forward = 0.0;
            avatar.seat_excess = 0.0;
        }
    }
}

/// Like `horizontal_anchor_alignment`, with the avatar's head where it is
/// sitting upright with its hips on the seat, so eye height follows the
/// avatar's size. None without a bound avatar to measure.
fn seated_alignment(
    world: &World,
    rider_root: ComponentId,
    seat: ComponentId,
    mount_world: [[f32; 4]; 4],
) -> Option<[[f32; 4]; 4]> {
    let avatar = avatars_under(world, rider_root).into_iter().find_map(|id| {
        world
            .get_component_by_id_as::<AvatarControlComponent>(id)
            .filter(|avatar| avatar.seated_head_offset.is_some())
    })?;
    let head = avatar.displaced_head?;
    let model = TransformTrs::from_matrix(TransformSystem::world_model(
        world,
        avatar.model_root_id?,
    )?)
    .ok()?;
    let mut target = TransformSystem::world_model(world, seat)?;
    let offset = avatar.seated_head_offset?.map(|v| v * model.scale[0]);
    let offset = quat_rotate_vec3(quat_normalize(mat_to_quat(target)), offset);
    for (i, value) in offset.into_iter().enumerate() {
        target[3][i] += value;
    }
    horizontal_anchor_alignment(world, rider_root, head, target, mount_world)
}

fn is_descendant_or_self(world: &World, ancestor: ComponentId, mut node: ComponentId) -> bool {
    loop {
        if node == ancestor {
            return true;
        }
        let Some(parent) = world.parent_of(node) else {
            return false;
        };
        node = parent;
    }
}

fn effective_parent_world(world: &World, parent: Option<ComponentId>) -> [[f32; 4]; 4] {
    let Some(mut current) = parent else {
        return crate::utils::math::mat4_identity();
    };
    loop {
        if let Some(matrix) = TransformSystem::transform_world(world, current) {
            return matrix;
        }
        if let Some(transform_parent) = world
            .get_component_by_id_as::<TransformOperatorComponent>(current)
            .and_then(|operator| operator.parent_settings())
            && let Some(target) = transform_parent.resolve_target_component(world)
            && let Some(matrix) = TransformSystem::world_model(world, target)
        {
            return matrix;
        }
        let Some(parent) = world.parent_of(current) else {
            return crate::utils::math::mat4_identity();
        };
        current = parent;
    }
}

fn set_parent_and_world(
    world: &mut World,
    root: ComponentId,
    new_parent: Option<ComponentId>,
    parent_world: [[f32; 4]; 4],
    desired_world: [[f32; 4]; 4],
    emit: &mut dyn SignalEmitter,
) -> Result<(), String> {
    let inverse_parent = mat4_inverse(parent_world).ok_or("attachment parent is singular")?;
    let local = mat4_mul(inverse_parent, desired_world);
    let trs = TransformTrs::from_matrix(local).map_err(|error| error.to_string())?;
    let old_parent = world.parent_of(root);
    world.set_parent(root, new_parent).map_err(str::to_string)?;
    let transform = world
        .get_component_by_id_as_mut::<TransformComponent>(root)
        .ok_or("attachment root is not a transform")?;
    transform.transform.translation = trs.translation;
    transform.transform.rotation = trs.rotation_quat_xyzw;
    transform.transform.scale = trs.scale;
    transform.transform.recompute_model();
    TransformSystem::set_cached_world(world, root, desired_world);
    emit.push_event(
        root,
        EventSignal::ParentChanged {
            child: root,
            old_parent,
            new_parent,
        },
    );
    emit.push_intent_now(
        root,
        IntentValue::UpdateTransform {
            component_id: root,
            translation: trs.translation,
            rotation_quat_xyzw: trs.rotation_quat_xyzw,
            scale: trs.scale,
        },
    );
    Ok(())
}

fn edge_is_valid(world: &World, edge: ActiveMount) -> bool {
    world
        .get_component_by_id_as::<RiderComponent>(edge.rider)
        .is_some_and(|rider| rider.enabled)
        && world
            .get_component_by_id_as::<MountableComponent>(edge.mountable)
            .is_some_and(|mountable| mountable.enabled)
        && world
            .get_component_record(edge.attachment.child())
            .is_some()
        && world.get_component_record(edge.rider_anchor).is_some()
        && world.get_component_record(edge.mount_anchor).is_some()
        && world.get_component_record(edge.dismount_anchor).is_some()
        && world
            .get_component_record(edge.attachment.parent())
            .is_some()
        && world.attachment_is_live(edge.attachment)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::ecs::CommandQueue;
    use crate::engine::ecs::RxWorld;
    use crate::engine::ecs::component::{
        ControllerPoseKind, InputComponent, InputXRGamepadComponent, PointerComponent,
        RaycastableComponent, ZoneComponent,
    };

    fn guid_ref(world: &World, component: ComponentId) -> ComponentRef {
        ComponentRef::Guid(world.get_component_record(component).unwrap().guid)
    }

    fn transform(world: &mut World, position: [f32; 3]) -> ComponentId {
        let id = world.add_component(TransformComponent::new().with_position(
            position[0],
            position[1],
            position[2],
        ));
        let component = world
            .get_component_by_id_as_mut::<TransformComponent>(id)
            .unwrap();
        component.transform.set_matrix_world(component.transform.model);
        id
    }

    struct Fixture {
        world: World,
        rider: ComponentId,
        root: ComponentId,
        anchor: ComponentId,
        input: ComponentId,
        pointer: ComponentId,
        car: ComponentId,
        mountable: ComponentId,
    }

    fn fixture(rider_position: [f32; 3]) -> Fixture {
        let mut world = World::default();
        let root = transform(&mut world, rider_position);
        let anchor = transform(&mut world, rider_position);
        world.add_child(root, anchor).unwrap();
        let pointer = world.add_component(PointerComponent::new());
        world.add_child(anchor, pointer).unwrap();
        let input = world.add_component(InputXRGamepadComponent::new());
        world.add_child(root, input).unwrap();
        let rider = world.add_component(
            RiderComponent::new()
                .anchor(guid_ref(&world, anchor))
                .movement_root(guid_ref(&world, root))
                .input(guid_ref(&world, input)),
        );
        world.add_child(root, rider).unwrap();

        let car = transform(&mut world, [0.0, 0.0, 0.0]);
        let zone = world.add_component(ZoneComponent::sphere(2.0));
        world.add_child(car, zone).unwrap();
        let mount_anchor = transform(&mut world, [10.0, 0.0, 0.0]);
        world.add_child(car, mount_anchor).unwrap();
        let dismount_anchor = transform(&mut world, [3.0, 0.0, 0.0]);
        world.add_child(car, dismount_anchor).unwrap();
        let mountable = world.add_component(
            MountableComponent::new()
                .entry_zone(guid_ref(&world, zone))
                .mount_anchor(guid_ref(&world, mount_anchor))
                .dismount_anchor(guid_ref(&world, dismount_anchor)),
        );
        world.add_child(car, mountable).unwrap();

        Fixture {
            world,
            rider,
            root,
            anchor,
            input,
            pointer,
            car,
            mountable,
        }
    }

    fn lifecycle_counts(emit: &mut CommandQueue) -> (usize, usize) {
        let mut rx = RxWorld::default();
        emit.drain_into_rx(&mut rx);
        let events = rx.drain_ready_events();
        (
            events
                .iter()
                .filter(|s| matches!(s.event, Some(EventSignal::MountStarted { .. })))
                .count(),
            events
                .iter()
                .filter(|s| matches!(s.event, Some(EventSignal::MountEnded { .. })))
                .count(),
        )
    }

    #[test]
    fn the_seat_button_offers_what_is_looked_at_and_gets_in_and_out() {
        use crate::engine::ecs::component::{InputXRComponent, SeatOffer};
        // The seat is 10 m along +X, and the zone round the car holds them.
        let mut f = fixture([0.0; 3]);
        // The headset drives `head`. The anchor is on a head bone that faces
        // the other way, as avatars' do, and doesn't count.
        let input_xr = f.world.add_component(InputXRComponent::on());
        f.world.add_child(f.root, input_xr).unwrap();
        f.world.set_parent(f.input, Some(input_xr)).unwrap();
        let head = transform(&mut f.world, [0.0; 3]);
        f.world.add_child(input_xr, head).unwrap();
        let mut system = AttachmentSystem::default();
        let mut emit = CommandQueue::new();
        system.register_rider(f.rider);
        system.register(&mut f.world, f.mountable, &mut emit);
        let offer = |f: &Fixture| {
            f.world.get_component_by_id_as::<RiderComponent>(f.rider).unwrap().seat_offer
        };
        let turn = |f: &mut Fixture, yaw: f32| {
            for (id, yaw) in [(head, yaw), (f.anchor, yaw + std::f32::consts::PI)] {
                let node = f.world.get_component_by_id_as_mut::<TransformComponent>(id).unwrap();
                let (s, c) = yaw.sin_cos();
                let mut pose = node.transform.matrix_world();
                pose[0] = [c, 0.0, -s, 0.0];
                pose[2] = [s, 0.0, c, 0.0];
                node.transform.set_matrix_world(pose);
            }
        };
        // Facing -Z, it's at a right angle: a press is left for the jump.
        assert!(!system.tick_seat_button(&mut f.world, true, 0.2, &mut emit));
        assert_eq!(offer(&f), None);
        system.tick_seat_button(&mut f.world, false, 0.2, &mut emit);

        // Facing +X.
        turn(&mut f, -std::f32::consts::FRAC_PI_2);
        system.tick_seat_button(&mut f.world, false, 0.2, &mut emit);
        assert_eq!(offer(&f), Some(SeatOffer { mountable: f.mountable, seated: false }));
        // Held still by something else, or flying: nothing on offer.
        let input = f.input;
        let set = |f: &mut Fixture, locomotion: bool| {
            f.world
                .get_component_by_id_as_mut::<InputXRGamepadComponent>(input)
                .unwrap()
                .locomotion = locomotion;
        };
        set(&mut f, false);
        system.tick_seat_button(&mut f.world, false, 0.2, &mut emit);
        assert_eq!(offer(&f), None);
        set(&mut f, true);

        assert!(system.tick_seat_button(&mut f.world, true, 0.01, &mut emit));
        assert!(system.mounted_relationship(&f.world, f.rider).is_some());
        assert_eq!(offer(&f), Some(SeatOffer { mountable: f.mountable, seated: true }));
        // Held, it stays the seat's press and does nothing more.
        assert!(system.tick_seat_button(&mut f.world, true, 0.2, &mut emit));
        assert!(system.mounted_relationship(&f.world, f.rider).is_some());
        assert!(!system.tick_seat_button(&mut f.world, false, 0.2, &mut emit));
        // Walking is off in a seat; the button still gets out.
        set(&mut f, false);
        assert!(system.tick_seat_button(&mut f.world, true, 0.01, &mut emit));
        assert!(system.mounted_relationship(&f.world, f.rider).is_none());
    }

    #[test]
    #[ignore = "manual release-build comparison; timing is not a CI assertion"]
    fn attachment_cleanup_benchmark() {
        use std::hint::black_box;
        use std::time::Instant;

        let mut fixture = fixture([0.0; 3]);
        let mut system = AttachmentSystem::default();
        let mut emit = CommandQueue::new();
        assert!(system.try_mount_from_hit(
            &mut fixture.world,
            fixture.pointer,
            fixture.car,
            &mut emit
        ));
        let mut rx = RxWorld::default();
        emit.drain_into_rx(&mut rx);
        // No invalid relationships or emitted signals in this steady workload.
        let start = Instant::now();
        for _ in 0..200_000 {
            system.tick(black_box(&mut fixture.world), black_box(&mut emit));
        }
        println!(
            "active_mount_ticks_200000_us={}",
            start.elapsed().as_micros()
        );

        let mut world = World::default();
        let parents: Vec<_> = (0..100)
            .map(|_| world.add_component(TransformComponent::new()))
            .collect();
        let children: Vec<_> = (0..10_000)
            .map(|_| world.add_component(TransformComponent::new()))
            .collect();
        for (index, &child) in children.iter().enumerate() {
            world.add_child(parents[index / 100], child).unwrap();
        }
        let start = Instant::now();
        for index in 0..200_000 {
            let child = children[index % children.len()];
            world.detach_from_parent(child);
            world
                .add_child(parents[(index % children.len()) / 100], child)
                .unwrap();
            black_box(world.parent_of(child));
        }
        println!(
            "tree_detach_attach_200000_us={}",
            start.elapsed().as_micros()
        );
        println!(
            "component_node_bytes={}",
            std::mem::size_of::<crate::engine::ecs::component::ComponentNode>()
        );
        println!("active_mount_bytes={}", std::mem::size_of::<ActiveMount>());
    }

    #[test]
    fn grip_mounts_the_sibling_seat_whose_entry_zone_holds_the_rider() {
        // The fixture's own seat takes riders within 2 of the car's origin.
        // A second seat on the same car takes riders near x = 6.
        let mut fixture = fixture([6.0, 0.0, 0.0]);
        let world = &mut fixture.world;
        let frame = transform(world, [6.0, 0.0, 0.0]);
        world.add_child(fixture.car, frame).unwrap();
        let zone = world.add_component(ZoneComponent::sphere(2.0));
        world.add_child(frame, zone).unwrap();
        let mount_anchor = transform(world, [12.0, 0.0, 0.0]);
        world.add_child(fixture.car, mount_anchor).unwrap();
        let dismount_anchor = transform(world, [8.5, 0.0, 0.0]);
        world.add_child(fixture.car, dismount_anchor).unwrap();
        let passenger = world.add_component(
            MountableComponent::new()
                .entry_zone(guid_ref(world, zone))
                .mount_anchor(guid_ref(world, mount_anchor))
                .dismount_anchor(guid_ref(world, dismount_anchor)),
        );
        world.add_child(fixture.car, passenger).unwrap();
        let mut system = AttachmentSystem::default();
        let mut emit = CommandQueue::new();
        assert!(system.try_mount_from_hit(
            &mut fixture.world,
            fixture.pointer,
            fixture.car,
            &mut emit
        ));
        assert_eq!(
            system.rider_by_mountable.get(&passenger),
            Some(&fixture.rider)
        );
        assert!(!system.rider_by_mountable.contains_key(&fixture.mountable));
    }

    #[test]
    fn a_grabbable_part_of_a_mountable_owns_the_grip() {
        use crate::engine::ecs::component::GrabbableComponent;
        // A door on the car: the rider stands in the seat's entry zone, but
        // gripping the door grabs it instead of mounting.
        let mut fixture = fixture([0.0; 3]);
        let world = &mut fixture.world;
        let door = transform(world, [1.0, 0.0, 0.0]);
        world.add_child(fixture.car, door).unwrap();
        let grabbable = world.add_component(GrabbableComponent::default());
        world.add_child(door, grabbable).unwrap();
        let mut system = AttachmentSystem::default();
        let mut emit = CommandQueue::new();
        assert!(!system.try_mount_from_hit(&mut fixture.world, fixture.pointer, door, &mut emit));
        assert!(system.try_mount_from_hit(
            &mut fixture.world,
            fixture.pointer,
            fixture.car,
            &mut emit
        ));
    }

    #[test]
    fn rider_standing_in_an_auto_mount_zone_mounts_without_a_grip() {
        // The fixture's entry zone reaches 2 from the car; the floor zone 1.
        for (rider_x, mounts) in [(0.5, true), (1.5, false)] {
            let mut fixture = fixture([rider_x, 0.0, 0.0]);
            let world = &mut fixture.world;
            let floor = world.add_component(ZoneComponent::sphere(1.0));
            world.add_child(fixture.car, floor).unwrap();
            let floor_ref = guid_ref(world, floor);
            let seat = world
                .get_component_by_id_as_mut::<MountableComponent>(fixture.mountable)
                .unwrap();
            seat.auto_mount_zone = Some(floor_ref);
            let mut system = AttachmentSystem::default();
            let mut emit = CommandQueue::new();
            system.register(&mut fixture.world, fixture.mountable, &mut emit);
            system.register_rider(fixture.rider);
            system.tick(&mut fixture.world, &mut emit);
            assert_eq!(
                system.rider_by_mountable.get(&fixture.mountable).copied(),
                mounts.then_some(fixture.rider),
                "rider at x = {rider_x}"
            );
            // A mounted rider is not mounted again on later frames.
            system.tick(&mut fixture.world, &mut emit);
            assert_eq!(system.by_rider.len(), usize::from(mounts));
        }
    }

    #[test]
    fn failed_mount_preserves_original_attachment_and_leaves_no_helpers() {
        let mut fixture = fixture([0.0; 3]);
        let original = transform(&mut fixture.world, [0.0; 3]);
        fixture.world.add_child(original, fixture.root).unwrap();
        let original_attachment = fixture.world.attachment_of(fixture.root);
        let target = resolve_required(
            &fixture.world,
            fixture.mountable,
            fixture
                .world
                .get_component_by_id_as::<MountableComponent>(fixture.mountable)
                .unwrap()
                .mount_anchor
                .as_ref(),
        )
        .unwrap();
        fixture
            .world
            .get_component_by_id_as_mut::<TransformComponent>(target)
            .unwrap()
            .transform
            .set_matrix_world([[0.0; 4]; 4]);
        let baseline = fixture.world.component_count();
        let mut system = AttachmentSystem::default();
        let mut emit = CommandQueue::new();
        assert!(!system.try_mount_from_hit(
            &mut fixture.world,
            fixture.pointer,
            fixture.car,
            &mut emit
        ));
        assert_eq!(
            fixture.world.attachment_of(fixture.root),
            original_attachment
        );
        assert_eq!(fixture.world.component_count(), baseline);
        assert!(system.by_rider.is_empty());
        assert!(
            fixture
                .world
                .get_component_by_id_as::<InputXRGamepadComponent>(fixture.input)
                .unwrap()
                .locomotion
        );
        assert_eq!(lifecycle_counts(&mut emit), (0, 0));
    }

    #[test]
    fn external_detach_or_reparent_wins_over_managed_restoration() {
        for reparent in [false, true] {
            let mut fixture = fixture([0.0; 3]);
            let original = transform(&mut fixture.world, [0.0; 3]);
            let replacement = transform(&mut fixture.world, [0.0; 3]);
            fixture.world.add_child(original, fixture.root).unwrap();
            let baseline = fixture.world.component_count();
            let mut system = AttachmentSystem::default();
            let mut emit = CommandQueue::new();
            assert!(system.try_mount_from_hit(
                &mut fixture.world,
                fixture.pointer,
                fixture.car,
                &mut emit
            ));
            let relationship = system
                .mounted_relationship(&fixture.world, fixture.rider)
                .unwrap();
            assert_eq!(relationship.rider, fixture.rider);
            assert_eq!(relationship.mountable, fixture.mountable);
            assert_eq!(relationship.movement_root, fixture.root);
            assert_eq!(relationship.rider_anchor, fixture.anchor);
            assert_eq!(relationship.attachment.child(), fixture.root);
            let helper = relationship.attachment.parent();
            let chosen_parent = reparent.then_some(replacement);
            fixture
                .world
                .set_parent(fixture.root, chosen_parent)
                .unwrap();
            let chosen_attachment = fixture.world.attachment_of(fixture.root);
            assert!(
                system
                    .mounted_relationship(&fixture.world, fixture.rider)
                    .is_none()
            );
            assert!(!system.is_movement_root_mounted(&fixture.world, fixture.root));
            system.tick(&mut fixture.world, &mut emit);
            system.tick(&mut fixture.world, &mut emit);
            assert_eq!(fixture.world.parent_of(fixture.root), chosen_parent);
            assert_eq!(fixture.world.attachment_of(fixture.root), chosen_attachment);
            assert!(fixture.world.get_component_record(helper).is_none());
            assert_eq!(fixture.world.component_count(), baseline);
            assert!(
                fixture
                    .world
                    .get_component_by_id_as::<InputXRGamepadComponent>(fixture.input)
                    .unwrap()
                    .locomotion
            );
            assert!(system.by_rider.is_empty());
            assert!(system.rider_by_mountable.is_empty());
            assert!(system.rider_by_root.is_empty());
            assert_eq!(lifecycle_counts(&mut emit), (1, 1));
        }
    }

    #[test]
    fn replacement_edge_under_the_same_helper_is_not_owned_or_deleted() {
        let mut fixture = fixture([0.0; 3]);
        let mut system = AttachmentSystem::default();
        let mut emit = CommandQueue::new();
        assert!(system.try_mount_from_hit(
            &mut fixture.world,
            fixture.pointer,
            fixture.car,
            &mut emit
        ));
        let old = system
            .mounted_relationship(&fixture.world, fixture.rider)
            .unwrap()
            .attachment;
        fixture.world.detach_from_parent(fixture.root);
        fixture.world.add_child(old.parent(), fixture.root).unwrap();
        let replacement = fixture.world.attachment_of(fixture.root).unwrap();
        assert_ne!(old, replacement);
        system.tick(&mut fixture.world, &mut emit);
        assert_eq!(fixture.world.attachment_of(fixture.root), Some(replacement));
        assert!(fixture.world.get_component_record(fixture.anchor).is_some());
        assert!(
            system
                .mounted_relationship(&fixture.world, fixture.rider)
                .is_none()
        );
        assert_eq!(lifecycle_counts(&mut emit), (1, 1));
    }

    #[test]
    fn endpoint_removal_unwinds_once_and_preserves_surviving_roots() {
        for endpoint in [
            "rider",
            "mountable",
            "anchor",
            "target",
            "dismount",
            "root",
            "helper",
        ] {
            let mut fixture = fixture([0.0; 3]);
            let original = transform(&mut fixture.world, [0.0; 3]);
            fixture.world.add_child(original, fixture.root).unwrap();
            let mut system = AttachmentSystem::default();
            let mut emit = CommandQueue::new();
            assert!(system.try_mount_from_hit(
                &mut fixture.world,
                fixture.pointer,
                fixture.car,
                &mut emit
            ));
            let relation = system
                .mounted_relationship(&fixture.world, fixture.rider)
                .unwrap();
            let helper = relation.attachment.parent();
            let removed = match endpoint {
                "rider" => fixture.rider,
                "mountable" => fixture.mountable,
                "anchor" => fixture.anchor,
                "target" => relation.mount_anchor,
                "dismount" => system.by_rider[&fixture.rider].dismount_anchor,
                "root" => fixture.root,
                "helper" => helper,
                _ => unreachable!(),
            };
            fixture.world.remove_component_subtree(removed).unwrap();
            system.tick(&mut fixture.world, &mut emit);
            system.tick(&mut fixture.world, &mut emit);
            if fixture.world.get_component_record(fixture.root).is_some() {
                assert_eq!(
                    fixture.world.parent_of(fixture.root),
                    Some(original),
                    "{endpoint}"
                );
            }
            assert!(
                fixture.world.get_component_record(helper).is_none(),
                "{endpoint}"
            );
            assert!(system.by_rider.is_empty());
            assert!(system.rider_by_mountable.is_empty());
            assert!(system.rider_by_root.is_empty());
            if let Some(input) = fixture
                .world
                .get_component_by_id_as::<InputXRGamepadComponent>(fixture.input)
            {
                assert!(input.locomotion);
            }
            assert_eq!(lifecycle_counts(&mut emit), (1, 1), "{endpoint}");
        }
    }

    #[test]
    fn repeated_mount_cycles_leave_no_helpers_or_occupancy() {
        let mut fixture = fixture([0.0; 3]);
        let mut system = AttachmentSystem::default();
        let mut emit = CommandQueue::new();
        let baseline = fixture.world.component_count();
        for _ in 0..100 {
            // Simulate returning to the eligible zone between cycles.
            fixture
                .world
                .get_component_by_id_as_mut::<TransformComponent>(fixture.anchor)
                .unwrap()
                .transform
                .set_matrix_world(TransformTrs::IDENTITY.to_matrix().unwrap());
            assert!(system.try_mount_from_hit(
                &mut fixture.world,
                fixture.pointer,
                fixture.car,
                &mut emit
            ));
            assert_eq!(fixture.world.component_count(), baseline + 2);
            assert!(system.dismount(&mut fixture.world, fixture.rider, &mut emit, true));
            assert_eq!(fixture.world.component_count(), baseline);
            assert_eq!(fixture.world.parent_of(fixture.root), None);
            assert!(system.by_rider.is_empty());
            assert!(system.rider_by_mountable.is_empty());
            assert!(system.rider_by_root.is_empty());
        }
        assert_eq!(lifecycle_counts(&mut emit), (100, 100));
    }

    #[test]
    fn mount_suspends_movement_velocity_and_restores_it_without_stale_speed() {
        use crate::engine::ecs::component::VelocityComponent;
        for enabled in [true, false] {
            let mut fixture = fixture([0.0, 0.0, 0.0]);
            let mut velocity = VelocityComponent::new();
            velocity.enabled = enabled;
            velocity.set_linear_local([0.0, -8.0, 0.0]).unwrap();
            let owner = fixture.world.add_component(velocity);
            fixture.world.set_parent(fixture.root, Some(owner)).unwrap();
            let mut system = AttachmentSystem::default();
            let mut emit = CommandQueue::new();
            assert!(system.try_mount_from_hit(
                &mut fixture.world,
                fixture.pointer,
                fixture.car,
                &mut emit
            ));
            assert!(system.is_movement_root_mounted(&fixture.world, fixture.root));
            let v = fixture
                .world
                .get_component_by_id_as::<VelocityComponent>(owner)
                .unwrap();
            assert!(!v.enabled);
            assert_eq!(v.linear_local_mps, [0.0; 3]);
            assert!(system.dismount(&mut fixture.world, fixture.rider, &mut emit, true));
            let v = fixture
                .world
                .get_component_by_id_as::<VelocityComponent>(owner)
                .unwrap();
            assert_eq!(v.enabled, enabled);
            assert_eq!(v.linear_local_mps, [0.0; 3]);
            assert!(!v.grounded);
            assert_eq!(fixture.world.parent_of(fixture.root), Some(owner));
            assert!(!system.is_movement_root_mounted(&fixture.world, fixture.root));
        }
    }

    #[test]
    fn mount_then_grip_anywhere_dismounts_and_leaves_input_alone() {
        let mut fixture = fixture([0.0, 0.0, 0.0]);
        let mut system = AttachmentSystem::default();
        let mut emit = CommandQueue::new();

        assert!(system.try_mount_from_hit(
            &mut fixture.world,
            fixture.pointer,
            fixture.car,
            &mut emit,
        ));
        let mut rx = RxWorld::default();
        emit.drain_into_rx(&mut rx);
        assert!(rx.drain_ready_events().iter().any(|signal| matches!(
            signal.event,
            Some(EventSignal::MountStarted { rider, mountable })
                if rider == fixture.rider && mountable == fixture.mountable
        )));
        // Walking is the vehicle script's decision, not the attachment's.
        assert!(
            fixture
                .world
                .get_component_by_id_as::<InputXRGamepadComponent>(fixture.input)
                .unwrap()
                .locomotion
        );
        let runtime_parent = fixture.world.parent_of(fixture.root).unwrap();
        assert!(
            fixture
                .world
                .get_component_by_id_as::<TransformOperatorComponent>(runtime_parent)
                .and_then(|operator| operator.parent_settings())
                .is_some()
        );
        assert!(!is_descendant_or_self(
            &fixture.world,
            fixture.car,
            fixture.root
        ));

        // Transform propagation would update descendants before the next real
        // input frame. Mirror that one cached result in this focused test.
        let root_world = TransformSystem::world_model(&fixture.world, fixture.root).unwrap();
        let anchor_local = fixture
            .world
            .get_component_by_id_as::<TransformComponent>(fixture.anchor)
            .unwrap()
            .transform
            .model;
        fixture
            .world
            .get_component_by_id_as_mut::<TransformComponent>(fixture.anchor)
            .unwrap()
            .transform
            .set_matrix_world(mat4_mul(root_world, anchor_local));

        system.begin_frame();
        assert!(system.try_dismount_for_pointer(&mut fixture.world, fixture.pointer, &mut emit,));
        emit.drain_into_rx(&mut rx);
        assert!(rx.drain_ready_events().iter().any(|signal| matches!(
            signal.event,
            Some(EventSignal::MountEnded { rider, mountable })
                if rider == fixture.rider && mountable == fixture.mountable
        )));
        assert_eq!(fixture.world.parent_of(fixture.root), None);
        assert_eq!(
            TransformSystem::world_position(&fixture.world, fixture.root),
            Some([3.0, 0.0, 0.0])
        );
        assert!(
            fixture
                .world
                .get_component_by_id_as::<InputXRGamepadComponent>(fixture.input)
                .unwrap()
                .locomotion
        );
        assert!(!system.by_rider.contains_key(&fixture.rider));
        assert!(!system.rider_by_mountable.contains_key(&fixture.mountable));
    }

    #[test]
    fn right_grip_is_reserved_while_left_grip_dismounts() {
        let mut fixture = fixture([0.0, 0.0, 0.0]);
        let mut system = AttachmentSystem::default();
        let mut emit = CommandQueue::new();

        assert!(system.try_mount_from_hit(
            &mut fixture.world,
            fixture.pointer,
            fixture.car,
            &mut emit,
        ));
        system.begin_frame();

        let hand = fixture.world.add_component(XRHandComponent::new(
            true,
            ControllerHand::Right,
            ControllerPoseKind::GripAim,
        ));
        fixture
            .world
            .set_parent(fixture.pointer, Some(hand))
            .unwrap();
        fixture.world.add_child(fixture.anchor, hand).unwrap();
        assert!(!system.try_dismount_for_pointer(&mut fixture.world, fixture.pointer, &mut emit,));
        assert!(system.by_rider.contains_key(&fixture.rider));

        fixture
            .world
            .get_component_by_id_as_mut::<XRHandComponent>(hand)
            .unwrap()
            .hand = ControllerHand::Left;
        assert!(system.try_dismount_for_pointer(&mut fixture.world, fixture.pointer, &mut emit,));
    }

    #[test]
    fn horizontal_alignment_does_not_bake_tracked_pitch_or_roll_into_root() {
        let mut world = World::default();
        let root = world.add_component(TransformComponent::new());
        let anchor = world.add_component(TransformComponent::new());
        world.add_child(root, anchor).unwrap();

        let root_world = TransformTrs::new(
            [1.0, 0.0, 2.0],
            crate::utils::math::quat_from_axis_angle([1.0, 0.0, 0.0], 0.55),
            [1.0, 1.0, 1.0],
        )
        .to_matrix()
        .unwrap();
        let anchor_local = TransformTrs::new(
            [0.2, 1.65, 0.1],
            crate::utils::math::quat_from_axis_angle([0.0, 0.0, 1.0], -0.35),
            [1.0, 1.0, 1.0],
        )
        .to_matrix()
        .unwrap();
        world
            .get_component_by_id_as_mut::<TransformComponent>(root)
            .unwrap()
            .transform
            .set_matrix_world(root_world);
        world
            .get_component_by_id_as_mut::<TransformComponent>(anchor)
            .unwrap()
            .transform
            .set_matrix_world(mat4_mul(root_world, anchor_local));

        let target_world = TransformTrs::new(
            [8.0, 3.0, -4.0],
            crate::utils::math::quat_mul(
                crate::utils::math::quat_rotation_y(0.8),
                crate::utils::math::quat_from_axis_angle([1.0, 0.0, 0.0], -0.4),
            ),
            [1.0, 1.0, 1.0],
        )
        .to_matrix()
        .unwrap();
        let aligned =
            horizontal_anchor_alignment(&world, root, anchor, target_world, target_world).unwrap();
        let aligned_trs = TransformTrs::from_matrix(aligned).unwrap();

        assert!(aligned_trs.rotation_quat_xyzw[0].abs() < 1e-6);
        assert!(aligned_trs.rotation_quat_xyzw[2].abs() < 1e-6);
        let aligned_anchor = mat4_mul(aligned, anchor_local);
        for axis in 0..3 {
            assert!((aligned_anchor[3][axis] - target_world[3][axis]).abs() < 1e-5);
        }
    }

    #[test]
    fn mount_rejects_rider_outside_entry_zone() {
        let mut fixture = fixture([3.0, 0.0, 0.0]);
        let mut system = AttachmentSystem::default();
        let mut emit = CommandQueue::new();

        assert!(!system.try_mount_from_hit(
            &mut fixture.world,
            fixture.pointer,
            fixture.car,
            &mut emit,
        ));
        assert!(
            fixture
                .world
                .get_component_by_id_as::<InputXRGamepadComponent>(fixture.input)
                .unwrap()
                .locomotion
        );
        assert_eq!(fixture.world.parent_of(fixture.root), None);
    }

    #[test]
    fn desktop_mount_leaves_input_to_the_vehicle_script() {
        let mut fixture = fixture([0.0, 0.0, 0.0]);
        let desktop_input = fixture.world.add_component(InputComponent::new());
        fixture
            .world
            .add_child(fixture.root, desktop_input)
            .unwrap();
        let desktop_input_ref = guid_ref(&fixture.world, desktop_input);
        fixture
            .world
            .get_component_by_id_as_mut::<RiderComponent>(fixture.rider)
            .unwrap()
            .input = Some(desktop_input_ref);

        let mut system = AttachmentSystem::default();
        let mut emit = CommandQueue::new();
        assert!(system.try_mount_from_hit(
            &mut fixture.world,
            fixture.pointer,
            fixture.car,
            &mut emit,
        ));
        let mounted_input = fixture
            .world
            .get_component_by_id_as::<InputComponent>(desktop_input)
            .unwrap();
        assert!(mounted_input.enabled);
        assert!(mounted_input.translation_enabled);
        assert!(mounted_input.rotation_enabled);

        system.begin_frame();
        assert!(system.try_dismount_for_pointer(&mut fixture.world, fixture.pointer, &mut emit,));
        let restored_input = fixture
            .world
            .get_component_by_id_as::<InputComponent>(desktop_input)
            .unwrap();
        assert!(restored_input.translation_enabled);
    }

    #[test]
    fn rider_without_an_input_mounts_and_dismounts() {
        let mut fixture = fixture([0.0, 0.0, 0.0]);
        fixture
            .world
            .get_component_by_id_as_mut::<RiderComponent>(fixture.rider)
            .unwrap()
            .input = None;
        fixture
            .world
            .remove_component_subtree(fixture.input)
            .unwrap();
        let mut system = AttachmentSystem::default();
        let mut emit = CommandQueue::new();
        assert!(system.try_mount_from_hit(
            &mut fixture.world,
            fixture.pointer,
            fixture.car,
            &mut emit,
        ));
        system.tick(&mut fixture.world, &mut emit);
        assert!(
            system
                .mounted_relationship(&fixture.world, fixture.rider)
                .is_some(),
            "a missing input no longer invalidates the mount"
        );
        system.begin_frame();
        assert!(system.try_dismount_for_pointer(&mut fixture.world, fixture.pointer, &mut emit,));
        assert_eq!(lifecycle_counts(&mut emit), (1, 1));
    }

    #[test]
    fn mountable_registration_adds_a_runtime_raycast_marker() {
        let mut fixture = fixture([0.0, 0.0, 0.0]);
        let mut system = AttachmentSystem::default();
        let mut emit = CommandQueue::new();

        system.register(&mut fixture.world, fixture.mountable, &mut emit);

        let marker = fixture
            .world
            .children_of(fixture.car)
            .iter()
            .copied()
            .find(|id| {
                fixture
                    .world
                    .get_component_by_id_as::<RaycastableComponent>(*id)
                    .is_some()
            })
            .expect("generated raycastable");
        assert!(fixture.world.children_of(marker).iter().any(|id| {
            fixture
                .world
                .get_component_by_id_as::<SerializeComponent>(*id)
                .is_some_and(|serialize| !serialize.enabled)
        }));
    }
}
