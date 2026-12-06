use std::collections::{BTreeMap, HashMap};

use super::static_contact_system::movement_target;
use super::{AttachmentSystem, zone_query};
use crate::engine::ecs::component::{CollidableComponent, CollidableMode, ZoneComponent};
use crate::engine::ecs::{ComponentId, EventSignal, SignalEmitter, World};

/// Opt-in overlap observation with downward capsule/box crossing detection. Sensors never apply contact response.
#[derive(Debug, Default)]
pub struct ZoneObservationSystem {
    previous_centers: HashMap<ComponentId, [f32; 3]>,
    overlaps: BTreeMap<(ComponentId, ComponentId), (ComponentId, ComponentId, [f32; 3])>,
}

impl ZoneObservationSystem {
    /// A teleport is a discontinuity, not a sweep through intervening sensors.
    pub(crate) fn forget_target(&mut self, world: &World, target: ComponentId) {
        self.previous_centers.retain(|zone, _| {
            !world
                .children_of(*zone)
                .iter()
                .any(|id| movement_target(world, *id, *zone) == Some(target))
        });
    }

    pub fn tick(&mut self, world: &World, mounts: &AttachmentSystem, emit: &mut dyn SignalEmitter) {
        let sensors: Vec<_> = world
            .ids_of::<ZoneComponent>()
            .filter(|id| {
                world
                    .get_component_by_id_as::<ZoneComponent>(*id)
                    .is_some_and(|zone| zone.enabled && zone.events_enabled)
            })
            .collect();
        if sensors.is_empty() {
            self.overlaps.clear();
            self.previous_centers.clear();
            return;
        }
        let movers: Vec<_> = world
            .ids_of::<CollidableComponent>()
            .filter_map(|id| {
                let collidable = world.get_component_by_id_as::<CollidableComponent>(id)?;
                if !collidable.enabled
                    || matches!(collidable.mode, CollidableMode::Static | CollidableMode::Obstacle)
                {
                    return None;
                }
                let zone = world.parent_of(id)?;
                if !world
                    .get_component_by_id_as::<ZoneComponent>(zone)
                    .is_some_and(|z| z.enabled)
                {
                    return None;
                }
                let target = movement_target(world, id, zone)?;
                (collidable.mode == CollidableMode::Sensor
                    || !mounts.is_movement_root_mounted(world, target))
                .then_some((id, zone, target))
            })
            .collect();
        let mut centers = HashMap::new();
        for &(_, zone, _) in &movers {
            if let Some(center) = world
                .get_component_by_id_as::<ZoneComponent>(zone)
                .and_then(|z| zone_query::resolve_zone_frame(world, zone, z).ok())
                .and_then(|frame| super::TransformSystem::world_position(world, frame))
            {
                centers.insert(zone, center);
            }
        }
        // World bounds, once per zone: a pair is tested only when the sensor's
        // bounds meet the mover's, swept from where it was last tick. Zones
        // without bounds (disabled, unresolved frames) fail both tests anyway.
        let mut bounds: HashMap<ComponentId, Option<([f32; 3], [f32; 3])>> = HashMap::new();
        let mut bounds_of = |zone: ComponentId| {
            *bounds.entry(zone).or_insert_with(|| {
                zone_query::zone_shape_frame(world, zone)
                    .ok()
                    .map(|(shape, frame)| super::collision_geometry::transformed_aabb(shape, frame))
            })
        };
        let mover_bounds: Vec<_> = movers
            .iter()
            .map(|&(_, zone, _)| {
                let (mut min, mut max) = bounds_of(zone)?;
                if let (Some(previous), Some(now)) =
                    (self.previous_centers.get(&zone), centers.get(&zone))
                {
                    for axis in 0..3 {
                        let shift = previous[axis] - now[axis];
                        min[axis] = min[axis].min(min[axis] + shift);
                        max[axis] = max[axis].max(max[axis] + shift);
                    }
                }
                Some((min, max))
            })
            .collect();
        const MARGIN: f32 = 1e-3;
        let mut current = BTreeMap::new();
        let sensor_count = sensors.len();
        let mut pairs = 0usize;
        for sensor in sensors {
            let Some((sensor_min, sensor_max)) = bounds_of(sensor) else {
                continue;
            };
            for (&(collidable, other_zone, movement_target), mover) in movers.iter().zip(&mover_bounds) {
                if sensor == other_zone {
                    continue;
                }
                let Some((min, max)) = mover else { continue };
                if !(0..3).all(|axis| {
                    min[axis] <= sensor_max[axis] + MARGIN && sensor_min[axis] <= max[axis] + MARGIN
                }) {
                    continue;
                }
                pairs += 1;
                let overlaps = zone_query::overlap_zones(world, sensor, other_zone)
                    .is_ok_and(|overlap| overlap.intersects);
                let crossed = self
                    .previous_centers
                    .get(&other_zone)
                    .is_some_and(|previous| {
                        zone_query::sweep_capsule_floor(world, other_zone, sensor, *previous)
                            .is_ok_and(|hit| hit.is_some())
                    });
                if overlaps || crossed {
                    let key = (sensor, other_zone);
                    let Some(center) = world
                        .get_component_by_id_as::<ZoneComponent>(other_zone)
                        .and_then(|z| zone_query::resolve_zone_frame(world, other_zone, z).ok())
                        .and_then(|frame| super::TransformSystem::world_position(world, frame))
                    else {
                        continue;
                    };
                    let Some(target) = world.get_component_by_id_as::<crate::engine::ecs::component::TransformComponent>(movement_target) else { continue; };
                    let local_center = super::static_contact_system::world_to_local(
                        world,
                        movement_target,
                        center,
                    );
                    let movement_target_offset =
                        std::array::from_fn(|i| target.transform.translation[i] - local_center[i]);
                    current.insert(key, (collidable, movement_target, movement_target_offset));
                    if !self.overlaps.contains_key(&key) {
                        emit.push_event(
                            sensor,
                            EventSignal::ZoneEntered {
                                zone: sensor,
                                other_zone,
                                collidable,
                                movement_target,
                                movement_target_offset,
                            },
                        );
                    }
                }
            }
        }
        // Disabled or removed participants simply retire their overlap. Exit
        // callbacks require live, enabled participants; stale handles are not delivered.
        for (&(zone, other_zone), &(collidable, movement_target, movement_target_offset)) in
            &self.overlaps
        {
            if !current.contains_key(&(zone, other_zone))
                && world
                    .get_component_by_id_as::<ZoneComponent>(zone)
                    .is_some_and(|z| z.enabled && z.events_enabled)
                && world
                    .get_component_by_id_as::<ZoneComponent>(other_zone)
                    .is_some_and(|z| z.enabled)
                && world
                    .get_component_by_id_as::<CollidableComponent>(collidable)
                    .is_some_and(|c| c.enabled)
                && world.get_component_record(movement_target).is_some()
            {
                emit.push_event(
                    zone,
                    EventSignal::ZoneExited {
                        zone,
                        other_zone,
                        collidable,
                        movement_target,
                        movement_target_offset,
                    },
                );
            }
        }
        crate::engine::frame_timings::add_zone_observation(
            sensor_count,
            movers.len(),
            pairs,
            current.len(),
        );
        self.overlaps = current;
        self.previous_centers = centers;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::ecs::component::TransformComponent;
    use crate::engine::ecs::{CommandQueue, RxWorld};

    #[test]
    fn observation_is_opt_in_and_emits_one_enter_exit_per_overlap() {
        let mut world = World::default();
        let sensor_frame = world.add_component(TransformComponent::new());
        let sensor = world.add_component(ZoneComponent::cube([2.0; 3]));
        world.add_child(sensor_frame, sensor).unwrap();
        let frame = world.add_component(TransformComponent::new());
        let mover = world.add_component(ZoneComponent::capsule_y(0.2, 0.3));
        let collidable = world.add_component(CollidableComponent::slide());
        world.add_child(frame, mover).unwrap();
        world.add_child(mover, collidable).unwrap();
        let mut system = ZoneObservationSystem::default();
        let mounts = AttachmentSystem::default();
        let mut queue = CommandQueue::new();
        let mut rx = RxWorld::default();
        system.tick(&world, &mounts, &mut queue);
        queue.drain_into_rx(&mut rx);
        assert!(rx.drain_ready_events().is_empty());
        world
            .get_component_by_id_as_mut::<ZoneComponent>(sensor)
            .unwrap()
            .events_enabled = true;
        system.tick(&world, &mounts, &mut queue);
        system.tick(&world, &mounts, &mut queue);
        queue.drain_into_rx(&mut rx);
        let events = rx.drain_ready_events();
        assert_eq!(events.len(), 1);
        assert!(
            matches!(events[0].event, Some(EventSignal::ZoneEntered { zone, other_zone, movement_target, .. }) if zone == sensor && other_zone == mover && movement_target == frame)
        );
        let t = world
            .get_component_by_id_as_mut::<TransformComponent>(frame)
            .unwrap();
        t.transform.matrix_world_mut()[3][0] = 5.0;
        system.tick(&world, &mounts, &mut queue);
        system.tick(&world, &mounts, &mut queue);
        queue.drain_into_rx(&mut rx);
        let events = rx.drain_ready_events();
        assert_eq!(events.len(), 1);
        assert!(matches!(
            events[0].event,
            Some(EventSignal::ZoneExited { .. })
        ));
        world
            .get_component_by_id_as_mut::<TransformComponent>(frame)
            .unwrap()
            .transform
            .matrix_world_mut()[3][0] = 0.0;
        system.tick(&world, &mounts, &mut queue);
        queue.drain_into_rx(&mut rx);
        assert!(matches!(
            rx.drain_ready_events()[0].event,
            Some(EventSignal::ZoneEntered { .. })
        ));
        world
            .get_component_by_id_as_mut::<ZoneComponent>(sensor)
            .unwrap()
            .enabled = false;
        system.tick(&world, &mounts, &mut queue);
        queue.drain_into_rx(&mut rx);
        assert!(rx.drain_ready_events().is_empty());
        world
            .get_component_by_id_as_mut::<ZoneComponent>(sensor)
            .unwrap()
            .enabled = true;
        system.tick(&world, &mounts, &mut queue);
        queue.drain_into_rx(&mut rx);
        rx.drain_ready_events();
        system.forget_target(&world, frame);
        world
            .get_component_by_id_as_mut::<TransformComponent>(frame)
            .unwrap()
            .transform
            .matrix_world_mut()[3][1] = -100.0;
        system.tick(&world, &mounts, &mut queue);
        queue.drain_into_rx(&mut rx);
        let events = rx.drain_ready_events();
        assert_eq!(events.len(), 1);
        assert!(
            matches!(events[0].event, Some(EventSignal::ZoneExited { .. })),
            "teleport must not sweep across the sensor"
        );
    }
}
