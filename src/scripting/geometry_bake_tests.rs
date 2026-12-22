use crate::engine::Universe;
use crate::engine::ecs::system::world_raycast::raycast;
use crate::engine::ecs::{ComponentId, World};
use crate::engine::graphics::primitives::CpuMeshHandle;
use std::time::{Duration, Instant};

fn named(scene: &Universe, label: &str) -> Option<ComponentId> {
    scene
        .world
        .all_components()
        .find(|&id| scene.world.component_label(id) == Some(label))
}

fn wait_for(scene: &mut Universe, label: &str) {
    let deadline = Instant::now() + Duration::from_secs(3);
    while named(scene, label).is_none() {
        assert!(
            Instant::now() < deadline,
            "missing completion marker {label}"
        );
        scene.update(1.0 / 60.0, &Default::default());
        std::thread::sleep(Duration::from_millis(1));
    }
}

const FIXTURE: &str = r##"
    let shell = T { name = "fixture_shell" }
    shell
    let faces = ["fixture_panels", "fixture_panels", "fixture_panels", "fixture_panels", "fixture_panels", "fixture_panels"]
    let options = {
        boxes = [
            { min = [-4.0, 0.0, -4.0] max = [4.0, 1.0, 4.0] faces = faces },
            { min = [-1.0, 0.5, -1.0] max = [1.0, 3.0, 1.0] faces = faces },
        ]
        openings = [{ axis = 0 plane = -4.0 rect = [0.0, 0.8, -1.0, 1.0] }]
        surfaces = { fixture_panels = { uv_x = true } }
    }
"##;

#[test]
fn geometry_bake_host_calls_preserve_openings_and_shade_four_rounded_corners() {
    let mut scene = Universe::new(World::default());
    scene
        .load_mms_source_at_path(
            &format!(
                "{FIXTURE}{}",
                r#"
        on(shell, "DataEvent", fn(event) {
            if event == "BoxShellReady" {
                T { name = "fixture_shell_ready" }
                Geometry.bake_vertex_ao(shell, { width = 1.1 channel = "uv_x" })
            }
            if event == "VertexAoReady" { T { name = "fixture_ao_ready" } }
        })
        Geometry.box_shell(shell, options)
    "#
            ),
            "examples/_geometry_bake_test.mms",
        )
        .unwrap();

    wait_for(&mut scene, "fixture_shell_ready");
    let panels = named(&scene, "fixture_panels").unwrap();
    let collisions: Vec<_> = scene
        .world
        .ids_of::<crate::engine::ecs::component::ZoneComponent>()
        .collect();
    let opening = |scene: &Universe| raycast(&scene.world, [-5.0, 0.4, 0.0], [1.0, 0.0, 0.0], 1.5);
    assert!(opening(&scene).is_none());
    assert!(raycast(&scene.world, [-5.0, 0.4, 2.0], [1.0, 0.0, 0.0], 1.5).is_some());

    wait_for(&mut scene, "fixture_ao_ready");
    assert_eq!(named(&scene, "fixture_panels"), Some(panels));
    assert_eq!(
        scene
            .world
            .ids_of::<crate::engine::ecs::component::ZoneComponent>()
            .collect::<Vec<_>>(),
        collisions
    );
    assert!(opening(&scene).is_none());
    for x in [-1.55, 1.55] {
        for z in [-1.55, 1.55] {
            assert!(
                (0..scene.render_assets.cpu_mesh_count())
                    .filter_map(|i| scene.render_assets.cpu_mesh(CpuMeshHandle(i as u32)))
                    .flat_map(|mesh| &mesh.vertices)
                    .any(|v| (v.pos[0] - x).abs() < 1e-4
                        && (v.pos[1] - 1.0).abs() < 1e-4
                        && (v.pos[2] - z).abs() < 1e-4
                        && (v.uv[0] - (1.0 - std::f32::consts::FRAC_1_SQRT_2)).abs() < 1e-4),
                "missing diagonal sample at ({x}, {z})"
            );
        }
    }
}

#[test]
fn geometry_bake_reuses_a_material_across_shell_surfaces_and_authored_meshes() {
    let mut scene = Universe::new(World::default());
    scene
        .load_mms_source_at_path(
            r#"
        import { anime_surface } from "../assets/components/materials/anime_surface.mms"
        let material = anime_surface()
        T.position(5.0, 0.0, 0.0) { R.cube() { material } }
        T.position(7.0, 0.0, 0.0) { R.cube() { material } }
        let shell = T { name = "shared_material_shell" }
        shell
        Geometry.box_shell(shell, {
            boxes = [{
                min = [0, 0, 0] max = [1, 1, 1]
                faces = ["wall", "wall", "wall", "floor", "wall", "wall"]
            }]
            surfaces = { floor = { material = material }, wall = { material = material } }
        })
        "#,
            "examples/_geometry_bake_shared_material_test.mms",
        )
        .unwrap();

    super::display_car_tests::wait_for_material_compilation(&scene.visuals);
    wait_for(&mut scene, "floor");
    assert!(named(&scene, "wall").is_some());
}

#[test]
fn geometry_bake_discards_superseded_jobs_and_removed_owners() {
    let mut scene = Universe::new(World::default());
    scene
        .load_mms_source_at_path(
            &format!(
                "{FIXTURE}{}",
                r#"
        let removed = T { name = "removed_shell" }
        removed
        Geometry.box_shell(removed, options)
        removed.remove_subtree()
        Geometry.box_shell(shell, options)
        let small_faces = ["newest", "newest", "newest", "newest", "newest", "newest"]
        Geometry.box_shell(shell, {
            boxes = [{ min = [0.0, 0.0, 0.0] max = [1.0, 1.0, 1.0] faces = small_faces }]
            surfaces = { newest = {} }
        })
    "#
            ),
            "examples/_geometry_bake_replace_test.mms",
        )
        .unwrap();
    wait_for(&mut scene, "newest");
    assert!(named(&scene, "fixture_panels").is_none());
    assert!(named(&scene, "removed_shell").is_none());
}

#[test]
fn geometry_bake_rejects_inverted_bounds_before_publishing_a_shell() {
    let mut scene = Universe::new(World::default());
    let error = scene.load_mms_source_at_path(
        r#"
        let owner = T {}
        owner
        Geometry.box_shell(owner, {
            boxes = [{ min = [1, 0, 0] max = [0, 1, 1] faces = ["wall", "wall", "wall", "wall", "wall", "wall"] }]
            surfaces = { wall = {} }
        })
        "#,
        "examples/_geometry_bake_invalid_test.mms",
    ).err().expect("invalid box bounds should fail the host call");
    assert!(
        error.contains("box.min coordinate must be smaller"),
        "{error}"
    );
    assert!(named(&scene, "wall").is_none());
}
