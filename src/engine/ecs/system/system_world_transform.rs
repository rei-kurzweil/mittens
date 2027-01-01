//! Transform change dispatch: world matrices, lights, skinning and BVH refits
//! after a transform write, one call or a batch.
//! See docs/bugs/transform-change-fan-out.md.
use super::system_world::SystemWorld;
use crate::engine::ecs::{ComponentId, World};
use crate::engine::graphics::VisualWorld;

impl SystemWorld {
    /// Called when a TransformComponent changes.
    #[track_caller]
    pub fn transform_changed(
        &mut self,
        world: &mut World,
        visuals: &mut VisualWorld,
        component: ComponentId,
    ) {
        self.transform_changed_from(world, visuals, component, std::panic::Location::caller());
    }

    /// `transform_changed` for components that were all written before any of
    /// them is read back, such as the roots one system moved this step.
    ///
    /// A component whose ancestor is also in the batch is skipped when that
    /// ancestor's propagation already covers everything its own call would:
    /// both are plain transforms (no operator component), every node between
    /// them is a plain transform, and it has no inverse-local dependents.
    /// Transform-parent followers need no check: they are indexed under every
    /// ancestor of their target, so the ancestor's call refreshes them.
    #[track_caller]
    pub fn transform_changed_batch(
        &mut self,
        world: &mut World,
        visuals: &mut VisualWorld,
        components: impl IntoIterator<Item = ComponentId>,
    ) {
        let site = std::panic::Location::caller();
        let components: Vec<ComponentId> = components.into_iter().collect();
        let batch: std::collections::HashSet<ComponentId> = components.iter().copied().collect();
        let mut done = std::collections::HashSet::with_capacity(components.len());
        let mut skipped = 0;
        for component in components {
            if !done.insert(component) || self.covered_by_batch_ancestor(world, component, &batch)
            {
                skipped += 1;
                continue;
            }
            self.transform_changed_from(world, visuals, component, site);
        }
        crate::engine::update_cpu_profile::transform_count(
            crate::engine::update_cpu_profile::TransformCount::BatchSkipped,
            skipped,
        );
    }

    fn covered_by_batch_ancestor(
        &self,
        world: &World,
        component: ComponentId,
        batch: &std::collections::HashSet<ComponentId>,
    ) -> bool {
        let plain_transform = |id| {
            use crate::engine::ecs::component::{TransformComponent, TransformOperatorComponent};
            world.get_component_by_id_as::<TransformComponent>(id).is_some()
                && world
                    .get_component_by_id_as::<TransformOperatorComponent>(id)
                    .is_none()
        };
        if batch.len() < 2
            || !plain_transform(component)
            || !self
                .transform_operator
                .inverse_local_dependents(component)
                .is_empty()
        {
            return false;
        }
        let mut node = component;
        while let Some(parent) = world.parent_of(node) {
            if !plain_transform(parent) {
                return false;
            }
            if batch.contains(&parent) {
                return true;
            }
            node = parent;
        }
        false
    }

    fn transform_changed_from(
        &mut self,
        world: &mut World,
        visuals: &mut VisualWorld,
        component: ComponentId,
        site: &'static std::panic::Location<'static>,
    ) {
        crate::engine::update_cpu_profile::transform_count(
            crate::engine::update_cpu_profile::TransformCount::Changes,
            1,
        );
        let started = crate::engine::update_cpu_profile::transform_change_begin();
        let matrices_only = super::transform_deferral::matrices_only();
        if matrices_only {
            super::transform_deferral::record(component);
        }
        self.transform.transform_changed(
            world,
            visuals,
            super::transform_deferral::held_top(world, component),
            &mut self.transform_operator,
            &mut self.camera,
            &mut self.light,
        );

        if matrices_only {
            crate::engine::update_cpu_profile::transform_change_site(site, started, world, component);
            return;
        }
        // Any transform changes can affect joint world matrices for skinning.
        // Let SkinnedMeshSystem lazily recompute only affected rigs.
        self.skinned_mesh
            .transform_subtree_changed(&*world, component);

        // Transform propagation may move many renderables and zones in the
        // subtree. Queue a BVH refit for them (applied after command flush),
        // from the transform tree's list when it can serve `component`.
        match self.transform.bvh_targets_at_or_below(world, component) {
            Some((own, below)) => self.bvh.queue_moved_targets(
                world,
                component,
                own.into_iter().chain(below.iter().copied()),
            ),
            None => self.bvh.queue_transform_subtree(world, component),
        }
        crate::engine::update_cpu_profile::transform_change_site(site, started, world, component);
    }
}

