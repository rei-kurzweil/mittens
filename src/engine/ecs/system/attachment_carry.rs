//! Carry: riders standing on a moving deck (a truck bed, a mech's floor or
//! wings) follow it. A carry is not a seat: nothing is re-parented, walking,
//! velocity and gravity stay the rider's own, and any number of riders can be
//! aboard. Each fixed step, after velocities integrate and before contacts,
//! a carried root moves with its deck's frame: the point it stands on and the
//! deck's full rotation, so a rider pitches and rolls with a tilting deck and
//! keeps its place on it. Its velocity turns with the deck, so walking stays
//! deck-relative and the vehicle's own
//! acceleration, braking and turning never jostle it. In effect the rider's
//! velocity is parented to the deck's: boarding subtracts the deck's velocity
//! at the rider's position (its linear velocity plus its turning, w x r) and
//! stepping off adds it back, as re-parenting a transform converts between
//! local and world.
use super::*;
use crate::engine::ecs::component::{MotionBlendComponent, MotionSpace, VelocityComponent};
use crate::engine::ecs::component::mountable::CarrierMotion;
use crate::engine::ecs::system::static_contact_system::world_to_local;
use crate::utils::math::{mat4_mul_vec4, quat_mul, vec3_add, vec3_cross};

type Frame = [[f32; 4]; 4];

#[derive(Debug, Clone, Copy)]
pub(crate) struct ActiveCarry {
    mountable: ComponentId,
    root: ComponentId,
}

impl ActiveCarry {
    pub(super) fn mountable(&self) -> ComponentId {
        self.mountable
    }
}

/// A carried root whose deck takes `air` (0 to 1) of its air along, and the
/// deck's frame (see `AttachmentSystem::air_frames`).
#[derive(Debug, Clone, Copy)]
pub(crate) struct AirFrame {
    pub root: ComponentId,
    pub frame: ComponentId,
    pub air: f32,
}

/// A collision change for the contact system: while carried, a root's movers
/// query the deck's CollisionContext, and the vehicle's own movers ignore the
/// rider. `None`s undo both when the carry ends.
#[derive(Debug, Clone, Copy)]
pub(crate) struct CarryContact {
    pub root: ComponentId,
    pub context: Option<ComponentId>,
    pub vehicle: Option<ComponentId>,
}

/// One fixed step of a carry mountable's deck frame: its `mount_anchor` when
/// set (a tilting chassis), else the transform it sits on. `vehicle` is that
/// transform, whose own movers ignore the riders.
#[derive(Debug, Clone, Copy)]
struct DeckMotion {
    vehicle: ComponentId,
    frame: ComponentId,
    now: Frame,
    previous: Frame,
}

impl DeckMotion {
    /// World velocity, over the last step, of the deck point at `point`:
    /// the deck's linear velocity plus its turning there.
    fn velocity_at(&self, world: &World, point: [f32; 3], step_sec: f32) -> [f32; 3] {
        blended_velocity(world, self.vehicle, point)
            .unwrap_or_else(|| frame_velocity(self.previous, self.now, point, step_sec))
    }
}

fn frame_velocity(previous: Frame, now: Frame, point: [f32; 3], step_sec: f32) -> [f32; 3] {
    let Some(inverse) = mat4_inverse(previous) else {
        return [0.0; 3];
    };
    let step = mat4_mul(now, inverse);
    let moved = mat4_mul_vec4(step, [point[0], point[1], point[2], 1.0]);
    std::array::from_fn(|i| (moved[i] - point[i]) / step_sec)
}

/// The enabled world-space `MotionBlend` moving `vehicle` (one a peer drives).
fn vehicle_blend(world: &World, vehicle: ComponentId) -> Option<&MotionBlendComponent> {
    world
        .children_of(vehicle)
        .iter()
        .filter_map(|&child| world.get_component_by_id_as::<MotionBlendComponent>(child))
        .find(|blend| blend.enabled && blend.space == MotionSpace::World)
}

