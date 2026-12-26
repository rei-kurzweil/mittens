//! Presses on a moving vehicle. A press remembers world-space points and its
//! ray; aboard a train those stay behind while the pointer and the target
//! ride on, so a still hand looked like a 20 m/s drag and no click landed.
//! Each frame, before a press is judged, what it remembers moves with the
//! vehicle its pointer rides (a carry deck or a seat).
use super::{ComponentId, DragMapping, GestureState, GestureSystem, TransformSystem, World};
use crate::engine::ecs::system::attachment_system::carrier_of;
use crate::utils::math::{mat4_inverse, mat4_mul, mat4_mul_vec4};

/// The vehicle frame a press was made on, and its pose last frame.
#[derive(Debug, Clone, Copy)]
pub(super) struct PressCarrier {
    frame: ComponentId,
    last: [[f32; 4]; 4],
    /// The pressed / dragged target rides the same vehicle. One that doesn't
    /// (something outside a window) keeps its world-space points.
    click_rides: bool,
    drag_rides: bool,
}

impl PressCarrier {
    pub(super) fn at_press(
        world: &World,
        pointer: ComponentId,
        click: Option<ComponentId>,
        drag: Option<ComponentId>,
    ) -> Option<Self> {
        let frame = carrier_of(world, pointer)?.frame;
        let rides = |target: Option<ComponentId>| {
            target
                .and_then(|target| carrier_of(world, target))
                .is_some_and(|carrier| carrier.frame == frame)
        };
        Some(Self {
            frame,
            last: TransformSystem::world_model(world, frame)?,
            click_rides: rides(click),
            drag_rides: rides(drag),
        })
    }
}

impl GestureSystem {
    /// Move every held press with the vehicle it was made on.
    pub(super) fn carry_presses(&mut self, world: &World) {
        for state in self.states.values_mut() {
            carry_press(world, state);
        }
    }
}

fn carry_press(world: &World, state: &mut GestureState) {
    let Some(carrier) = state.carrier.as_mut() else {
        return;
    };
    let Some(now) = TransformSystem::world_model(world, carrier.frame) else {
        state.carrier = None;
        return;
    };
    if now == carrier.last {
        return;
    }
    let Some(inverse) = mat4_inverse(carrier.last) else {
        return;
    };
    let step = mat4_mul(now, inverse);
    carrier.last = now;
    let (click_rides, drag_rides) = (carrier.click_rides, carrier.drag_rides);
    let moved = |v: [f32; 3], w: f32| {
        let v = mat4_mul_vec4(step, [v[0], v[1], v[2], w]);
        [v[0], v[1], v[2]]
    };
    let point = |v: [f32; 3]| moved(v, 1.0);
    let direction = |v: [f32; 3]| moved(v, 0.0);

    state.press_ray_origin = state.press_ray_origin.map(point);
    state.press_ray_direction = state.press_ray_direction.map(direction);
    if click_rides {
        state.click_hit_point = state.click_hit_point.map(point);
    }
    if drag_rides {
        state.last_hit_point = state.last_hit_point.map(point);
        state.drag_start_hit_point = state.drag_start_hit_point.map(point);
        state.mapping = state.mapping.map(|mapping| match mapping {
            DragMapping::ContactHit => DragMapping::ContactHit,
            DragMapping::StartRayPlane {
                point_world,
                normal_world,
            } => DragMapping::StartRayPlane {
                point_world: point(point_world),
                normal_world: direction(normal_world),
            },
            DragMapping::ControllerTranslation { last_origin_world } => {
                DragMapping::ControllerTranslation {
                    last_origin_world: point(last_origin_world),
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::ecs::component::{MountableComponent, TransformComponent};
    use crate::engine::ecs::component::mountable::CarrierMotion;

    fn place(world: &mut World, id: ComponentId, z: f32) {
        let t = world.get_component_by_id_as_mut::<TransformComponent>(id).unwrap();
        t.transform.translation = [0.0, 0.0, z];
        t.transform.recompute_model();
        t.transform.set_matrix_world(t.transform.model);
    }

    #[test]
    fn a_press_moves_with_the_vehicle_and_leaves_outside_targets_alone() {
        let mut world = World::default();
        let vehicle = world.add_component(TransformComponent::new());
        place(&mut world, vehicle, 0.0);
        let deck = world.add_component(MountableComponent::new().carry());
        world.add_child(vehicle, deck).unwrap();
        let pointer = world.add_component(TransformComponent::new());
        let button = world.add_component(TransformComponent::new());
        world.add_child(vehicle, pointer).unwrap();
        world.add_child(vehicle, button).unwrap();
        let outside = world.add_component(TransformComponent::new());
        assert!(PressCarrier::at_press(&world, pointer, Some(button), None).is_none());

        let still = TransformSystem::world_model(&world, vehicle).unwrap();
        world.get_component_by_id_as_mut::<MountableComponent>(deck).unwrap().motion =
            Some(CarrierMotion { vehicle, frame: vehicle, now: still, previous: still, step_sec: 0.01 });
        let mut state = GestureState {
            press_ray_origin: Some([0.0, 1.0, 0.0]),
            press_ray_direction: Some([0.0, 0.0, -1.0]),
            click_hit_point: Some([0.0, 1.0, -1.0]),
            last_hit_point: Some([0.0, 1.0, -2.0]),
            carrier: PressCarrier::at_press(&world, pointer, Some(button), Some(outside)),
            ..Default::default()
        };
        // Two frames at 20 m/s and 45 fps.
        for z in [0.444, 0.889] {
            place(&mut world, vehicle, z);
            carry_press(&world, &mut state);
        }
        let near = |a: Option<[f32; 3]>, b: [f32; 3]| {
            a.unwrap().iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-4)
        };
        assert!(near(state.press_ray_origin, [0.0, 1.0, 0.889]));
        assert!(near(state.press_ray_direction, [0.0, 0.0, -1.0]));
        assert!(near(state.click_hit_point, [0.0, 1.0, -0.111]));
        assert!(near(state.last_hit_point, [0.0, 1.0, -2.0]));
    }
}