#[cfg(test)]
mod tests {
    use crate::engine::ecs::World;
    use crate::engine::ecs::component::TransformComponent;
    use crate::engine::ecs::system::{SystemWorld, TransformSystem};
    use crate::engine::graphics::VisualWorld;

    #[test]
    fn batch_matches_separate_calls_with_descendants_listed_first() {
        let run = |batched: bool| {
            let mut world = World::default();
            let mut systems = SystemWorld::default();
            let mut visuals = VisualWorld::default();
            let mut at = |x, y, z| {
                world.add_component(TransformComponent::new().with_position(x, y, z))
            };
            let [root, mid, tip, other] =
                [at(1.0, 0.0, 0.0), at(0.0, 2.0, 0.0), at(0.0, 0.0, 3.0), at(5.0, 0.0, 0.0)];
            world.add_child(root, mid).unwrap();
            world.add_child(mid, tip).unwrap();
            let order = [tip, other, root, mid, tip];
            if batched {
                systems.transform_changed_batch(&mut world, &mut visuals, order);
            } else {
                for id in order {
                    systems.transform_changed(&mut world, &mut visuals, id);
                }
            }
            [tip, mid, other].map(|id| TransformSystem::world_position(&world, id).unwrap())
        };
        assert_eq!(run(true), run(false));
        assert_eq!(run(true)[0], [1.0, 2.0, 3.0]);
    }

    /// The pickup's wheels jumped to the world's origin when a spring wrote one
    /// while the truck stood still.
    #[test]
    fn a_write_directly_under_an_operator_leaves_it_where_the_operator_put_it() {
        use crate::engine::ecs::component::TransformOperatorComponent;
        use crate::engine::graphics::primitives::Transform;
        let mut world = World::default();
        let mut systems = SystemWorld::default();
        let mut visuals = VisualWorld::default();
        let root = world.add_component(TransformComponent::new().with_position(3.0, 1.0, 0.0));
        let fork = world.add_component(TransformOperatorComponent::fork_trs());
        let hub = world.add_component(TransformComponent::new());
        let wheel = world.add_component(TransformComponent::new());
        world.add_child(root, fork).unwrap();
        world.add_child(fork, hub).unwrap();
        world.add_child(hub, wheel).unwrap();
        systems.transform_changed(&mut world, &mut visuals, root);
        systems.update_transform(&mut world, &mut visuals, hub, Transform::default());
        assert_eq!(TransformSystem::world_position(&world, wheel).unwrap(), [3.0, 1.0, 0.0]);
    }

