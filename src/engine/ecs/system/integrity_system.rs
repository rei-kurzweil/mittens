//! Applies the frame's damage impacts to Integrity components: any part, cut
//! or not, loses integrity when an impact sphere reaches it, and each crossed
//! threshold emits one DataEvent on the component. Runs only on frames with
//! impacts, after the destruction system has drained them. `burn` runs each
//! frame: parts below their burn line (Integrity.burns_below) keep losing
//! integrity until they reach 0, crossing the rest of their thresholds.
use crate::engine::ecs::component::{DamageComponent, IntegrityComponent};
use crate::engine::ecs::system::TransformSystem;
use crate::engine::ecs::system::pointer_system::nearest_ancestor_transform;
use crate::engine::ecs::{EventSignal, SignalEmitter, World};

pub(crate) fn apply_damage(
    world: &mut World,
    impacts: &[DamageComponent],
    emit: &mut dyn SignalEmitter,
) {
    if !impacts.iter().any(|impact| impact.amount > 0.0) {
        return;
    }
    let parts: Vec<_> = world
        .all_components()
        .filter(|&id| {
            world
                .get_component_by_id_as::<IntegrityComponent>(id)
                .is_some_and(|integrity| integrity.enabled)
        })
        .collect();
    for part in parts {
        let Some(center) = world
            .parent_of(part)
            .and_then(|parent| nearest_ancestor_transform(world, parent))
            .and_then(|frame| TransformSystem::world_position(world, frame))
        else {
            continue;
        };
        let reach = world
            .get_component_by_id_as::<IntegrityComponent>(part)
            .map(|integrity| integrity.reach)
            .unwrap_or(0.0);
        let previous = world
            .get_component_by_id_as::<IntegrityComponent>(part)
            .unwrap()
            .fraction();
        let mut crossed = Vec::new();
        for impact in impacts {
            if impact.amount <= 0.0 {
                continue;
            }
            let distance = (0..3)
                .map(|i| (impact.position[i] - center[i]).powi(2))
                .sum::<f32>()
                .sqrt();
            if distance > reach + impact.radius {
                continue;
            }
            if let Some(integrity) = world.get_component_by_id_as_mut::<IntegrityComponent>(part)
            {
                crossed.extend(integrity.damage(impact.amount));
            }
        }
        let fraction = world
            .get_component_by_id_as::<IntegrityComponent>(part)
            .unwrap()
            .fraction();
        if fraction < previous {
            emit.push_event(
                part,
                EventSignal::DataEvent { name: "IntegrityDamaged".into(), payload: None },
            );
        }
        for name in crossed {
            emit.push_event(part, EventSignal::DataEvent { name, payload: None });
        }
    }
}

