use super::display_car_tests::wait_for_material_compilation;
use crate::engine::{
    Universe,
    ecs::{ComponentId, World, system::TransformSystem},
};

fn named(world: &World, label: &str) -> ComponentId {
    world
        .all_components()
        .find(|&id| world.component_label(id) == Some(label))
        .unwrap_or_else(|| panic!("missing {label}"))
}

#[test]
fn recharge_chevrons_switch_to_white_strips_by_track_segment() {
    let mut scene = Universe::new(World::default());
    scene
        .load_mms_source_at_path(
            r#"
            import { radio_tower_line } from "../assets/components/radio_tower_line.mms"
            let line = radio_tower_line({ name = "test_line" at = [0, 0, 0] yaw = 0.0
                length = 130.0 inside = [70.0, 95.0] run_train = false recharge = true })
            line.root
            "#,
            "examples/_radio_tower_recharge_lod_test.mms",
        )
        .unwrap();
    scene.update(1.0 / 60.0, &Default::default());
    wait_for_material_compilation(&scene.visuals);

    let levels = ["0_0", "0_1", "1_0"].map(|suffix| {
        let track = named(&scene.world, &format!("test_line_track_{suffix}_lod"));
        let recharge = format!("test_line_recharge_{suffix}");
        let center = named(&scene.world, &recharge);
        let track_position = TransformSystem::world_position(&scene.world, track).unwrap();
        let recharge_position = TransformSystem::world_position(&scene.world, center).unwrap();
        for axis in 0..3 {
            assert!((track_position[axis] - recharge_position[axis]).abs() < 0.0001);
        }
        ["near", "white"].map(|level| named(&scene.world, &format!("{recharge}_{level}")))
    });

    let visible_from = |scene: &mut Universe, z| {
        scene
            .systems
            .lod
            .tick(&mut scene.world, Some([0.0, 0.0, z]));
        levels.map(|pair| pair.map(|id| !scene.world.render_hidden_under(id)))
    };
    assert_eq!(visible_from(&mut scene, 65.0), [[true, false]; 3]);
    assert_eq!(
        visible_from(&mut scene, -30.0),
        [[true, false], [false, true], [false, true]],
    );
    assert_eq!(visible_from(&mut scene, -400.0), [[false, false]; 3]);
    assert_eq!(visible_from(&mut scene, 65.0), [[true, false]; 3]);
}
