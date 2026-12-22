use crate::engine::ecs::component::DirectionalLightComponent;
use crate::engine::ecs::component::PointLightComponent;
use crate::engine::ecs::component::SpotLightComponent;
use crate::engine::ecs::component::TubeLightComponent;
use crate::engine::ecs::component::{AmbientLightComponent, ColorComponent};
use crate::engine::ecs::system::System;
use crate::engine::ecs::system::ancestor_index::AncestorIndex;
use crate::engine::ecs::system::TransformSystem;
use crate::engine::ecs::{ComponentId, World};
use crate::engine::graphics::VisualWorld;
use crate::engine::user_input::InputState;

/// ECS lighting system.
///
/// Keeps `VisualWorld`'s point-light list in sync with ECS.
#[derive(Debug, Default)]
pub struct LightSystem {
    /// Registered point, directional, spot and tube lights.
    lights: Vec<ComponentId>,
    /// Node → registered lights strictly below it, so a transform change
    /// finds its lights without walking its subtree.
    below: AncestorIndex<ComponentId>,
}

impl LightSystem {
    pub fn new() -> Self {
        Self::default()
    }

    pub(crate) fn unregister(&mut self, visuals: &mut VisualWorld, component: ComponentId) {
        if visuals.remove_light(component) {
            self.lights.retain(|&id| id != component);
            self.below.invalidate();
        }
    }

    fn spot_direction(world: &World, component: ComponentId) -> [f32; 3] {
        let Some(model) = TransformSystem::world_model(world, component) else {
            return [0.0, 0.0, 1.0];
        };
        let z = [model[2][0], model[2][1], model[2][2]];
        let len = (z[0] * z[0] + z[1] * z[1] + z[2] * z[2]).sqrt();
        if len <= 1e-5 {
            [0.0, 0.0, 1.0]
        } else {
            [z[0] / len, z[1] / len, z[2] / len]
        }
    }

    /// Half a tube's segment in world space: local +Z through its world
    /// transform (scale included), times half its length.
    fn tube_half_segment(world: &World, component: ComponentId, length: f32) -> [f32; 3] {
        let Some(model) = TransformSystem::world_model(world, component) else {
            return [0.0, 0.0, length * 0.5];
        };
        [model[2][0], model[2][1], model[2][2]].map(|v| v * length * 0.5)
    }

    fn visual_spot_light(
        world: &World,
        component: ComponentId,
        position_ws: [f32; 3],
        light: &SpotLightComponent,
    ) -> crate::engine::graphics::visual_world::VisualLight {
        crate::engine::graphics::visual_world::VisualLight {
            light_type: 3,
            position_ws,
            intensity: light.intensity,
            distance: light.distance,
            color: light.color,
            direction_ws: Self::spot_direction(world, component),
            angle: light.angle,
            penumbra: light.penumbra,
            ..Default::default()
        }
    }

    pub fn register_light(
        &mut self,
        world: &mut World,
        visuals: &mut VisualWorld,
        component: ComponentId,
    ) {
        if world.get_component_by_id_as::<PointLightComponent>(component).is_some()
            || world.get_component_by_id_as::<DirectionalLightComponent>(component).is_some()
            || world.get_component_by_id_as::<SpotLightComponent>(component).is_some()
            || world.get_component_by_id_as::<TubeLightComponent>(component).is_some()
        {
            if !self.lights.contains(&component) {
                self.lights.push(component);
                self.below.invalidate();
            }
        }
        Self::refresh_light(world, visuals, component);
    }

    /// Upsert `component`'s light in `VisualWorld` from its current world
    /// transform; does nothing if it is not a point, directional, spot or tube light.
    fn refresh_light(world: &World, visuals: &mut VisualWorld, component: ComponentId) {
        let position_ws =
            TransformSystem::world_position(world, component).unwrap_or([0.0, 0.0, 0.0]);

        if let Some(light) = world.get_component_by_id_as::<PointLightComponent>(component) {
            visuals.upsert_light(
                component,
                crate::engine::graphics::visual_world::VisualLight {
                    light_type: 1,
                    position_ws,
                    intensity: light.intensity,
                    distance: light.distance,
                    color: light.color,
                    ..Default::default()
                },
            );
            return;
        }

        if let Some(light) = world.get_component_by_id_as::<DirectionalLightComponent>(component) {
            let color = world
                .children_of(component)
                .iter()
                .find_map(|&ch| {
                    world
                        .get_component_by_id_as::<ColorComponent>(ch)
                        .map(|c| [c.rgba[0], c.rgba[1], c.rgba[2]])
                })
                .unwrap_or(light.color);
            // Direction is encoded in the node's world position.
            visuals.upsert_light(
                component,
                crate::engine::graphics::visual_world::VisualLight {
                    light_type: 2,
                    position_ws,
                    intensity: light.intensity,
                    distance: 0.0,
                    color,
                    ..Default::default()
                },
            );
            return;
        }

        if let Some(light) = world.get_component_by_id_as::<SpotLightComponent>(component) {
            visuals.upsert_light(
                component,
                Self::visual_spot_light(world, component, position_ws, light),
            );
            return;
        }

        if let Some(light) = world.get_component_by_id_as::<TubeLightComponent>(component) {
            visuals.upsert_light(
                component,
                crate::engine::graphics::visual_world::VisualLight {
                    light_type: 4,
                    position_ws,
                    intensity: light.intensity,
                    distance: light.distance,
                    color: light.color,
                    direction_ws: Self::tube_half_segment(world, component, light.length),
                    wave: [light.frequency, light.phase],
                    ..Default::default()
                },
            );
        }
    }