/// World velocity at `point` of a vehicle a blend moves: its driver's own,
/// as sent. A blend moves it once a frame, not once a step, so a step's
/// difference would be a whole frame's motion or none. `None` without one.
fn blended_velocity(world: &World, vehicle: ComponentId, point: [f32; 3]) -> Option<[f32; 3]> {
    let blend = vehicle_blend(world, vehicle)?;
    let Some(state) = blend
        .state
        .as_ref()
        .filter(|state| state.since < blend.settle + blend.over)
    else {
        return Some([0.0; 3]);
    };
    let arm: [f32; 3] = std::array::from_fn(|i| point[i] - state.shown_translation[i]);
    Some(vec3_add(
        state.follow_linear,
        vec3_cross(state.follow_angular, arm),
    ))
}

/// Faster than this over one step, a carrier was moved, not driven.
const TELEPORT_MPS: f32 = 200.0;

/// What `node` rides on: the nearest ancestor (or itself) that is a carried
/// rider's movement root, or the vehicle or mount frame of an occupied seat
/// or a carry deck. None on the ground.
pub(crate) fn carrier_of(world: &World, node: ComponentId) -> Option<CarrierMotion> {
    let motions: Vec<(ComponentId, CarrierMotion)> = world
        .ids_of::<MountableComponent>()
        .filter_map(|id| {
            let motion = world.get_component_by_id_as::<MountableComponent>(id)?.motion?;
            Some((id, motion))
        })
        .collect();
    if motions.is_empty() {
        return None;
    }
    let carried: Vec<(ComponentId, ComponentId)> = world
        .ids_of::<RiderComponent>()
        .filter_map(|id| world.get_component_by_id_as::<RiderComponent>(id)?.carried_by)
        .collect();
    let mut cursor = Some(node);
    while let Some(id) = cursor {
        let deck = carried.iter().find(|(root, _)| *root == id).map(|&(_, deck)| deck);
        let found = motions.iter().find(|(mountable, motion)| {
            Some(*mountable) == deck || motion.frame == id || motion.vehicle == id
        });
        if let Some(&(_, motion)) = found {
            return Some(motion);
        }
        cursor = world.parent_of(id);
    }
    None
}

/// World velocity (m/s) that `node` has from what carries it, turning
/// included; zero on the ground. Its own motion on the carrier (walking, a
/// swinging hand) is left out.
pub(crate) fn carrier_velocity(world: &World, node: ComponentId) -> [f32; 3] {
    let Some(motion) = carrier_of(world, node) else {
        return [0.0; 3];
    };
    let Some(point) = TransformSystem::world_position(world, node) else {
        return [0.0; 3];
    };
    let velocity = blended_velocity(world, motion.vehicle, point)
        .unwrap_or_else(|| frame_velocity(motion.previous, motion.now, point, motion.step_sec));
    let speed = velocity.iter().map(|v| v * v).sum::<f32>().sqrt();
    if speed.is_finite() && speed < TELEPORT_MPS {
        velocity
    } else {
        [0.0; 3]
    }
}

/// The seat a mounted movement root sits on.
pub(crate) fn rider_seat(world: &World, root: ComponentId) -> Option<ComponentId> {
    world.ids_of::<RiderComponent>().find_map(|rider| {
        let (seated, seat) = world.get_component_by_id_as::<RiderComponent>(rider)?.seat?;
        (seated == root).then_some(seat)
    })
}

/// How far above and ahead of its seat a mounted movement root sits, in metres.
pub(crate) fn rider_seat_offset(world: &World, root: ComponentId) -> [f32; 2] {
    world
        .ids_of::<RiderComponent>()
        .filter_map(|rider| world.get_component_by_id_as::<RiderComponent>(rider))
        .find(|rider| rider.seat.is_some_and(|(seated, _)| seated == root))
        .map_or([0.0; 2], |rider| [rider.seat_lift, rider.seat_forward])
}

/// The vehicle a `Mountable.shared` id names here, if it's in the scene.
pub(crate) fn shared_carrier_named(world: &World, shared_id: &str) -> Option<ComponentId> {
    world
        .ids_of::<MountableComponent>()
        .find(|&id| {
            world
                .get_component_by_id_as::<MountableComponent>(id)
                .is_some_and(|mountable| mountable.shared_id.as_deref() == Some(shared_id))
        })
        .and_then(|id| world.parent_of(id))
        .filter(|&id| world.get_component_by_id_as::<TransformComponent>(id).is_some())
}

