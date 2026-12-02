use crate::engine::graphics::{CpuMesh, MeshHandle, MeshUploader, TextureHandle, TextureUploader};
#[derive(Default)]
pub(super) struct Uploader(u32);
impl MeshUploader for Uploader {
    fn upload_mesh(&mut self, _: &CpuMesh) -> Result<MeshHandle, Box<dyn std::error::Error>> {
        self.0 += 1;
        Ok(MeshHandle(self.0))
    }
}
impl TextureUploader for Uploader {
    fn upload_texture_bc7(
        &mut self,
        _: &[u8],
        _: u32,
        _: u32,
        _: bool,
    ) -> Result<TextureHandle, Box<dyn std::error::Error>> {
        Ok(TextureHandle(0))
    }
    fn upload_texture_rgba8(
        &mut self,
        _: &[u8],
        _: u32,
        _: u32,
    ) -> Result<TextureHandle, Box<dyn std::error::Error>> {
        Ok(TextureHandle(0))
    }
}
use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};
#[derive(Default)]
pub(super) struct TestClock(AtomicU64);
impl TestClock {
    pub(super) fn advance_frames(&self, frames: u64) {
        self.0.fetch_add(frames, Ordering::Relaxed);
    }
}

impl crate::engine::ecs::system::ClockDriver for TestClock {
    fn name(&self) -> &'static str {
        "rocket-test"
    }
    fn time_now_sec(&self) -> f64 {
        self.0.load(Ordering::Relaxed) as f64 / 120.0
    }
}
pub(super) fn advance(scene: &mut crate::engine::Universe, clock: &TestClock) {
    clock.advance_frames(1);
    scene.update(1.0 / 120.0, &Default::default());
}
use crate::engine::ecs::World;
use crate::engine::ecs::component::{
    VelocityComponent,
    renderable::{AuthoredRenderableShape, RenderableComponent},
};

fn has(world: &World, name: &str) -> bool {
    world
        .all_components()
        .any(|id| world.component_label(id) == Some(name))
}

#[test]
fn rocket_bursts_use_second_based_timing_and_fade_the_outer_burst() {
    // Explosions are pooled: parts never leave the scene, they show by scale.
    use crate::engine::ecs::system::TransformSystem;
    use crate::engine::ecs::{ComponentId, SignalKind, component::ColorComponent};

    let mut scene = crate::engine::Universe::new(World::default());
    scene
        .load_mms_source_at_path(
            r#"
            import { rocket_explosion } from "../assets/components/projectiles/rocket_explosion.mms"
            Clock.bpm(60)
            rocket_explosion([1, 2, 3], [0.0, 0.70710678, 0.0, 0.70710678])
            "#,
            "examples/_rocket_bursts_test.mms",
        )
        .unwrap();
    let clock = TestClock::default();
    let find = |scene: &crate::engine::Universe, label| {
        scene
            .world
            .all_components()
            .find(|&id| scene.world.component_label(id) == Some(label))
    };
    let color = |scene: &crate::engine::Universe, burst: ComponentId| {
        let id = scene.world.find_component(burst, "color").unwrap();
        scene
            .world
            .get_component_by_id_as::<ColorComponent>(id)
            .unwrap()
            .rgba
    };
    let near = |actual: f32, expected: f32| {
        assert!((actual - expected).abs() < 1e-4, "{actual} != {expected}");
    };

    let inner = find(&scene, "rocket_explosion_inner").unwrap();
    near(color(&scene, inner)[3], 0.75);
    for _ in 0..30 {
        advance(&mut scene, &clock);
    }
    let inner_scale = TransformSystem::world_trs(&scene.world, inner)
        .unwrap()
        .scale;
    let scale = |scene: &crate::engine::Universe, id| {
        TransformSystem::world_trs(&scene.world, id).unwrap().scale
    };
    let outer = find(&scene, "rocket_explosion_outer").unwrap();
    for _ in 30..47 {
        advance(&mut scene, &clock);
    }
    assert_eq!(scale(&scene, outer), [0.0; 3], "the outer burst waits for its delay");
    advance(&mut scene, &clock);
    let at_start = TransformSystem::world_trs(&scene.world, outer).unwrap();
    assert_eq!(at_start.translation, [1.0, 2.0, 3.0]);
    near(
        at_start.rotation_quat_xyzw[1].abs(),
        std::f32::consts::FRAC_1_SQRT_2,
    );
    for (actual, expected) in color(&scene, outer)
        .into_iter()
        .zip([1.0, 1.0, 1.0, 2.0 / 3.0])
    {
        near(actual, expected);
    }

    for _ in 48..78 {
        advance(&mut scene, &clock);
    }
    assert_eq!(scale(&scene, inner), [0.0; 3], "the inner burst is over");
    let outer_scale = TransformSystem::world_trs(&scene.world, outer)
        .unwrap()
        .scale;
    for i in 0..3 {
        near(outer_scale[i] / inner_scale[i], [4.0, 4.0, 2.0][i]);
    }
    for (actual, expected) in color(&scene, outer)
        .into_iter()
        .zip([1.0, 1.0, 0.0, 1.0 / 3.0])
    {
        near(actual, expected);
    }

    for _ in 78..107 {
        advance(&mut scene, &clock);
    }
    let [r, g, b, a] = color(&scene, outer);
    assert!(r < 0.04 && g < 0.04 && b == 0.0 && a < 0.012);
    advance(&mut scene, &clock);
    // The pooled instance is idle again, ready for the next blast, and its
    // bypassed frame handler costs nothing.
    assert_eq!(scale(&scene, inner), [0.0; 3]);
    assert_eq!(scale(&scene, outer), [0.0; 3]);
    assert!(!scene.systems.rx.has_global_handlers(SignalKind::FrameTick));
}

