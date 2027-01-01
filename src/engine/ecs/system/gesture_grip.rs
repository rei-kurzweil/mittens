use super::*;
use crate::engine::ecs::component::GrabbableComponent;
use crate::engine::ecs::system::grabbable_system::is_hinged;
use crate::engine::ecs::system::climbing_system::climbable_owner_for_hit;

fn grip_owner(world: &World, hit: ComponentId, desktop: bool) -> Option<(ComponentId, bool)> {
    if !desktop {
        if let Some(owner) = climbable_owner_for_hit(world, hit) {
            return Some((owner, true));
        }
    }
    grabbable_owner_for_hit(world, hit).map(|owner| (owner, false))
}

pub(super) type PointerHit = (
    u8,
    f32,
    ComponentId,
    ComponentId,
    [f32; 3],
    [f32; 3],
    PointerEvents,
);

/// Which pick-ups toggle (a press grabs, the next press lets go, letting
/// the grip up does nothing) instead of holding: tools (`Grabbable.tool`)
/// and other grabbables, each from the input settings, set every frame.
/// Climbing always holds.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GrabToggle {
    pub tools: bool,
    pub objects: bool,
}

impl GrabToggle {
    fn applies(self, state: &GripGestureState) -> bool {
        !state.climbing && if state.tool { self.tools } else { self.objects }
    }
}

/// Whether a grabbed owner is a tool: its Grabbable says `tool(true)`.
fn is_tool(world: &World, owner: ComponentId) -> bool {
    world.children_of(owner).iter().any(|&child| {
        world
            .get_component_by_id_as::<GrabbableComponent>(child)
            .is_some_and(|grabbable| grabbable.tool)
    })
}

/// Whether `hit` is held by someone mounted instead of getting them off: a
/// steering wheel (`Grabbable.while_mounted`).
fn held_while_mounted(world: &World, hit: ComponentId) -> bool {
    grabbable_owner_for_hit(world, hit).is_some_and(|owner| {
        world.children_of(owner).iter().any(|&child| {
            world
                .get_component_by_id_as::<GrabbableComponent>(child)
                .is_some_and(|grabbable| grabbable.while_mounted)
        })
    })
}