/// The seat transform named `seat` on the vehicle a shared id names. `current`
/// is returned while it's still that seat, which saves searching the vehicle.
pub(crate) fn shared_seat_named(
    world: &World,
    shared_id: &str,
    seat: &str,
    current: Option<ComponentId>,
) -> Option<ComponentId> {
    let vehicle = shared_carrier_named(world, shared_id)?;
    let is_seat = |id: ComponentId| {
        world.component_label(id) == Some(seat)
            && world.get_component_by_id_as::<TransformComponent>(id).is_some()
    };
    if let Some(id) = current
        && is_seat(id)
        && is_descendant_or_self(world, vehicle, id)
    {
        return Some(id);
    }
    let mut pending = vec![vehicle];
    while let Some(id) = pending.pop() {
        if is_seat(id) {
            return Some(id);
        }
        pending.extend(world.children_of(id).iter().copied());
    }
    None
}

/// The nearest vehicle with a shared id that `node` rides, seated, carried on
/// a deck or attached under it, and that id. Seats and turrets on a vehicle
/// need no id of their own.
pub(crate) fn shared_carrier_of(world: &World, node: ComponentId) -> Option<(ComponentId, &str)> {
    // Bounded: seats and carries lead out of the tree's own order.
    const MAX_HOPS: usize = 256;
    let mut cursor = Some(node);
    for _ in 0..MAX_HOPS {
        let id = cursor?;
        if world.get_component_by_id_as::<TransformComponent>(id).is_some() {
            let shared_id = world.children_of(id).iter().find_map(|&child| {
                world
                    .get_component_by_id_as::<MountableComponent>(child)?
                    .shared_id
                    .as_deref()
            });
            if let Some(shared_id) = shared_id {
                return Some((id, shared_id));
            }
        }
        let deck = world.ids_of::<RiderComponent>().find_map(|rider| {
            let (root, deck) = world
                .get_component_by_id_as::<RiderComponent>(rider)?
                .carried_by?;
            (root == id).then_some(deck)
        });
        // A seated root hangs under a transform-parent operator that follows
        // the seat.
        let seat = world
            .get_component_by_id_as::<TransformOperatorComponent>(id)
            .and_then(|operator| operator.parent_settings())
            .and_then(|settings| settings.resolve_target_component(world));
        cursor = match (deck, seat) {
            (Some(deck), _) => world.parent_of(deck),
            (None, Some(seat)) => Some(seat),
            (None, None) => world.parent_of(id),
        };
    }
    None
}

impl AttachmentSystem {
    pub(crate) fn take_carry_contacts(&mut self) -> Vec<CarryContact> {
        std::mem::take(&mut self.carry_contacts)
    }

    /// Each carried root on a deck, or seated one, that takes some air along
    /// (`Mountable.air`): the root, the deck's frame and the amount. Secondary
    /// motion under the root follows that frame by the amount.
    pub(crate) fn air_frames(&self, world: &World) -> Vec<AirFrame> {
        let standing = self.carries.values().map(|carry| (carry.root, carry.mountable));
        let seated = self
            .by_rider
            .values()
            .map(|edge| (edge.attachment.child(), edge.mountable));
        standing
            .chain(seated)
            .filter_map(|(root, mountable)| {
                let air = world
                    .get_component_by_id_as::<MountableComponent>(mountable)?
                    .air;
                if air <= 0.0 {
                    return None;
                }
                let (_, frame) = deck_frame(world, mountable)?;
                Some(AirFrame { root, frame, air })
            })
            .collect()
    }

    pub(crate) fn is_carried(&self, rider: ComponentId) -> bool {
        self.carries.contains_key(&rider)
    }

    /// Blends move their vehicles after the fixed steps: take their carried
    /// riders along in the same frame, or a rider trails the deck by a frame
    /// that is never quite as long as the last. Returns the roots it moved.
    pub(crate) fn follow_blended_decks(&mut self, world: &mut World) -> Vec<ComponentId> {
        let mut changed = Vec::new();
        if self.carries.is_empty() {
            return changed;
        }
        let mut moved = Vec::new();
        for carry in self.carries.values() {
            let Some((vehicle, frame)) = deck_frame(world, carry.mountable) else {
                continue;
            };
            if vehicle_blend(world, vehicle).is_none() {
                continue;
            }
            let (Some(now), Some(&previous)) = (
                TransformSystem::world_model(world, frame),
                self.carrier_frames.get(&carry.mountable),
            ) else {
                continue;
            };
            if now == previous {
                continue;
            }
            let deck = DeckMotion {
                vehicle,
                frame,
                now,
                previous,
            };
            if follow_deck(world, carry.root, deck).is_some() {
                changed.push(carry.root);
            }
            moved.push((carry.mountable, now));
        }
        self.carrier_frames.extend(moved);
        changed
    }

