use std::collections::{BTreeMap, HashMap};
use std::time::{Duration, Instant};

use super::static_contact_system::movement_target;
use super::{AttachmentSystem, zone_query};
use crate::engine::ecs::component::{
    CollidableComponent, CollidableMode, CollisionShape, ZoneComponent,
};
use crate::engine::ecs::{ComponentId, EventSignal, SignalEmitter, World};

/// Opt-in overlap observation with downward capsule/box crossing detection. Sensors never apply contact response.
#[derive(Debug, Default)]
pub struct ZoneObservationSystem {
    previous_centers: HashMap<ComponentId, [f32; 3]>,
    overlaps: BTreeMap<(ComponentId, ComponentId), (ComponentId, ComponentId, [f32; 3])>,
    profile: PairProfile,
}

/// With `MITTENS_PROFILE=1`: each tested pair's narrow-phase time, printed
/// once a second as the slowest pairs (by name) with the triangle-mesh
/// rebuilds those tests caused.
#[derive(Debug, Default)]
struct PairProfile {
    since: Option<Instant>,
    pairs: HashMap<(ComponentId, ComponentId), (Duration, u32)>,
}

impl PairProfile {
    fn add(&mut self, sensor: ComponentId, mover: ComponentId, time: Duration) {
        let entry = self.pairs.entry((sensor, mover)).or_default();
        entry.0 += time;
        entry.1 += 1;
    }

    fn print_if_due(&mut self, world: &World) {
        use std::sync::atomic::Ordering::Relaxed;
        let now = Instant::now();
        let since = *self.since.get_or_insert(now);
        if now.duration_since(since) < Duration::from_secs(1) {
            return;
        }
        self.since = Some(now);
        let rebuilds = super::triangle_collision::WORLD_REBUILDS.swap(0, Relaxed);
        let triangles = super::triangle_collision::WORLD_REBUILT_TRIANGLES.swap(0, Relaxed);
        let total: Duration = self.pairs.values().map(|(t, _)| *t).sum();
        let mut slowest: Vec<_> = self.pairs.drain().collect();
        slowest.sort_by(|a, b| b.1.0.cmp(&a.1.0));
        let top: Vec<String> = slowest
            .iter()
            .take(4)
            .map(|((sensor, mover), (time, count))| {
                format!(
                    "{} x {} {:.2} ms/{}",
                    named(world, *sensor),
                    named(world, *mover),
                    time.as_secs_f64() * 1000.0,
                    count
                )
            })
            .collect();
        eprintln!(
            "[Frame] zone pairs {:.2} ms/s, mesh rebuilds {rebuilds}/s ({triangles} triangles): {}",
            total.as_secs_f64() * 1000.0,
            top.join(" | ")
        );
    }
}

/// The nearest labelled ancestor's name (a zone is rarely labelled itself).
/// A zone's shape and world frame (`zone_query::zone_shape_frame`) with
/// its world bounds, resolved once per tick.
#[derive(Clone, Copy)]
struct ZoneGeometry {
    shape_frame: (CollisionShape, [[f32; 4]; 4]),
    bounds: ([f32; 3], [f32; 3]),
}

fn named(world: &World, id: ComponentId) -> String {
    let mut at = Some(id);
    for _ in 0..8 {
        let Some(current) = at else { break };
        if let Some(label) = world.component_label(current).filter(|l| !l.is_empty()) {
            return label.to_string();
        }
        at = world.parent_of(current);
    }
    format!("{id:?}")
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
        // Shape, world frame and bounds, resolved once per zone for every
        // test this tick: a pair is tested only when the sensor's bounds
        // meet the mover's, swept from where it was last tick. Zones
        // without them (disabled, unresolved frames) fail both tests anyway.
        let mut geometry: HashMap<ComponentId, Option<ZoneGeometry>> = HashMap::new();
        for zone in sensors.iter().copied().chain(movers.iter().map(|&(_, zone, _)| zone)) {
            geometry.entry(zone).or_insert_with(|| {
                zone_query::zone_shape_frame(world, zone).ok().map(|(shape, frame)| ZoneGeometry {
                    shape_frame: (shape, frame),
                    bounds: super::collision_geometry::transformed_aabb(shape, frame),
                })
            });
        }
        let geometry_of = |zone: ComponentId| geometry.get(&zone).copied().flatten();
        let mover_bounds: Vec<_> = movers
            .iter()
            .map(|&(_, zone, _)| {
                let (mut min, mut max) = geometry_of(zone)?.bounds;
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
        let profiling = crate::engine::frame_timings::profile_printing();
        for sensor in sensors {
            let Some(sensor_geometry) = geometry_of(sensor) else {
                continue;
            };
            let (sensor_min, sensor_max) = sensor_geometry.bounds;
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
                let started = profiling.then(Instant::now);
                let Some(mover_geometry) = geometry_of(other_zone) else {
                    continue;
                };
                let overlaps = zone_query::overlap_zones_with(
                    world,
                    sensor,
                    sensor_geometry.shape_frame,
                    other_zone,
                    mover_geometry.shape_frame,
                )
                .is_ok_and(|overlap| overlap.intersects);
                let crossed = self
                    .previous_centers
                    .get(&other_zone)
                    .filter(|previous| previous.iter().all(|v| v.is_finite()))
                    .is_some_and(|previous| {
                        zone_query::sweep_capsule_floor_with(
                            world,
                            other_zone,
                            mover_geometry.shape_frame,
                            sensor,
                            sensor_geometry.shape_frame,
                            *previous,
                        )
                        .is_ok_and(|hit| hit.is_some())
                    });
                if let Some(started) = started {
                    self.profile.add(sensor, other_zone, started.elapsed());
                }
                if overlaps || crossed {
                    let key = (sensor, other_zone);
                    let Some(&center) = centers.get(&other_zone) else {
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
        if profiling {
            self.profile.print_if_due(world);
        }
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
