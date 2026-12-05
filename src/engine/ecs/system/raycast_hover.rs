// Pointer hover: HoverStart / HoverEnd edges from each pointer's ray.
//
// While any handler for either event exists, every pointer's raycaster casts
// each frame (raycast_pointer.rs); a cast made only for hover emits no
// RayIntersected. The hovered renderable is the one a press would click
// (highest interaction priority, then nearest, among click-capturing hits).
// The only state kept between frames is each pointer's current hover.
use super::*;
use crate::engine::ecs::SignalKind;
use crate::engine::ecs::component::PointerEvents;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct HoverHit {
    pub raycaster: ComponentId,
    pub renderable: ComponentId,
    pub hit_point: [f32; 3],
}

impl RayCastSystem {
    /// Whether anything can observe hover edges this frame.
    pub(super) fn hover_listening(rx: &RxWorld) -> bool {
        rx.listener_gate(SignalKind::HoverStart).any() || rx.listener_gate(SignalKind::HoverEnd).any()
    }

    /// The renderable a press along this ray would click, if any.
    pub(super) fn hover_hit(
        world: &World,
        raycaster: ComponentId,
        hits: &[(ComponentId, f32)],
        origin: [f32; 3],
        dir: [f32; 3],
    ) -> Option<HoverHit> {
        hits.iter()
            .filter(|(_, t)| t.is_finite() && *t >= 0.0)
            .filter_map(|&(renderable, t)| {
                let (priority, events) = BvhSystem::find_raycastable_for_renderable(world, renderable)
                    .map(|rc| (rc.interaction_priority, rc.pointer_events))
                    .unwrap_or((0, PointerEvents::All));
                events.captures_click().then_some((priority, t, renderable))
            })
            .min_by(|a, b| b.0.cmp(&a.0).then(a.1.total_cmp(&b.1)))
            .map(|(_, t, renderable)| HoverHit {
                raycaster,
                renderable,
                hit_point: std::array::from_fn(|i| origin[i] + dir[i] * t),
            })
    }