    pub fn register_ambient_light(
        &mut self,
        world: &mut World,
        visuals: &mut VisualWorld,
        component: ComponentId,
    ) {
        let Some(ambient) = world.get_component_by_id_as::<AmbientLightComponent>(component) else {
            return;
        };

        // Color driven by an immediate child ColorComponent; falls back to ambient.rgb.
        let rgb = world
            .children_of(component)
            .iter()
            .find_map(|&ch| {
                world
                    .get_component_by_id_as::<ColorComponent>(ch)
                    .map(|c| [c.rgba[0], c.rgba[1], c.rgba[2]])
            })
            .unwrap_or(ambient.rgb);

        // Global state: last registered wins.
        visuals.set_ambient_light(rgb);
    }

    /// Called when a TransformComponent changes.
    ///
    /// Updates the registered lights strictly below `component` in
    /// `VisualWorld`. Uses the ancestor index instead of walking the subtree.
    pub fn transform_changed(
        &mut self,
        world: &mut World,
        visuals: &mut VisualWorld,
        component: ComponentId,
    ) {
        if self.lights.is_empty() || super::transform_deferral::matrices_only() {
            return;
        }
        let Self { lights, below } = self;
        let current = below.refresh(
            world,
            || {
                lights.retain(|&light| world.get_component_record(light).is_some());
                lights
                    .iter()
                    .map(|&light| (light, vec![light]))
                    .collect::<Vec<_>>()
            },
            false,
        );
        if current {
            for &light in below.keys_below(component) {
                Self::refresh_light(world, visuals, light);
            }
            return;
        }
        // Stale index after this frame's rebuild: walk the subtree.
        let mut stack = vec![component];
        while let Some(node) = stack.pop() {
            for &child in world.children_of(node) {
                stack.push(child);
                if lights.contains(&child) {
                    Self::refresh_light(world, visuals, child);
                }
            }
        }
    }

    /// Allow the light index one rebuild this frame.
    pub fn begin_frame(&mut self) {
        self.below.begin_frame();
    }
}

impl System for LightSystem {
    fn tick(
        &mut self,
        _world: &mut World,
        _visuals: &mut VisualWorld,
        _input: &InputState,
        _dt_sec: f32,
    ) {
        // No-op for now.
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::ecs::component::TransformComponent;

    fn set_world_translation(world: &mut World, id: ComponentId, translation: [f32; 3]) {
        let transform = world
            .get_component_by_id_as_mut::<TransformComponent>(id)
            .unwrap();
        transform.transform.matrix_world_mut()[3][..3].copy_from_slice(&translation);
    }

    #[test]
    fn transform_change_updates_only_registered_lights_below_it() {
        let mut world = World::default();
        let mut visuals = VisualWorld::default();
        let root = world.add_component(TransformComponent::new());
        let holder = world.add_component(TransformComponent::new());
        let lamp = world.add_component(PointLightComponent::new());
        let other = world.add_component(TransformComponent::new());
        world.add_child(root, holder).unwrap();
        world.add_child(holder, lamp).unwrap();
        let mut lights = LightSystem::new();
        lights.register_light(&mut world, &mut visuals, lamp);
        let position = |visuals: &VisualWorld| visuals.lights()[0].position_ws;
        assert_eq!(position(&visuals), [0.0; 3]);

        set_world_translation(&mut world, holder, [1.0, 2.0, 3.0]);
        lights.transform_changed(&mut world, &mut visuals, other);
        assert_eq!(position(&visuals), [0.0; 3]);
        lights.transform_changed(&mut world, &mut visuals, root);
        assert_eq!(position(&visuals), [1.0, 2.0, 3.0]);

        // A reparent goes into the topology log, which the index patches from.
        world.set_parent(holder, Some(other)).unwrap();
        set_world_translation(&mut world, holder, [4.0, 5.0, 6.0]);
        lights.transform_changed(&mut world, &mut visuals, root);
        assert_eq!(position(&visuals), [1.0, 2.0, 3.0]);
        lights.transform_changed(&mut world, &mut visuals, other);
        assert_eq!(position(&visuals), [4.0, 5.0, 6.0]);
    }

    #[test]
    fn lights_under_a_hidden_subtree_leave_the_drawn_lights() {
        let mut world = World::default();
        let mut visuals = VisualWorld::default();
        let room = world.add_component(TransformComponent::new());
        let lamp = world.add_component(PointLightComponent::new());
        let hall_lamp = world.add_component(PointLightComponent::new());
        world.add_child(room, lamp).unwrap();
        let mut lights = LightSystem::new();
        lights.register_light(&mut world, &mut visuals, lamp);
        lights.register_light(&mut world, &mut visuals, hall_lamp);
        assert_eq!(visuals.drawn_lights().count(), 2);

        visuals.take_lights_dirty();
        visuals.set_hidden_components([room, lamp].into_iter().collect());
        assert!(visuals.lights_dirty());
        assert_eq!(visuals.lights().len(), 2);
        assert_eq!(visuals.drawn_lights().count(), 1);

        visuals.set_hidden_components(std::collections::HashSet::new());
        assert_eq!(visuals.drawn_lights().count(), 2);
    }
}