impl GestureSystem {
    pub(super) fn snapshot_pointer_hits(&self) -> Vec<PointerHit> {
        self.ray_hits_sorted
            .lock()
            .map(|hits| hits.clone())
            .unwrap_or_default()
    }
    pub(super) fn process_grips(
        &mut self,
        world: &mut World,
        activations: &PointerActivations,
        pointer_system: &PointerSystem,
        attachment_system: &mut AttachmentSystem,
        rx: &mut RxWorld,
        hits: &[PointerHit],
        raycasts: &RayCastSystem,
    ) -> HashSet<ComponentId> {
        // --- Grip: XR grip, or the right mouse button (desktop; the left is
        // the trigger, as XR's): capture Grabbable targets. ---
        let grab_presses: Vec<(ComponentId, bool)> = activations
            .grip_pressed
            .iter()
            .copied()
            .map(|p| {
                let topology = pointer_topology_context(world, p);
                let desktop = !topology.has_controller_driver
                    && !topology.has_xr_camera_anchor
                    && !topology.has_xr_input_driver;
                (p, desktop)
            })
            .collect();
        let mut desktop_grab_consumed = HashSet::new();
        for (pointer_cid, desktop) in grab_presses {
            if let Some(state) = self.grip_states.get(&pointer_cid) {
                // Toggling: pressing again lets go.
                if self.grab_toggle.applies(state) {
                    self.end_grip(pointer_cid, rx);
                    if desktop {
                        desktop_grab_consumed.insert(pointer_cid);
                    }
                }
                continue;
            }
            let raycaster = pointer_system.raycast_for_pointer(pointer_cid);
            // The desktop's shared mouse button honors a UI click before a
            // grab or mount farther down the ray. XR grip is a separate input.
            if desktop
                && raycaster.is_some_and(|raycaster| {
                    hits.iter()
                        .find(|hit| hit.2 == raycaster && hit.6 != PointerEvents::PassThrough)
                        .is_some_and(|hit| hit.6 == PointerEvents::ClickOnly)
                })
            {
                continue;
            }
            let stays_on = raycaster.is_some_and(|raycaster| {
                hits.iter()
                    .find(|hit| hit.2 == raycaster && hit.6.captures_drag())
                    .is_some_and(|hit| held_while_mounted(world, hit.3))
            });
            if !stays_on && attachment_system.try_dismount_for_pointer(world, pointer_cid, rx) {
                if desktop {
                    desktop_grab_consumed.insert(pointer_cid);
                }
                continue;
            }
            let Some(raycaster) = raycaster else {
                continue;
            };
            // A pole or a loose item in front of a seat (a book on it) is held,
            // not reached through to sit. Doors still are.
            let mut mounted = false;
            for hit in hits
                .iter()
                .filter(|hit| hit.2 == raycaster && hit.6.captures_drag())
            {
                if !desktop && climbable_owner_for_hit(world, hit.3).is_some() {
                    break;
                }
                if attachment_system.try_mount_from_hit(world, pointer_cid, hit.3, rx) {
                    mounted = true;
                    break;
                }
                if grabbable_owner_for_hit(world, hit.3).is_some_and(|owner| {
                    !self.grabbed_owners.contains(&owner) && !is_hinged(world, owner)
                }) {
                    break;
                }
            }
            if mounted {
                if desktop {
                    desktop_grab_consumed.insert(pointer_cid);
                }
                continue;
            }
            let ordinary_hit = hits
                .iter()
                .find(|h| {
                    h.2 == raycaster
                        && h.6.captures_drag()
                        && grip_owner(world, h.3, desktop).is_some_and(|(owner, climbing)| {
                            climbing || !self.grabbed_owners.contains(&owner)
                        })
                })
                .copied();
            let climbing_hit = (!desktop)
                .then(|| raycasts.climbing_hit(raycaster))
                .flatten()
                .map(|hit| {
                    (
                        hit.priority,
                        hit.distance_from_pointer,
                        raycaster,
                        hit.renderable,
                        hit.ray.origin_world,
                        hit.ray.direction_world,
                        hit.pointer_events,
                    )
                });
            let hit = match (ordinary_hit, climbing_hit) {
                (Some(ordinary), Some(climbing)) => {
                    if climbing.0 > ordinary.0
                        || (climbing.0 == ordinary.0 && climbing.1 <= ordinary.1)
                        || climbing.3 == ordinary.3
                    {
                        climbing
                    } else {
                        ordinary
                    }
                }
                (Some(hit), None) | (None, Some(hit)) => hit,
                (None, None) => continue,
            };
            let Some((owner, climbing)) = grip_owner(world, hit.3, desktop) else {
                continue;
            };
            if !climbing {
                self.grabbed_owners.insert(owner);
            }
            self.grip_states.insert(
                pointer_cid,
                GripGestureState {
                    renderable: hit.3,
                    owner,
                    desktop,
                    climbing,
                    tool: !climbing && is_tool(world, owner),
                },
            );
            if desktop {
                desktop_grab_consumed.insert(pointer_cid);
            }
            rx.push_event(
                hit.3,
                EventSignal::GrabStart {
                    pointer: pointer_cid,
                    raycaster,
                    renderable: hit.3,
                    target: owner,
                    ray_origin_world: hit.4,
                    ray_dir_world: hit.5,
                },
            );
        }

        for &pointer_cid in &activations.grip_released {
            // Toggling: letting the grip up keeps holding.
            if self
                .grip_states
                .get(&pointer_cid)
                .is_some_and(|state| self.grab_toggle.applies(state))
            {
                continue;
            }
            self.end_grip(pointer_cid, rx);
        }

        desktop_grab_consumed
    }