/// Burn down every part below its burn line by `dt_sec` of its rate.
pub(crate) fn burn(world: &mut World, dt_sec: f32, emit: &mut dyn SignalEmitter) {
    if !(dt_sec > 0.0) {
        return;
    }
    let burning: Vec<_> = world
        .ids_of::<IntegrityComponent>()
        .filter(|&id| {
            world
                .get_component_by_id_as::<IntegrityComponent>(id)
                .is_some_and(IntegrityComponent::burning)
        })
        .collect();
    for part in burning {
        let Some(integrity) = world.get_component_by_id_as_mut::<IntegrityComponent>(part) else {
            continue;
        };
        let Some((_, rate)) = integrity.burn else { continue };
        let crossed = integrity.damage(rate * integrity.max * dt_sec);
        for name in crossed {
            emit.push_event(part, EventSignal::DataEvent { name, payload: None });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::ecs::CommandQueue;
    use crate::engine::ecs::component::TransformComponent;

    #[test]
    fn impacts_in_reach_lower_integrity_and_cross_each_threshold_once() {
        let mut world = World::default();
        let frame = world.add_component(TransformComponent::new().with_position(1.0, 0.0, 0.0));
        let transform = world
            .get_component_by_id_as_mut::<TransformComponent>(frame)
            .unwrap();
        transform.transform.set_matrix_world(transform.transform.model);
        let mut integrity = IntegrityComponent::new();
        integrity.reach = 0.5;
        integrity.thresholds = vec![("smoking".into(), 0.5, false), ("wrecked".into(), 0.0, false)];
        let part = world.add_component(integrity);
        world.add_child(frame, part).unwrap();
        let hit = |x: f32, amount: f32| DamageComponent {
            position: [x, 0.0, 0.0],
            radius: 0.3,
            amount,
            blast: None,
            dent: None,
            ragdoll_push: None,
            carve: None,
        };
        let mut emit = CommandQueue::new();
        let fraction = |world: &World| {
            world
                .get_component_by_id_as::<IntegrityComponent>(part)
                .unwrap()
                .fraction()
        };
        // Out of reach: nothing happens.
        apply_damage(&mut world, &[hit(5.0, 60.0)], &mut emit);
        assert_eq!(fraction(&world), 1.0);
        // Two hits in reach: past half once, then to zero.
        apply_damage(&mut world, &[hit(1.2, 60.0)], &mut emit);
        assert!((fraction(&world) - 0.4).abs() < 1e-6);
        apply_damage(&mut world, &[hit(1.2, 60.0), hit(0.9, 10.0)], &mut emit);
        assert_eq!(fraction(&world), 0.0);
        let mut rx = crate::engine::ecs::RxWorld::default();
        emit.drain_into_rx(&mut rx);
        let names: Vec<String> = rx
            .drain_ready_events()
            .into_iter()
            .filter_map(|signal| match signal.event {
                Some(EventSignal::DataEvent { name, .. }) => Some(name),
                _ => None,
            })
            .collect();
        assert_eq!(names, ["IntegrityDamaged", "smoking", "IntegrityDamaged", "wrecked"]);
    }

    #[test]
    fn a_part_below_its_burn_line_burns_down_until_repaired() {
        let mut world = World::default();
        let mut integrity = IntegrityComponent::new();
        integrity.max = 100.0;
        integrity.current = 100.0;
        integrity.burn = Some((0.3, 0.1));
        integrity.thresholds = vec![("burning".into(), 0.3, false), ("wrecked".into(), 0.0, false)];
        let part = world.add_component(integrity);
        let fraction = |world: &World| {
            world
                .get_component_by_id_as::<IntegrityComponent>(part)
                .unwrap()
                .fraction()
        };
        let mut emit = CommandQueue::new();
        // Above the line nothing burns.
        burn(&mut world, 1.0, &mut emit);
        assert_eq!(fraction(&world), 1.0);
        let crossed = world
            .get_component_by_id_as_mut::<IntegrityComponent>(part)
            .unwrap()
            .damage(75.0);
        assert_eq!(crossed, ["burning"]);
        // 10% of max a second: 25 left, gone in 2.5 s.
        burn(&mut world, 1.0, &mut emit);
        assert!((fraction(&world) - 0.15).abs() < 1e-6);
        burn(&mut world, 2.0, &mut emit);
        assert_eq!(fraction(&world), 0.0);
        assert!(!world.get_component_by_id_as::<IntegrityComponent>(part).unwrap().burning());
        let mut rx = crate::engine::ecs::RxWorld::default();
        emit.drain_into_rx(&mut rx);
        let names: Vec<String> = rx
            .drain_ready_events()
            .into_iter()
            .filter_map(|signal| match signal.event {
                Some(EventSignal::DataEvent { name, .. }) => Some(name),
                _ => None,
            })
            .collect();
        assert_eq!(names, ["wrecked"]);
        // Repaired, it stops burning.
        let integrity = world.get_component_by_id_as_mut::<IntegrityComponent>(part).unwrap();
        integrity.repair();
        assert!(!integrity.burning());
    }
}