    /// Move carried riders with their decks, start carries for riders whose
    /// movement root entered a deck's boarding zone, and end those that left
    /// its entry zone. Returns the roots it moved, for propagation.
    pub(crate) fn step_carries(
        &mut self,
        world: &mut World,
        emit: &mut dyn SignalEmitter,
        step_sec: f32,
    ) -> Vec<ComponentId> {
        let left_seats = std::mem::take(&mut self.left_seats);
        let decks: Vec<ComponentId> = self
            .mountables
            .iter()
            .copied()
            .filter(|&id| {
                world
                    .get_component_by_id_as::<MountableComponent>(id)
                    .is_some_and(|mountable| mountable.enabled && mountable.carry)
            })
            .collect();
        // Occupied seats too: what a rider fires or presses there reads the
        // vehicle's motion (carrier_of).
        let mut tracked = decks.clone();
        for edge in self.by_rider.values() {
            if !tracked.contains(&edge.mountable) {
                tracked.push(edge.mountable);
            }
        }
        if tracked.is_empty() && self.carries.is_empty() && self.carrier_frames.is_empty() {
            return Vec::new();
        }
        let mut motion = HashMap::new();
        for &deck in &tracked {
            let Some((vehicle, frame)) = deck_frame(world, deck) else {
                continue;
            };
            let Some(now) = TransformSystem::world_model(world, frame) else {
                continue;
            };
            let previous = self.carrier_frames.insert(deck, now).unwrap_or(now);
            motion.insert(
                deck,
                DeckMotion {
                    vehicle,
                    frame,
                    now,
                    previous,
                },
            );
        }
        self.carrier_frames.retain(|&deck, _| {
            let kept = motion.contains_key(&deck);
            if !kept
                && let Some(mountable) =
                    world.get_component_by_id_as_mut::<MountableComponent>(deck)
            {
                mountable.motion = None;
            }
            kept
        });
        for (&deck, moved) in &motion {
            if let Some(mountable) = world.get_component_by_id_as_mut::<MountableComponent>(deck) {
                mountable.motion = Some(CarrierMotion {
                    vehicle: moved.vehicle,
                    frame: moved.frame,
                    now: moved.now,
                    previous: moved.previous,
                    step_sec,
                });
            }
        }

        let mut changed = Vec::new();
        let mut riders: Vec<ComponentId> = self.riders.iter().copied().collect();
        riders.sort();
        for rider in riders {
            let root = world
                .get_component_by_id_as::<RiderComponent>(rider)
                .filter(|component| component.enabled)
                .and_then(|component| {
                    resolve_required(world, rider, component.movement_root.as_ref())
                })
                .and_then(|id| nearest_ancestor_transform(world, id));
            let seated = self.by_rider.contains_key(&rider);
            if let Some(carry) = self.carries.get(&rider).copied() {
                let deck = motion
                    .get(&carry.mountable)
                    .copied()
                    .filter(|_| root == Some(carry.root) && !seated);
                let Some(deck) = deck else {
                    self.end_carry(world, rider, carry, None, step_sec, emit);
                    changed.push(carry.root);
                    continue;
                };
                let Some(position) = follow_deck(world, carry.root, deck) else {
                    self.end_carry(world, rider, carry, None, step_sec, emit);
                    changed.push(carry.root);
                    continue;
                };
                changed.push(carry.root);
                if deck_zone_holds(world, carry.mountable, false, position) {
                    continue;
                }
                self.end_carry(world, rider, carry, Some((deck, position)), step_sec, emit);
                // Leaving one deck onto another (walking between coupled
                // cars): board it in this same step, below. A step carried
                // by neither has no floor under it (the decks' floors are in
                // their contexts) and drops the rider toward the gap.
            }
            if seated {
                continue;
            }
            let Some(root) = root else {
                continue;
            };
            let Some(position) = TransformSystem::world_position(world, root) else {
                continue;
            };
            for &deck in &decks {
                let Some(motion) = motion.get(&deck).copied() else {
                    continue;
                };
                if deck_zone_holds(world, deck, true, position) {
                    // Getting up from a seat on this vehicle, the rider is
                    // still on it, not standing still on the ground.
                    let aboard = left_seats
                        .get(&rider)
                        .is_some_and(|&seat| is_descendant_or_self(world, motion.vehicle, seat));
                    self.start_carry(
                        world, rider, deck, root, position, motion, step_sec, aboard, emit,
                    );
                    break;
                }
            }
        }
        changed
    }

