use crate::engine::ecs::component::{
    CombineMeshComponent, DamageComponent, DestroyableComponent, ZoneComponent,
};
use crate::engine::ecs::{CommandQueue, RxWorld, World};
use crate::engine::graphics::RenderAssets;

#[test]
fn pool_interior_cuts_walls_and_breaks_fixtures_but_keeps_deck_and_water() {
    use super::rocket_motion_tests::Uploader;
    use crate::engine::Universe;
    use crate::engine::ecs::system::TransformSystem;

    let mut scene = Universe::new(World::default());
    scene
        .load_mms_source_at_path(
            r#"
        import { indoor_pool } from "../assets/components/rooms/indoor-pool.mms"
        indoor_pool([0.0, 0.0, 0.0], 8.2, 10.6, 3.5, 8.0, true, true)
        "#,
            "examples/_pool_destruction_test.mms",
        )
        .unwrap();
    let mut uploader = Uploader::default();
    let mut tick = |scene: &mut Universe| {
        scene.update(1.0 / 60.0, &Default::default());
        scene.systems.prepare_render(
            &mut scene.world,
            &mut scene.visuals,
            &mut scene.render_assets,
            &mut uploader,
            &mut scene.command_queue,
        );
    };
    let named = |scene: &Universe, label| {
        scene
            .world
            .all_components()
            .find(|&id| scene.world.component_label(id) == Some(label))
            .unwrap()
    };
    let damage = |scene: &mut Universe, position, radius, amount| {
        scene.world.add_component(DamageComponent {
            position,
            radius,
            amount,
            blast: None,
            dent: None,
            ragdoll_push: None,
            carve: None,
        });
    };
    tick(&mut scene);
    let water = named(&scene, "pool_water_surface");
    let mut floor_zones = Vec::new();
    for label in ["pool_deck", "pool_basin_floor"] {
        let floor = named(&scene, label);
        assert!(scene.world.find_component(floor, "destroyable").is_none());
        floor_zones.extend(scene.world.find_all_components(floor, "zone"));
    }
    assert_eq!(floor_zones.len(), 5);
    let slide = named(&scene, "pool_slide_assembly");
    let ladder = named(&scene, "pool_access_ladder");
    let fixture = named(&scene, "pool_window_fixture");
    let panel = named(&scene, "slide_wall_collision");
    let panel_position = TransformSystem::world_position(&scene.world, panel).unwrap();
    let fixture_position = TransformSystem::world_position(&scene.world, fixture).unwrap();
    let lamp_count = scene.visuals.lights().len();

    damage(&mut scene, [-2.5, 0.0, 2.0], 0.22, 9.0);
    damage(&mut scene, [0.5, -1.4, 5.0], 0.22, 9.0);
    damage(&mut scene, [0.5, -0.12, 5.0], 0.22, 9.0);
    tick(&mut scene);
    assert_eq!(scene.systems.destroyable.cuts, 0);
    assert!(scene.world.get_component_record(water).is_some());

    damage(&mut scene, fixture_position, 0.15, 3.0);
    damage(&mut scene, panel_position, 0.15, 3.0);
    tick(&mut scene);
    assert!(scene.world.get_component_record(fixture).is_none());
    assert_eq!(scene.visuals.lights().len(), lamp_count - 1);
    assert!(scene.world.get_component_record(slide).is_some());
    damage(&mut scene, panel_position, 0.15, 3.0);
    tick(&mut scene);
    assert!(scene.world.get_component_record(slide).is_none());
    assert!(scene.world.get_component_record(panel).is_none());
    assert!(scene.world.get_component_record(ladder).is_some());

    damage(&mut scene, [0.5, 1.2, 10.68], 0.28, 9.0);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while scene.systems.destroyable.cuts == 0 {
        tick(&mut scene);
        assert!(
            std::time::Instant::now() < deadline,
            "pool wall cut did not finish"
        );
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    assert!(scene.world.get_component_record(water).is_some());
    assert!(
        floor_zones
            .iter()
            .all(|&zone| scene.world.get_component_record(zone).is_some())
    );
}

#[test]
fn destruction_bindings_validate_and_sakura_cans_remain_indestructible() {
    let (mut world, mut rx, mut queue, mut assets) = (
        World::default(),
        RxWorld::default(),
        CommandQueue::new(),
        RenderAssets::new(),
    );
    super::tests::start_settings_scene("T { Destroyable.threshold(4).cell_size(0.1).chunk_size(0.8) R.cube() } Damage.at(1,2,3,0.28,1)","examples/_destruction_test.mms",&mut world,&mut rx,Some(&mut assets),&mut queue).unwrap();
    assert_eq!(world.destroyable_ids().count(), 1);
    // Damage.at queues an impact; it creates no component.
    assert_eq!(world.damage_ids().count(), 0);
    let queued: Vec<DamageComponent> = world.take_queued_damage();
    assert_eq!(queued.len(), 1);
    assert_eq!(queued[0].position, [1., 2., 3.]);
    assert!(queued[0].blast.is_none());
    for (source, path) in [
        (
            include_str!("../../examples/sakura-drone-conversion.mms"),
            "examples/sakura-drone-conversion.mms",
        ),
        (
            include_str!("../../examples/sakura-drone-conversion-desktop.mms"),
            "examples/sakura-drone-conversion-desktop.mms",
        ),
    ] {
        let (mut world, mut rx, mut queue, mut assets) = (
            World::default(),
            RxWorld::default(),
            CommandQueue::new(),
            RenderAssets::new(),
        );
        super::tests::start_settings_scene(
            source,
            path,
            &mut world,
            &mut rx,
            Some(&mut assets),
            &mut queue,
        )
        .unwrap();
        assert!(world.destroyable_ids().count() >= 10);
        // Every storey and the roof own one aggregate marker and two intact batches.
        // Each retained cube must have its own matching collider under the same frame.
        for (building, floors) in [
            ("sakura_rooftop_building", 8),
            ("sakura_west_tower_-1", 8),
            ("sakura_east_tower_1", 8),
            ("sakura_west_tower_1", 8),
            ("sakura_east_tower_0", 8),
            ("sakura_east_tower_2", 8),
            ("sakura_low_annex_west", 2),
            ("sakura_low_annex_east", 3),
            ("sakura_low_annex_south", 2),
        ] {
            for floor in 0..=floors {
                let label = if floor == floors {
                    format!("{building}_roof")
                } else {
                    format!("{building}_floor_{floor}")
                };
                let section = world
                    .all_components()
                    .find(|&id| {
                        world
                            .get_component_record(id)
                            .is_some_and(|r| r.name == label)
                    })
                    .unwrap();
                assert_eq!(
                    world
                        .children_of(section)
                        .iter()
                        .filter(|&&id| world
                            .get_component_by_id_as::<DestroyableComponent>(id)
                            .is_some())
                        .count(),
                    1
                );
                let batches: Vec<_> = world
                    .children_of(section)
                    .iter()
                    .copied()
                    .filter(|&id| {
                        world
                            .get_component_by_id_as::<CombineMeshComponent>(id)
                            .is_some()
                    })
                    .collect();
                assert_eq!(batches.len(), 2);
                for batch in batches {
                    let sources = world.find_all_components(batch, "Renderable");
                    assert!(!sources.is_empty());
                    for source in sources {
                        let frame = world.parent_of(source).unwrap();
                        assert_eq!(
                            world
                                .children_of(frame)
                                .iter()
                                .filter(|&&id| {
                                    world.get_component_by_id_as::<ZoneComponent>(id).is_some()
                                })
                                .count(),
                            1
                        );
                    }
                }
            }
        }

        for name in [
            "sakura_bench_can_1",
            "sakura_bench_can_2",
            "sakura_bench_can_3",
            "sakura_range_can_1",
            "sakura_range_can_2",
            "sakura_range_can_3",
        ] {
            let can = world
                .all_components()
                .find(|&id| {
                    world
                        .get_component_record(id)
                        .is_some_and(|n| n.name == name)
                })
                .expect("can exists");
            assert!(world.owned_subtree(can).into_iter().all(|id| {
                world
                    .get_component_by_id_as::<DestroyableComponent>(id)
                    .is_none()
            }));
        }
    }
    let (mut world, mut rx, mut queue) =
        (World::default(), RxWorld::default(), CommandQueue::new());
    assert!(
        super::tests::start_settings_scene(
            "Destroyable.threshold(-1)",
            "examples/_destruction_test.mms",
            &mut world,
            &mut rx,
            None,
            &mut queue
        )
        .is_err()
    );
}

#[test]
fn a_blast_rides_the_queued_impact_and_bad_blasts_are_rejected() {
    use crate::engine::ecs::component::{Blast, BlastableComponent};
    let (mut world, mut rx, mut queue, mut assets) = (
        World::default(),
        RxWorld::default(),
        CommandQueue::new(),
        RenderAssets::new(),
    );
    super::tests::start_settings_scene(
        "Velocity { T {} Blastable.mass(2.0).spin(0.5).tumble() {} } Damage.at(1,2,3,1.5,1).blast(6,9,8)",
        "examples/_blast_test.mms",
        &mut world,
        &mut rx,
        Some(&mut assets),
        &mut queue,
    )
    .unwrap();
    let queued = world.take_queued_damage();
    assert_eq!(queued.len(), 1);
    assert_eq!(queued[0].blast, Some(Blast::new(6., 9., 8.).unwrap()));
    let blastable = world
        .all_components()
        .find_map(|id| {
            world
                .get_component_by_id_as::<BlastableComponent>(id)
                .copied()
        })
        .unwrap();
    assert_eq!(
        (blastable.mass, blastable.spin, blastable.tumble),
        (2.0, 0.5, true)
    );
    for source in [
        "Damage.at(1,2,3,1.5,1).blast(0,9,8)",
        "Damage.at(1,2,3,1.5,1).blast(6,-1,8)",
        "Damage.at(1,2,3,1.5,1).blast(6,9,8).blast(6,9,8)",
    ] {
        let (mut world, mut rx, mut queue, mut assets) = (
            World::default(),
            RxWorld::default(),
            CommandQueue::new(),
            RenderAssets::new(),
        );
        let loaded = super::tests::start_settings_scene(
            source,
            "examples/_blast_test.mms",
            &mut world,
            &mut rx,
            Some(&mut assets),
            &mut queue,
        );
        assert!(
            loaded.is_err() || world.take_queued_damage().is_empty(),
            "{source}"
        );
    }
}
