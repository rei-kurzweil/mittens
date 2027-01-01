//! Getting in and out of seats in XR: a button (A or B of the right hand,
//! `InputSettingsSystem::seat_button`) instead of the grip, which only holds
//! things. An unmounted rider is offered the free seat they look at among
//! those whose entry zone holds their eyes; a mounted one is offered the way
//! out. The offer is on the rider (`RiderComponent::seat_offer`), with a
//! "SeatOfferChanged" DataEvent there when it changes, for the prompt.
use super::*;
use crate::engine::ecs::component::{InputXRComponent, InputXRGamepadComponent, SeatOffer};

/// How far to the side a seat may be and still be looked at (a cosine, 60
/// degrees).
const LOOKED_AT: f32 = 0.5;
/// What a metre of distance costs against looking straight at a seat.
const PER_METRE: f32 = 0.15;
/// What the seat already on offer has over the others, so that two beside
/// each other don't take turns.
const KEEP: f32 = 0.06;
/// Seats are looked for this often, and at each press.
const LOOK_SECONDS: f32 = 0.1;

#[derive(Debug, Default)]
pub(super) struct SeatButtonState {
    down: bool,
    /// This press was the seats': nothing else sees it until it's let go.
    taken: bool,
    elapsed: f32,
}

impl AttachmentSystem {
    /// Once a frame, before the gamepad moves anyone. Returns whether the
    /// button's press belongs to a seat, and so isn't also a jump.
    pub(crate) fn tick_seat_button(
        &mut self,
        world: &mut World,
        down: bool,
        dt: f32,
        emit: &mut dyn SignalEmitter,
    ) -> bool {
        let pressed = down && !self.seat_button.down;
        self.seat_button.down = down;
        self.seat_button.taken &= down;
        self.seat_button.elapsed += dt.max(0.0);
        if !pressed && self.seat_button.elapsed < LOOK_SECONDS {
            return self.seat_button.taken;
        }
        self.seat_button.elapsed = 0.0;
        let riders: Vec<ComponentId> = self.riders.iter().copied().collect();
        for rider in riders {
            let Some((walking, flying)) = xr_input(world, rider) else {
                continue;
            };
            let mut offer = self.seat_offer(world, rider, walking, flying);
            if pressed {
                let changed = match offer {
                    Some(SeatOffer { seated: true, .. }) => {
                        // Never a jump, even if there's nowhere to get out to.
                        self.seat_button.taken = true;
                        self.dismount(world, rider, emit, true)
                    }
                    Some(SeatOffer { mountable, .. }) => {
                        let mounted = self.mount(world, rider, mountable, true, emit);
                        self.seat_button.taken |= mounted;
                        mounted
                    }
                    None => false,
                };
                // Out of a seat, the next look offers what's there.
                if changed {
                    offer = self.seated_offer(world, rider);
                }
            }
            publish(world, rider, offer, emit);
        }
        self.seat_button.taken
    }

    fn seated_offer(&self, world: &World, rider: ComponentId) -> Option<SeatOffer> {
        self.mounted_relationship(world, rider)
            .map(|mount| SeatOffer { mountable: mount.mountable, seated: true })
    }