    /// Compares this frame's hovers (per pointer that cast) with the last
    /// frame's and emits the edges: every HoverEnd, then every HoverStart.
    pub(super) fn emit_hover_edges(
        &mut self,
        world: &World,
        rx: &mut RxWorld,
        listening: bool,
        now: BTreeMap<ComponentId, HoverHit>,
    ) {
        if !listening {
            // Nobody to tell; start fresh when someone listens again.
            self.hovered.clear();
            return;
        }
        let previous = std::mem::replace(&mut self.hovered, now);
        for (&pointer, old) in &previous {
            if self.hovered.get(&pointer).map(|hit| hit.renderable) == Some(old.renderable) {
                continue;
            }
            if world.get_component_record(old.renderable).is_some() {
                rx.push_event(
                    old.renderable,
                    EventSignal::HoverEnd {
                        pointer,
                        raycaster: old.raycaster,
                        renderable: old.renderable,
                    },
                );
            }
        }
        for (&pointer, hit) in &self.hovered {
            if previous.get(&pointer).map(|old| old.renderable) == Some(hit.renderable) {
                continue;
            }
            rx.push_event(
                hit.renderable,
                EventSignal::HoverStart {
                    pointer,
                    raycaster: hit.raycaster,
                    renderable: hit.renderable,
                    hit_point: hit.hit_point,
                },
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::RayCastSystem;
    use crate::engine::ecs::component::{
        CameraXRComponent, PointerComponent, RaycastableComponent, RenderableComponent,
        TransformComponent,
    };
    use crate::engine::ecs::system::BvhSystem;
    use crate::engine::ecs::system::pointer_system::{PointerActivations, PointerSystem};
    use crate::engine::ecs::{ComponentId, EventSignal, RxWorld, SignalKind, World};
    use crate::engine::graphics::VisualWorld;
    use crate::engine::user_input::InputState;

    fn placed(x: f32, z: f32) -> TransformComponent {
        let mut transform = TransformComponent::new().with_position(x, 0.0, z);
        transform.transform.set_matrix_world(transform.transform.model);
        transform
    }

    fn cube(world: &mut World, x: f32, z: f32) -> ComponentId {
        let transform = world.add_component(placed(x, z));
        let renderable = world.add_component(RenderableComponent::cube());
        let raycastable = world.add_component(RaycastableComponent::enabled());
        world.add_child(transform, renderable).unwrap();
        world.add_child(renderable, raycastable).unwrap();
        renderable
    }

    struct Rig {
        world: World,
        rx: RxWorld,
        pointers: PointerSystem,
        raycasts: RayCastSystem,
        visuals: VisualWorld,
        pointer: ComponentId,
    }

    // An idle XR pointer at the origin looking down -Z.
    fn rig() -> Rig {
        let mut world = World::default();
        let pose = world.add_component(placed(0.0, 0.0));
        let camera = world.add_component(CameraXRComponent::on());
        let pointer = world.add_component(PointerComponent::new());
        world.add_child(pose, camera).unwrap();
        world.add_child(camera, pointer).unwrap();
        let mut rx = RxWorld::default();
        let mut pointers = PointerSystem::default();
        pointers.register_pointer(&mut world, pointer, &mut rx);
        let raycaster = pointers.raycast_for_pointer(pointer).unwrap();
        let mut raycasts = RayCastSystem::default();
        let mut visuals = VisualWorld::default();
        raycasts.register_raycast(&mut world, &mut visuals, raycaster);
        Rig { world, rx, pointers, raycasts, visuals, pointer }
    }

    impl Rig {
        fn tick(&mut self) -> Vec<EventSignal> {
            self.raycasts.tick_with_queue(
                &mut self.world,
                &mut self.visuals,
                &InputState::default(),
                &mut self.rx,
                &BvhSystem::default(),
                &PointerActivations::default(),
                &self.pointers,
                0.016,
            );
            self.rx
                .drain_ready_events()
                .into_iter()
                .filter_map(|signal| signal.event)
                .collect()
        }

        fn listen(&mut self) {
            self.rx.add_global_handler_closure(SignalKind::HoverStart, |_, _, _| {});
        }
    }

    #[test]
    fn an_idle_pointer_casts_for_hover_only_while_someone_listens() {
        let mut rig = rig();
        let a = cube(&mut rig.world, 0.0, -2.0);
        rig.raycasts.notify_renderable_added(&rig.world, a);

        assert!(rig.tick().is_empty(), "no listener: no cast, no events");

        rig.listen();
        let events = rig.tick();
        assert_eq!(events.len(), 1, "hover-only casts report no RayIntersected: {events:?}");
        assert!(matches!(events[0], EventSignal::HoverStart { pointer, renderable, hit_point, .. }
            if pointer == rig.pointer && renderable == a && (hit_point[2] + 1.5).abs() < 1e-4));
        assert!(rig.tick().is_empty(), "staying on the same target sends nothing");
    }

    #[test]
    fn crossing_targets_ends_the_old_hover_before_starting_the_new() {
        let mut rig = rig();
        let a = cube(&mut rig.world, 0.0, -2.0);
        let b = cube(&mut rig.world, 5.0, -2.0);
        rig.raycasts.notify_renderable_added(&rig.world, a);
        rig.raycasts.notify_renderable_added(&rig.world, b);
        rig.listen();
        rig.tick();

        // Swap the cubes: the ray now meets b.
        let a_transform = rig.world.parent_of(a).unwrap();
        let b_transform = rig.world.parent_of(b).unwrap();
        *rig.world.get_component_by_id_as_mut::<TransformComponent>(a_transform).unwrap() = placed(5.0, -2.0);
        *rig.world.get_component_by_id_as_mut::<TransformComponent>(b_transform).unwrap() = placed(0.0, -2.0);
        let events = rig.tick();
        assert_eq!(events.len(), 2, "{events:?}");
        assert!(matches!(events[0], EventSignal::HoverEnd { renderable, .. } if renderable == a));
        assert!(matches!(events[1], EventSignal::HoverStart { renderable, .. } if renderable == b));

        // Off everything: one end, then quiet.
        *rig.world.get_component_by_id_as_mut::<TransformComponent>(b_transform).unwrap() = placed(-5.0, -2.0);
        let events = rig.tick();
        assert_eq!(events.len(), 1, "{events:?}");
        assert!(matches!(events[0], EventSignal::HoverEnd { renderable, .. } if renderable == b));
        assert!(rig.tick().is_empty());
    }

    #[test]
    fn a_removed_target_ends_quietly() {
        let mut rig = rig();
        let a = cube(&mut rig.world, 0.0, -2.0);
        rig.raycasts.notify_renderable_added(&rig.world, a);
        rig.listen();
        rig.tick();

        let transform = rig.world.parent_of(a).unwrap();
        rig.raycasts.notify_renderable_removed(a);
        rig.world.remove_component_subtree(transform).unwrap();
        assert!(rig.tick().is_empty(), "nothing to send HoverEnd to");
    }
}