    #[allow(clippy::too_many_arguments)]
    fn start_carry(
        &mut self,
        world: &mut World,
        rider: ComponentId,
        mountable: ComponentId,
        root: ComponentId,
        position: [f32; 3],
        deck: DeckMotion,
        step_sec: f32,
        aboard: bool,
        emit: &mut dyn SignalEmitter,
    ) {
        // Keep the rider's motion relative to the deck from here on; one
        // already `aboard` (just out of a seat) has it so.
        if !aboard {
            let deck_velocity = deck.velocity_at(world, position, step_sec);
            add_world_velocity(world, root, deck_velocity.map(|v| -v));
        }
        let context = world
            .get_component_by_id_as::<MountableComponent>(mountable)
            .and_then(|component| component.context.clone())
            .and_then(|source| resolve_required(world, mountable, Some(&source)));
        self.carries.insert(rider, ActiveCarry { mountable, root });
        if let Some(component) = world.get_component_by_id_as_mut::<RiderComponent>(rider) {
            component.carried_by = Some((root, mountable));
        }
        self.carry_contacts.push(CarryContact {
            root,
            context,
            vehicle: Some(deck.vehicle),
        });
        emit.push_event(mountable, EventSignal::MountStarted { rider, mountable });
    }

    fn end_carry(
        &mut self,
        world: &mut World,
        rider: ComponentId,
        carry: ActiveCarry,
        leaving: Option<(DeckMotion, [f32; 3])>,
        step_sec: f32,
        emit: &mut dyn SignalEmitter,
    ) {
        // Stepping off keeps the deck's speed where the rider left it, and
        // levels the rider: heading kept, the deck's pitch and roll dropped.
        if let Some((deck, position)) = leaving {
            let deck_velocity = deck.velocity_at(world, position, step_sec);
            add_world_velocity(world, carry.root, deck_velocity);
        }
        if let Some(transform) =
            world.get_component_by_id_as_mut::<TransformComponent>(carry.root)
        {
            let q = transform.transform.rotation;
            transform.transform.rotation = quat_normalize([0.0, q[1], 0.0, q[3]]);
            transform.transform.recompute_model();
        }
        self.carries.remove(&rider);
        if let Some(component) = world.get_component_by_id_as_mut::<RiderComponent>(rider) {
            component.carried_by = None;
        }
        self.carry_contacts.push(CarryContact {
            root: carry.root,
            context: None,
            vehicle: None,
        });
        emit.push_event(
            carry.mountable,
            EventSignal::MountEnded {
                rider,
                mountable: carry.mountable,
            },
        );
    }
}

/// A carry deck's vehicle (the transform it sits on, whose own movers ignore
/// its riders) and the frame it moves riders with: its `mount_anchor` when
/// set (a tilting chassis), else the vehicle.
fn deck_frame(world: &World, deck: ComponentId) -> Option<(ComponentId, ComponentId)> {
    let vehicle = world
        .parent_of(deck)
        .and_then(|parent| nearest_ancestor_transform(world, parent))?;
    let frame = world
        .get_component_by_id_as::<MountableComponent>(deck)
        .and_then(|mountable| mountable.mount_anchor.clone())
        .and_then(|source| resolve_required(world, deck, Some(&source)))
        .and_then(|id| nearest_ancestor_transform(world, id))
        .unwrap_or(vehicle);
    Some((vehicle, frame))
}

/// Boarding (`auto_mount_zone`) or staying-aboard (`entry_zone`) test.
fn deck_zone_holds(
    world: &World,
    mountable: ComponentId,
    boarding: bool,
    point: [f32; 3],
) -> bool {
    world
        .get_component_by_id_as::<MountableComponent>(mountable)
        .and_then(|component| {
            let zone = if boarding {
                component.auto_mount_zone.as_ref()
            } else {
                component.entry_zone.as_ref()
            };
            resolve_required(world, mountable, zone)
        })
        .is_some_and(|zone| {
            matches!(
                classify_zone_point(world, zone, point),
                Ok(ZoneRelation::Inside | ZoneRelation::Boundary)
            )
        })
}