    fn end_grip(&mut self, pointer_cid: ComponentId, rx: &mut RxWorld) {
        if let Some(state) = self.grip_states.remove(&pointer_cid) {
            if !state.climbing {
                self.grabbed_owners.remove(&state.owner);
            }
            rx.push_event(
                state.renderable,
                EventSignal::GrabEnd {
                    pointer: pointer_cid,
                    target: state.owner,
                },
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::ecs::component::{
        ClimbableComponent, ControllerHand, ControllerPoseKind, ControllerXRComponent,
        TransformComponent,
    };

    #[test]
    fn xr_grips_capture_the_same_surface_independently_from_ray_hits() {
        let mut world = World::default();
        let surface = world.add_component(TransformComponent::new());
        let marker = world.add_component(ClimbableComponent::new());
        world.add_child(surface, marker).unwrap();
        let mut pointers = PointerSystem::default();
        let mut rx = RxWorld::default();
        let mut hands = Vec::new();
        let mut hits = Vec::new();
        for side in [ControllerHand::Left, ControllerHand::Right] {
            let hand = world.add_component(ControllerXRComponent::new(
                true,
                side,
                ControllerPoseKind::GripAim,
            ));
            let pointer = world.add_component(PointerComponent::new());
            world.add_child(hand, pointer).unwrap();
            pointers.register_pointer(&mut world, pointer, &mut rx);
            let ray = pointers.raycast_for_pointer(pointer).unwrap();
            hits.push((
                0,
                1.0,
                ray,
                surface,
                [0.0; 3],
                [0.0, 0.0, -1.0],
                PointerEvents::All,
            ));
            hands.push(pointer);
        }
        let mut gestures = GestureSystem::default();
        let mut attachment = AttachmentSystem::default();
        gestures.process_grips(
            &mut world,
            &PointerActivations {
                grip_pressed: hands.clone(),
                ..Default::default()
            },
            &pointers,
            &mut attachment,
            &mut rx,
            &hits,
            &RayCastSystem::default(),
        );
        assert_eq!(gestures.grip_states.len(), 2);
        assert_eq!(
            rx.drain_ready_events()
                .iter()
                .filter(|s| matches!(s.event, Some(EventSignal::GrabStart { .. })))
                .count(),
            2
        );
        gestures.process_grips(
            &mut world,
            &PointerActivations {
                grip_released: hands.clone(),
                ..Default::default()
            },
            &pointers,
            &mut attachment,
            &mut rx,
            &[],
            &RayCastSystem::default(),
        );
        assert!(gestures.grip_states.is_empty());
        gestures.process_grips(
            &mut world,
            &PointerActivations {
                grip_pressed: hands,
                ..Default::default()
            },
            &pointers,
            &mut attachment,
            &mut rx,
            &[],
            &RayCastSystem::default(),
        );
        assert!(
            gestures.grip_states.is_empty(),
            "a ray miss cannot acquire a climbable"
        );
    }
    #[test]
    fn a_grip_gets_a_rider_off_except_on_the_wheel() {
        use crate::engine::ecs::component::{
            ComponentRef, GrabbableComponent, MountableComponent, RiderComponent, ZoneComponent,
        };
        for wheel in [false, true] {
            let mut world = World::default();
            let node = |world: &mut World, parent: Option<ComponentId>| {
                let id = world.add_component(TransformComponent::new());
                if let Some(parent) = parent {
                    world.add_child(parent, id).unwrap();
                }
                id
            };
            let guid = |world: &World, id: ComponentId| {
                ComponentRef::Guid(world.get_component_record(id).unwrap().guid)
            };
            let root = node(&mut world, None);
            let rider = RiderComponent::new()
                .anchor(guid(&world, root))
                .movement_root(guid(&world, root));
            let rider = world.add_component(rider);
            world.add_child(root, rider).unwrap();
            let pointer = world.add_component(PointerComponent::new());
            world.add_child(root, pointer).unwrap();
            let car = node(&mut world, None);
            let entry = world.add_component(ZoneComponent::sphere(2.0));
            world.add_child(car, entry).unwrap();
            let seat = node(&mut world, Some(car));
            let mountable = MountableComponent::new()
                .entry_zone(guid(&world, entry))
                .mount_anchor(guid(&world, seat))
                .dismount_anchor(guid(&world, seat));
            let mountable = world.add_component(mountable);
            world.add_child(car, mountable).unwrap();
            let part = node(&mut world, Some(car));
            let marker = world.add_component(GrabbableComponent {
                while_mounted: wheel,
                ..GrabbableComponent::new()
            });
            world.add_child(part, marker).unwrap();

            let mut pointers = PointerSystem::default();
            let mut rx = RxWorld::default();
            pointers.register_pointer(&mut world, pointer, &mut rx);
            let ray = pointers.raycast_for_pointer(pointer).unwrap();
            let mut attachment = AttachmentSystem::default();
            assert!(attachment.try_mount_from_hit(&mut world, pointer, car, &mut rx));
            attachment.begin_frame();
            let mut gestures = GestureSystem::default();
            gestures.process_grips(
                &mut world,
                &PointerActivations { grip_pressed: vec![pointer], ..Default::default() },
                &pointers,
                &mut attachment,
                &mut rx,
                &[(0, 1.0, ray, part, [0.0; 3], [0.0, 0.0, -1.0], PointerEvents::All)],
                &RayCastSystem::default(),
            );
            assert_eq!(gestures.grip_states.contains_key(&pointer), wheel);
            assert_eq!(attachment.mounted_relationship(&world, rider).is_some(), wheel);
        }
    }
    #[test]
    fn toggled_tools_stay_held_until_pressed_again_and_other_objects_still_hold() {
        use crate::engine::ecs::component::GrabbableComponent;
        let mut world = World::default();
        let mut make = |tool: bool| {
            let target = world.add_component(TransformComponent::new());
            let marker = world.add_component(GrabbableComponent {
                tool,
                ..GrabbableComponent::new()
            });
            world.add_child(target, marker).unwrap();
            target
        };
        let (gun, ball) = (make(true), make(false));
        let mut pointers = PointerSystem::default();
        let mut rx = RxWorld::default();
        let hand = world.add_component(ControllerXRComponent::new(
            true,
            ControllerHand::Right,
            ControllerPoseKind::GripAim,
        ));
        let pointer = world.add_component(PointerComponent::new());
        world.add_child(hand, pointer).unwrap();
        pointers.register_pointer(&mut world, pointer, &mut rx);
        let ray = pointers.raycast_for_pointer(pointer).unwrap();
        let hit = |target: ComponentId| -> [PointerHit; 1] {
            [(0, 1.0, ray, target, [0.0; 3], [0.0, 0.0, -1.0], PointerEvents::All)]
        };
        let mut gestures = GestureSystem::default();
        gestures.grab_toggle = GrabToggle { tools: true, objects: false };
        let mut attachment = AttachmentSystem::default();
        let mut step = |gestures: &mut GestureSystem, world: &mut World, pressed: bool, target: ComponentId| {
            let activations = if pressed {
                PointerActivations { grip_pressed: vec![pointer], ..Default::default() }
            } else {
                PointerActivations { grip_released: vec![pointer], ..Default::default() }
            };
            gestures.process_grips(
                world,
                &activations,
                &pointers,
                &mut attachment,
                &mut rx,
                &hit(target),
                &RayCastSystem::default(),
            );
        };

        step(&mut gestures, &mut world, true, gun);
        step(&mut gestures, &mut world, false, gun);
        assert!(gestures.grip_states.contains_key(&pointer), "a tool stays held after letting go");
        step(&mut gestures, &mut world, true, gun);
        assert!(gestures.grip_states.is_empty(), "pressing again lets go of it");

        step(&mut gestures, &mut world, true, ball);
        step(&mut gestures, &mut world, false, ball);
        assert!(gestures.grip_states.is_empty(), "other objects still hold");
    }
}