    #[test]
    fn a_step_barrier_holds_its_parts_until_the_steps_are_done() {
        use crate::engine::ecs::component::{
            CollidableComponent, CollisionContextComponent, ZoneComponent,
        };
        use crate::engine::ecs::system::transform_deferral;
        let mut world = World::default();
        let mut systems = SystemWorld::default();
        let mut visuals = VisualWorld::default();
        let mut at =
            |x, y, z| world.add_component(TransformComponent::new().with_position(x, y, z));
        let [car, wall, tip, sliding] =
            [at(0.0, 0.0, 0.0), at(0.0, 1.0, 0.0), at(0.0, 0.0, 1.0), at(0.0, 0.0, 2.0)];
        let context = world.add_component(CollisionContextComponent::new().step_barrier(true));
        let zone = world.add_component(ZoneComponent::sphere(0.1));
        let slider = world.add_component(CollidableComponent::slide());
        for (parent, child) in [
            (car, context),
            (context, wall),
            (wall, tip),
            (context, sliding),
            (sliding, zone),
            (zone, slider),
        ] {
            world.add_child(parent, child).unwrap();
        }
        systems.transform_changed(&mut world, &mut visuals, car);
        let set = |world: &mut World, id, translation| {
            let component = world.get_component_by_id_as_mut::<TransformComponent>(id).unwrap();
            component.transform.translation = translation;
            component.transform.recompute_model();
        };
        let position = |world: &World, id| TransformSystem::world_position(world, id).unwrap();

        transform_deferral::defer_visuals();
        transform_deferral::hold_barriers(true);
        set(&mut world, car, [5.0, 0.0, 0.0]);
        systems.transform_changed_batch(&mut world, &mut visuals, [car]);
        assert_eq!(position(&world, car), [5.0, 0.0, 0.0]);
        assert_eq!(position(&world, tip), [0.0, 1.0, 1.0], "a held part waits");
        assert_eq!(position(&world, sliding), [5.0, 0.0, 2.0], "a sliding body does not");
        // A write below a held part starts from the car's current place.
        set(&mut world, tip, [0.0, 0.0, 3.0]);
        systems.transform_changed(&mut world, &mut visuals, tip);
        assert_eq!(position(&world, tip), [5.0, 1.0, 3.0]);
        set(&mut world, car, [6.0, 0.0, 0.0]);
        systems.transform_changed_batch(&mut world, &mut visuals, [car]);

        let moved = transform_deferral::finish();
        assert!(!transform_deferral::holding());
        systems.transform_changed_batch(&mut world, &mut visuals, moved);
        assert_eq!(position(&world, wall), [6.0, 1.0, 0.0]);
        assert_eq!(position(&world, tip), [6.0, 1.0, 3.0]);
        assert_eq!(position(&world, sliding), [6.0, 0.0, 2.0]);
        transform_deferral::settled();
    }

    /// A car whose wall rides behind a step barrier: after held steps the
    /// contact index has only what's outside the barrier to look at, and
    /// still sees the wall when it moves in the car.
    #[test]
    fn parts_that_rode_their_context_are_not_rechecked_after_held_steps() {
        use crate::engine::ecs::component::{
            CollidableComponent, CollisionContextComponent, ZoneComponent,
        };
        use crate::engine::ecs::system::collidable_bvh::CollidableBvh;
        use crate::engine::ecs::system::transform_deferral;
        let mut world = World::default();
        let mut systems = SystemWorld::default();
        let mut visuals = VisualWorld::default();
        let car = world.add_component(TransformComponent::new());
        let context = world.add_component(CollisionContextComponent::new().step_barrier(true));
        world.add_child(car, context).unwrap();
        let mut part = |parent, x| {
            let frame = world.add_component(TransformComponent::new().with_position(x, 0.0, 0.0));
            let zone = world.add_component(ZoneComponent::cube([0.5; 3]));
            let collider = world.add_component(CollidableComponent::static_());
            world.add_child(parent, frame).unwrap();
            world.add_child(frame, zone).unwrap();
            world.add_child(zone, collider).unwrap();
            frame
        };
        let wall = part(context, 1.0);
        let _step_plate = part(car, 2.0);
        systems.transform_changed(&mut world, &mut visuals, car);
        let mut local = CollidableBvh::with_contexts();
        let mut in_world = CollidableBvh::default();
        local.sync(&world);
        in_world.sync(&world);
        let set = |world: &mut World, id, translation| {
            let component = world.get_component_by_id_as_mut::<TransformComponent>(id).unwrap();
            component.transform.translation = translation;
            component.transform.recompute_model();
        };

        transform_deferral::defer_visuals();
        transform_deferral::hold_barriers(true);
        set(&mut world, car, [5.0, 0.0, 0.0]);
        systems.transform_changed_batch(&mut world, &mut visuals, [car]);
        local.sync(&world);
        let moved = transform_deferral::finish();
        systems.transform_changed_batch(&mut world, &mut visuals, moved);
        transform_deferral::settled();
        assert_eq!(TransformSystem::world_position(&world, wall).unwrap(), [6.0, 0.0, 0.0]);

        let posed = local.posed;
        local.sync(&world);
        assert_eq!(local.posed - posed, 1, "only the plate outside the barrier");
        let posed = in_world.posed;
        in_world.sync(&world);
        assert_eq!(in_world.posed - posed, 2, "a world index follows both");

        set(&mut world, wall, [1.0, 2.0, 0.0]);
        systems.transform_changed(&mut world, &mut visuals, wall);
        let posed = local.posed;
        local.sync(&world);
        assert_eq!(local.posed - posed, 1, "the wall moved in its car");
    }
}