#[test]
fn rocket_native_flight_hits_thin_wall_and_spawns_an_aligned_explosion() {
    let mut scene = crate::engine::Universe::new(World::default());
    scene.load_mms_source_at_path(r#"
        import { rocket } from "../assets/components/projectiles/rocket.mms"
        T.position(0,0,-2).scale(4,4,0.02) {
            Destroyable.threshold(1).cell_size(0.1).chunk_size(0.8)
            R.cube()
            Zone.cube([0.5,0.5,0.5]) { Collidable.static() {} }
        }
        rocket({pose={translation=[0,0,0] rotation_quat_xyzw=[0,0,0.70710678,0.70710678] scale=[1,1,1]} source_tool=null source_user=null})
    "#, "examples/_rocket_native_test.mms").unwrap();
    let clock = Arc::new(TestClock::default());
    scene.systems.clock.set_driver(clock.clone());
    let mut uploader = Uploader::default();
    scene.systems.prepare_render(
        &mut scene.world,
        &mut scene.visuals,
        &mut scene.render_assets,
        &mut uploader,
        &mut scene.command_queue,
    );
    assert!(has(&scene.world, "sta_rocket_trail"));
    let capsules: Vec<_> = scene
        .world
        .all_components()
        .filter_map(|id| {
            scene
                .world
                .get_component_by_id_as::<RenderableComponent>(id)
                .filter(|renderable| {
                    matches!(
                        renderable.authored_shape,
                        Some(AuthoredRenderableShape::CapsuleY {
                            radius: 0.75,
                            half_segment: 0.75
                        })
                    )
                })
        })
        .collect();
    assert_eq!(capsules.len(), 1, "one closed exhaust capsule");
    let mesh = scene
        .render_assets
        .cpu_mesh(capsules[0].renderable.base_mesh)
        .unwrap();
    for vertex in &mesh.vertices {
        // The fragment shader recovers a fixed center from V at every ring.
        assert!((vertex.pos[1] + (vertex.uv[1] - 0.5) * 3.0).abs() < 1e-6);
    }
    let nozzle_glow: Vec<_> = scene
        .visuals
        .instances()
        .iter()
        .filter(|instance| instance.emissive == 3.0)
        .collect();
    assert_eq!(nozzle_glow.len(), 1, "one exhaust cone emits light");
    let (trail_base, exhaust_shader) = scene
        .visuals
        .instances()
        .iter()
        .find_map(|instance| {
            let material = scene
                .visuals
                .materials
                .instance(instance.material_instance?)?;
            let definition = scene.visuals.materials.definition(material.definition)?;
            let custom = definition.custom.as_ref()?;
            custom
                .fragment_uri
                .ends_with("toon-rocket-exhaust.frag")
                .then(|| (definition.base, custom.clone()))
        })
        .expect("rocket exhaust material");
    assert_eq!(trail_base, scene.visuals.materials.surface_base);
    for disc in nozzle_glow {
        let cone_transform = scene.world.parent_of(disc.component).unwrap();
        let cone =
            crate::engine::ecs::system::TransformSystem::world_trs(&scene.world, cone_transform)
                .unwrap();
        for (scale, expected) in cone.scale.into_iter().zip([0.114, 0.114, 0.48]) {
            assert!((scale - expected).abs() < 1e-5);
        }
        assert!((cone.translation[2] - cone.scale[2] * 0.5 - 0.18).abs() < 1e-5);
        let material = scene
            .visuals
            .materials
            .instance(disc.material_instance.unwrap())
            .unwrap();
        let definition = scene
            .visuals
            .materials
            .definition(material.definition)
            .unwrap();
        assert!(definition.capabilities.supports_emission_extraction());
    }
    let mut explosion = false;
    // Impact fades the trail for one beat before removing the flight root.
    for _ in 0..140 {
        advance(&mut scene, &clock);
        if let Some(effect) = scene
            .world
            .all_components()
            .find(|&id| scene.world.component_label(id) == Some("rocket_explosion"))
        {
            explosion = true;
            let pose = crate::engine::ecs::system::TransformSystem::world_trs(&scene.world, effect)
                .unwrap();
            assert!(
                (pose.rotation_quat_xyzw[2].abs() - std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-5
            );
            assert!(
                !has(&scene.world, "sta_rocket_nozzle"),
                "impact removes the nozzle glow"
            );
        }
    }
    assert!(
        explosion,
        "impact must deliver the native zone event to MMS"
    );
    assert!(
        !has(&scene.world, "sta_rocket_flight"),
        "impact removes projectile"
    );
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while (scene.systems.destroyable.cuts == 0 || exhaust_shader.compiled.get().is_none())
        && std::time::Instant::now() < deadline
    {
        scene.systems.prepare_render(
            &mut scene.world,
            &mut scene.visuals,
            &mut scene.render_assets,
            &mut uploader,
            &mut scene.command_queue,
        );
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    exhaust_shader
        .compiled
        .get()
        .expect("exhaust shader compilation")
        .as_ref()
        .unwrap();
    assert!(
        scene.systems.destroyable.cuts > 0,
        "damage must produce a completed wall cut"
    );
    assert!(scene.world.all_components().any(|id| scene.world.get_component_by_id_as::<crate::engine::ecs::component::destroyable::DestroyedSourceComponent>(id).is_some()), "impact must cut the destructible wall");
}

#[test]
fn rocket_native_acceleration_caps_speed_and_expires_in_empty_space() {
    let mut scene = crate::engine::Universe::new(World::default());
    scene.load_mms_source_at_path(r#"
        import { rocket } from "../assets/components/projectiles/rocket.mms"
        rocket({pose={translation=[0,0,0] rotation_quat_xyzw=[0,0.70710678,0,0.70710678] scale=[1,1,1]} source_tool=null source_user=null})
    "#, "examples/_rocket_cruise_test.mms").unwrap();
    let initial_speed = scene
        .world
        .all_components()
        .find_map(|id| {
            scene
                .world
                .get_component_by_id_as::<VelocityComponent>(id)
                .map(|v| v.linear_local_mps)
        })
        .unwrap();
    for (actual, expected) in initial_speed.into_iter().zip([0.0, 0.0, -2.5]) {
        assert!((actual - expected).abs() < 1e-5);
    }
    let clock = Arc::new(TestClock::default());
    scene.systems.clock.set_driver(clock.clone());
    for _ in 0..240 {
        advance(&mut scene, &clock);
    }
    let speeds: Vec<_> = scene
        .world
        .all_components()
        .filter_map(|id| scene.world.get_component_by_id_as::<VelocityComponent>(id))
        .map(|v| v.linear_local_mps)
        .collect();
    assert_eq!(speeds.len(), 1);
    assert!((speeds[0][2] + 18.0).abs() < 1e-4, "{speeds:?}");
    let body = scene
        .world
        .all_components()
        .find(|&id| scene.world.component_label(id) == Some("sta_rocket_body"))
        .unwrap();
    let position =
        crate::engine::ecs::system::TransformSystem::world_position(&scene.world, body).unwrap();
    assert!(
        position[0] < -20.0 && position[2].abs() < 0.01,
        "local acceleration follows launch rotation: {position:?}"
    );
    for _ in 0..520 {
        advance(&mut scene, &clock);
    }
    assert!(!has(&scene.world, "sta_rocket_flight"));
    assert!(!has(&scene.world, "rocket_explosion"));
}

#[test]
fn rocket_device_delayed_launch_runs_through_live_callback() {
    use crate::engine::ecs::component::AccelerationComponent;
    use crate::engine::ecs::component::material::MaterialComponent;
    let mut scene = crate::engine::Universe::new(World::default());
    scene
        .load_mms_source_at_path(
            r##"
        import { sta_rocket_launcher } from "../assets/components/sta-rocket-launcher.mms"
        import { sta_ammo_cabinet } from "../assets/components/sta_ammo_cabinet.mms"
        let device = sta_rocket_launcher({name="test_launcher" fast_rocket=true})
        device.root
        let cabinet = sta_ammo_cabinet("test_cabinet")
        T.position(8,0,0) { cabinet }
        let fast_count = 0
        for row in range(4) {
            for col in range(5) {
                let round = cabinet.query("#test_cabinet_round_" + row + "_" + col)
                if round.fast { fast_count = fast_count + 1 }
            }
        }
        assert(fast_count == 10, "ten silver rounds in a twenty-round cabinet")
        T.position(0,0,-2).scale(4,4,0.02) {
            R.cube()
            Zone.cube([0.5,0.5,0.5]) { Collidable.static() {} }
        }
        on_global("DataEvent", fn(event) {
            if event == "FireTest" { device.use_end() device.use_start({user=null}) }
            if event == "OpenTest" { device.hinge.set_angle(1.1) }
            if event == "CloseTest" { device.hinge.set_angle(0.0) }
        })
    "##,
            "examples/_rocket_device_test.mms",
        )
        .unwrap();
    let clock = Arc::new(TestClock::default());
    scene.systems.clock.set_driver(clock.clone());
    use crate::engine::ecs::SignalEmitter;
    scene.systems.rx.push_event(
        Default::default(),
        crate::engine::ecs::EventSignal::DataEvent {
            name: "FireTest".into(),
            payload: None,
        },
    );
    for _ in 0..30 {
        advance(&mut scene, &clock);
    }
    assert!(has(&scene.world, "sta_rocket_flight"));
    let flight = scene
        .world
        .all_components()
        .find(|&id| scene.world.component_label(id) == Some("sta_rocket_flight"))
        .unwrap();
    let acceleration = scene.world.find_component(flight, "acceleration").unwrap();
    let acceleration = scene
        .world
        .get_component_by_id_as::<AccelerationComponent>(acceleration)
        .unwrap();
    assert_eq!(acceleration.local, [0.0, 0.0, -18.0]);
    assert_eq!(acceleration.max_speed, 18.0);
    let trail_material = scene
        .world
        .all_components()
        .filter_map(|id| scene.world.get_component_by_id_as::<MaterialComponent>(id))
        .find(|material| material.values.contains_key("tail_width_scale"))
        .unwrap();
    assert_eq!(trail_material.values["tail_width_scale"], [3.0]);
    assert_eq!(trail_material.values["flame_length"], [0.9]);

    for _ in 0..120 {
        advance(&mut scene, &clock);
        if !has(&scene.world, "sta_rocket_nozzle") {
            break;
        }
    }
    assert!(!has(&scene.world, "sta_rocket_nozzle"));
    for _ in 0..90 {
        advance(&mut scene, &clock);
    }
    assert!(has(&scene.world, "sta_rocket_trail"));
    for _ in 0..40 {
        advance(&mut scene, &clock);
    }
    assert!(!has(&scene.world, "sta_rocket_trail"));

    let find = |scene: &crate::engine::Universe, label| {
        scene
            .world
            .all_components()
            .find(|&id| scene.world.component_label(id) == Some(label))
    };
    let data_event = |scene: &mut crate::engine::Universe, name: &str| {
        scene.systems.rx.push_event(
            Default::default(),
            crate::engine::ecs::EventSignal::DataEvent {
                name: name.into(),
                payload: None,
            },
        );
        advance(scene, &clock);
    };
    data_event(&mut scene, "OpenTest");
    let round = find(&scene, "test_cabinet_round_0_0").unwrap();
    let other_zone = scene
        .world
        .find_component(round, "#sta_rocket_ammo_zone")
        .unwrap();
    let zone = find(&scene, "test_launcher_reload_zone").unwrap();
    scene.command_queue.push_event(
        zone,
        crate::engine::ecs::EventSignal::ZoneEntered {
            zone,
            other_zone,
            collidable: other_zone,
            movement_target: round,
            movement_target_offset: [0.0; 3],
        },
    );
    advance(&mut scene, &clock);
    assert!(scene.world.get_component_record(other_zone).is_none());
    data_event(&mut scene, "CloseTest");
    data_event(&mut scene, "FireTest");
    for _ in 0..30 {
        advance(&mut scene, &clock);
    }
    let flight = find(&scene, "sta_rocket_flight").unwrap();
    let acceleration = scene.world.find_component(flight, "acceleration").unwrap();
    let acceleration = scene
        .world
        .get_component_by_id_as::<AccelerationComponent>(acceleration)
        .unwrap();
    assert_eq!(
        acceleration.local,
        [0.0, 0.0, -12.0],
        "red ammo stays red in the fast launcher"
    );
}

#[test]
fn rocket_sakura_held_trigger_launches_through_scene_handlers() {
    use crate::engine::ecs::{ComponentId, EventSignal, KeyboardEvent, SignalEmitter};
    let mut scene = crate::engine::Universe::new(World::default());
    let source = include_str!("../../examples/sakura-drone-conversion.mms")
        .replace("let xr_view_enabled = true", "let xr_view_enabled = false");
    scene
        .load_mms_source_at_path(&source, "examples/sakura-drone-conversion.mms")
        .unwrap();
    let clock = Arc::new(TestClock::default());
    scene.systems.clock.set_driver(clock.clone());
    for _ in 0..2 {
        advance(&mut scene, &clock);
    }
    let grip = scene
        .world
        .all_components()
        .find(|&id| scene.world.component_label(id) == Some("sakura_sta_launcher_placement"))
        .unwrap();
    scene.systems.rx.push_event(
        grip,
        EventSignal::GrabStart {
            pointer: ComponentId::default(),
            target: grip,
            raycaster: ComponentId::default(),
            renderable: grip,
            ray_origin_world: [0.0; 3],
            ray_dir_world: [0.0, 0.0, -1.0],
        },
    );
    advance(&mut scene, &clock);
    scene.systems.rx.push_event(
        ComponentId::default(),
        EventSignal::KeyDown(KeyboardEvent {
            code: Some("Space".into()),
            key: " ".into(),
        }),
    );
    for _ in 0..30 {
        advance(&mut scene, &clock);
    }
    assert!(has(&scene.world, "sta_rocket_flight") || has(&scene.world, "rocket_explosion"));
}

#[test]
fn launcher_scene_ab_preserves_desktop_camera_and_renderables() {
    use crate::engine::graphics::CameraTarget;
    let source = include_str!("../../examples/sakura-drone-conversion.mms")
        .replace(
            "let desktop_view_enabled = false",
            "let desktop_view_enabled = true",
        )
        .replace("let xr_view_enabled = true", "let xr_view_enabled = false");
    for launcher in [false, true] {
        let mut scene = crate::engine::Universe::new(World::default());
        let text = if launcher {
            source.as_str()
        } else {
            source
                .split("// The GLB's geometry is offset")
                .next()
                .unwrap()
        };
        scene
            .load_mms_source_at_path(text, "examples/sakura-drone-conversion.mms")
            .unwrap();
        for _ in 0..2 {
            scene.update(1.0 / 120.0, &Default::default());
        }
        for id in scene.world.all_components() {
            let record = scene.world.get_component_record(id).unwrap();
            if format!("{id:?}").eq("ComponentId(32v1)")
                || format!("{id:?}").eq("ComponentId(34v1)")
                || format!("{id:?}").eq("ComponentId(38v1)")
            {
                eprintln!(
                    "[launcher-ab] launcher={launcher} {id:?} type={} label={:?}",
                    record.component.name(),
                    scene.world.component_label(id)
                );
            }
        }
        let mut uploader = Uploader::default();
        scene.systems.prepare_render(
            &mut scene.world,
            &mut scene.visuals,
            &mut scene.render_assets,
            &mut uploader,
            &mut scene.command_queue,
        );
        eprintln!(
            "[launcher-ab] launcher={launcher} instances={} cameras={}",
            scene.visuals.instance_count(),
            scene.visuals.visual_cameras().len()
        );
        assert!(scene.visuals.visual_camera(CameraTarget::Window).is_some());
        assert!(scene.visuals.instance_count() > 100);
    }
}

#[test]
fn sakura_road_cars_remain_at_street_level() {
    use crate::engine::ecs::system::TransformSystem;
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
        let mut scene = crate::engine::Universe::new(World::default());
        let source = source.replace("let xr_view_enabled = true", "let xr_view_enabled = false");
        scene.load_mms_source_at_path(&source, path).unwrap();
        let clock = Arc::new(TestClock::default());
        scene.systems.clock.set_driver(clock.clone());
        let mut uploader = Uploader::default();
        for name in ["sakura_road_car_north", "sakura_road_car_south"] {
            let id = scene
                .world
                .all_components()
                .find(|&id| scene.world.component_label(id) == Some(name))
                .unwrap();
            let t = scene
                .world
                .get_component_by_id_as::<crate::engine::ecs::component::TransformComponent>(id)
                .unwrap();
            eprintln!(
                "[car-placement] BEFORE {path} {name} local={:?} world={:?} parent={:?}",
                t.translation(),
                TransformSystem::world_position(&scene.world, id),
                scene.world.parent_of(id)
            );
        }
        for step in 0..40 {
            advance(&mut scene, &clock);
            if step == 1 {
                scene.systems.prepare_render(
                    &mut scene.world,
                    &mut scene.visuals,
                    &mut scene.render_assets,
                    &mut uploader,
                    &mut scene.command_queue,
                );
            }
            if step == 0 || step == 39 {
                for name in ["sakura_road_car_north", "sakura_road_car_south"] {
                    let id = scene
                        .world
                        .all_components()
                        .find(|&id| scene.world.component_label(id) == Some(name))
                        .unwrap();
                    let position = TransformSystem::world_position(&scene.world, id).unwrap();
                    eprintln!("[car-placement] {path} step={step} {name}: {position:?}");
                    let expected = if name.ends_with("north") {
                        [-3.4, -17.0]
                    } else {
                        [3.4, 19.0]
                    };
                    assert!(
                        position[1] < 1.0
                            && (position[0] - expected[0]).abs() < 0.1
                            && (position[2] - expected[1]).abs() < 0.1,
                        "{path} {name}: {position:?}"
                    );
                }
            }
        }
    }
}