/// Move a root with its deck's last step (the point it stands on and the
/// deck's full rotation), turn its velocity by the same rotation, and return
/// its new world position. The root's parent frame is treated as unrotated,
/// as a player's locomotion root is.
fn follow_deck(world: &mut World, root: ComponentId, deck: DeckMotion) -> Option<[f32; 3]> {
    let step = mat4_mul(deck.now, mat4_inverse(deck.previous)?);
    let position = TransformSystem::world_position(world, root)?;
    let moved = mat4_mul_vec4(step, [position[0], position[1], position[2], 1.0]);
    let moved = [moved[0], moved[1], moved[2]];
    let turn = quat_normalize(mat_to_quat(step));
    let local = world_to_local(world, root, moved);
    let transform = world.get_component_by_id_as_mut::<TransformComponent>(root)?;
    transform.transform.translation = local;
    transform.transform.rotation = quat_normalize(quat_mul(turn, transform.transform.rotation));
    transform.transform.recompute_model();
    if let Some(owner) = driving_velocity(world, root)
        && let Some(velocity) = world.get_component_by_id_as_mut::<VelocityComponent>(owner)
    {
        let turned = quat_rotate_vec3(turn, velocity.linear_local_mps);
        let _ = velocity.set_linear_local(turned);
    }
    Some(moved)
}

/// The Velocity directly driving `root`, if any (a player's locomotion).
fn driving_velocity(world: &World, root: ComponentId) -> Option<ComponentId> {
    let owner = world.parent_of(root)?;
    world.get_component_by_id_as::<VelocityComponent>(owner)?;
    let driven = crate::engine::ecs::system::VelocitySystem::driven_transform(world, owner).ok();
    (driven == Some(root)).then_some(owner)
}

/// Add a world-space velocity to the root's own Velocity. Its parent frame is
/// treated as unrotated, as a player's locomotion root is.
fn add_world_velocity(world: &mut World, root: ComponentId, delta: [f32; 3]) {
    let Some(owner) = driving_velocity(world, root) else {
        return;
    };
    if let Some(velocity) = world.get_component_by_id_as_mut::<VelocityComponent>(owner) {
        let linear = velocity.linear_local_mps;
        let _ = velocity.set_linear_local(std::array::from_fn(|i| linear[i] + delta[i]));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_carried_riders_gun_has_the_decks_velocity_and_a_teleport_adds_none() {
        let mut world = World::default();
        let at = |x: f32, z: f32| {
            let mut t = TransformComponent::new().with_position(x, 0.0, z);
            t.transform.set_matrix_world(t.transform.model);
            t
        };
        let still = at(0.0, 0.0).transform.model;
        let ahead = at(0.0, 0.2).transform.model;
        let far = at(0.0, 500.0).transform.model;
        let vehicle = world.add_component(at(0.0, 0.2));
        let deck = world.add_component(MountableComponent::new().carry());
        world.add_child(vehicle, deck).unwrap();
        let player = world.add_component(at(1.0, 0.0));
        let gun = world.add_component(at(1.0, 0.0));
        world.add_child(player, gun).unwrap();
        let rider = world.add_component(RiderComponent::new());
        let drive = |world: &mut World, now: Frame| {
            world.get_component_by_id_as_mut::<MountableComponent>(deck).unwrap().motion =
                Some(CarrierMotion { vehicle, frame: vehicle, now, previous: still, step_sec: 0.01 });
        };
        drive(&mut world, ahead);
        assert_eq!(carrier_velocity(&world, gun), [0.0; 3], "not aboard");
        world.get_component_by_id_as_mut::<RiderComponent>(rider).unwrap().carried_by =
            Some((player, deck));
        let v = carrier_velocity(&world, gun);
        assert!((v[2] - 20.0).abs() < 1e-3 && v[0].abs() < 1e-3, "{v:?}");
        drive(&mut world, far);
        assert_eq!(carrier_velocity(&world, gun), [0.0; 3]);
    }
}