    fn seat_offer(
        &self,
        world: &World,
        rider: ComponentId,
        walking: bool,
        flying: bool,
    ) -> Option<SeatOffer> {
        if let Some(offer) = self.seated_offer(world, rider) {
            return Some(offer);
        }
        // Both buttons fly; and someone held still is busy with something
        // else (looking through a camera).
        if flying || !walking {
            return None;
        }
        let component = world.get_component_by_id_as::<RiderComponent>(rider)?;
        let eyes = resolve_required(world, rider, component.anchor.as_ref())
            .and_then(|id| nearest_ancestor_transform(world, id))?;
        let eyes = TransformSystem::world_model(world, eyes)?;
        let at = [eyes[3][0], eyes[3][1], eyes[3][2]];
        // The anchor hangs on the avatar's head bone, whose axes are the
        // model's own; the tracked head faces its -Z.
        let heading = heading(
            tracked_head(world, rider)
                .and_then(|id| TransformSystem::world_model(world, id))
                .unwrap_or(eyes),
        );
        let deck = self
            .carries
            .get(&rider)
            .and_then(|carry| world.parent_of(carry.mountable()));
        let mut best: Option<(f32, ComponentId)> = None;
        for &seat in &self.mountables {
            let Some(mountable) = world.get_component_by_id_as::<MountableComponent>(seat) else {
                continue;
            };
            if !mountable.enabled
                || mountable.carry
                || !mountable.on_grip
                || self.rider_by_mountable.contains_key(&seat)
                || !entry_zone_holds(world, seat, at)
            {
                continue;
            }
            // The seats in an enclosed car are for those aboard it, not for
            // whoever stands outside its wall.
            if mountable.air >= 1.0
                && !deck.is_some_and(|deck| is_descendant_or_self(world, deck, seat))
            {
                continue;
            }
            let Some(target) = seat_position(world, seat) else {
                continue;
            };
            let toward = [target[0] - at[0], target[2] - at[2]];
            let distance = toward[0].hypot(toward[1]);
            let looking = if distance < 0.25 {
                1.0
            } else {
                (toward[0] * heading[0] + toward[1] * heading[1]) / distance
            };
            if looking < LOOKED_AT {
                continue;
            }
            let kept = component.seat_offer.is_some_and(|offer| offer.mountable == seat);
            let score = looking - PER_METRE * distance + if kept { KEEP } else { 0.0 };
            if best.is_none_or(|(other, _)| score > other) {
                best = Some((score, seat));
            }
        }
        best.map(|(_, mountable)| SeatOffer { mountable, seated: false })
    }
}

/// Where a mountable's rider goes: the seat, or without one the eyes' anchor.
pub(crate) fn seat_position(world: &World, mountable: ComponentId) -> Option<[f32; 3]> {
    let component = world.get_component_by_id_as::<MountableComponent>(mountable)?;
    let place = component.seat.as_ref().or(component.mount_anchor.as_ref());
    resolve_required(world, mountable, place)
        .and_then(|id| nearest_ancestor_transform(world, id))
        .and_then(|id| TransformSystem::world_position(world, id))
}

/// Whether an enabled rider driven by an XR gamepad may walk, and flies.
fn xr_input(world: &World, rider: ComponentId) -> Option<(bool, bool)> {
    let component = world
        .get_component_by_id_as::<RiderComponent>(rider)
        .filter(|component| component.enabled)?;
    let input = resolve_required(world, rider, component.input.as_ref())?;
    let input = world
        .get_component_by_id_as::<InputXRGamepadComponent>(input)
        .filter(|input| input.enabled)?;
    Some((input.locomotion, input.is_flying()))
}

/// The transform the headset drives: the first one under the InputXR that has
/// the rider's gamepad.
fn tracked_head(world: &World, rider: ComponentId) -> Option<ComponentId> {
    let component = world.get_component_by_id_as::<RiderComponent>(rider)?;
    let mut input = resolve_required(world, rider, component.input.as_ref())?;
    while world.get_component_by_id_as::<InputXRComponent>(input).is_none() {
        input = world.parent_of(input)?;
    }
    world
        .children_of(input)
        .iter()
        .copied()
        .find(|&id| world.get_component_by_id_as::<TransformComponent>(id).is_some())
}

/// The way a head (facing its -Z) is turned, on the floor: [x, z], a unit
/// vector. Looking steeply up or down, the way the top of the head points.
fn heading(head: [[f32; 4]; 4]) -> [f32; 2] {
    let size = head[2][0].hypot(head[2][1]).hypot(head[2][2]).max(1e-6);
    let forward = [-head[2][0] / size, -head[2][1] / size, -head[2][2] / size];
    let flat = if forward[0].hypot(forward[2]) > 0.3 {
        [forward[0], forward[2]]
    } else {
        let down = -forward[1].signum();
        [head[1][0] * down, head[1][2] * down]
    };
    let length = flat[0].hypot(flat[1]).max(1e-6);
    [flat[0] / length, flat[1] / length]
}

fn publish(
    world: &mut World,
    rider: ComponentId,
    offer: Option<SeatOffer>,
    emit: &mut dyn SignalEmitter,
) {
    let Some(component) = world.get_component_by_id_as_mut::<RiderComponent>(rider) else {
        return;
    };
    if component.seat_offer == offer {
        return;
    }
    component.seat_offer = offer;
    emit.push_event(
        rider,
        EventSignal::DataEvent { name: "SeatOfferChanged".into(), payload: None },
    );
}
