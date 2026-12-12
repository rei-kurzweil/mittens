use crate::engine::{
    Universe,
    ecs::system::graphics_settings_system::{
        XrFoveationFeedback, XrFoveationQuality, XrFoveationStatus, XrRefreshRateFeedback,
    },
    ecs::{
        ComponentId, EventSignal, World,
        component::{
            ColorComponent, RaycastableComponent, SliderComponent, TextComponent, ToggleComponent,
        },
    },
    graphics::deformation::SkinningInfluences,
};

fn named(scene: &Universe, root: Option<ComponentId>, name: &str) -> ComponentId {
    let mut nodes = root
        .map(|id| vec![id])
        .unwrap_or_else(|| scene.world.all_components().collect());
    while let Some(id) = nodes.pop() {
        if scene.world.component_label(id) == Some(name) {
            return id;
        }
        nodes.extend(scene.world.children_of(id));
    }
    panic!("missing {name}");
}
fn update(scene: &mut Universe) {
    for _ in 0..3 {
        scene.update(0.016, &Default::default());
    }
}
fn click(scene: &mut Universe, id: ComponentId) {
    scene.systems.rx.push_event(
        id,
        EventSignal::Click {
            raycaster: id,
            renderable: id,
            hit_point: [0.0; 3],
            screen_pos_px: None,
        },
    );
    update(scene);
}
fn readout(scene: &Universe, panel: ComponentId) -> &str {
    let id = named(scene, Some(panel), "graphics_foveation_quality_readout");
    &scene
        .world
        .get_component_by_id_as::<TextComponent>(id)
        .unwrap()
        .text
}

#[test]
fn android_refresh_panel_cycles_runtime_rates_and_reports_actual_display_hz() {
    let mut scene = Universe::new(World::default());
    scene.load_mms_source_at_path(r#"
        import { graphics_settings_panel } from "../assets/components/panels/graphics_settings_panel.mms"
        graphics_settings_panel({root_name="launcher_refresh" foveation_only=true refresh_rate=true})
        graphics_settings_panel({root_name="mobile_refresh" mobile=true})
    "#, "examples/graphics-settings.mms").unwrap();
    let mut feedback = XrRefreshRateFeedback {
        supported_hz: vec![75.0, 90.0],
        current_hz: Some(90.0),
        ..Default::default()
    };
    scene.systems.graphics_settings.set_xr_refresh_feedback(&feedback, &mut scene.command_queue);
    update(&mut scene);
    let launcher = named(&scene, None, "launcher_refresh");
    let mobile = named(&scene, None, "mobile_refresh");
    let next = named(&scene, Some(launcher), "graphics_refresh_rate_next");
    let readout = named(&scene, Some(mobile), "graphics_refresh_rate_readout");
    let status = named(&scene, Some(mobile), "graphics_refresh_rate_status");

    click(&mut scene, next);
    assert_eq!(scene.systems.graphics_settings.xr_refresh_override_hz(), Some(75.0));
    assert_eq!(scene.world.get_component_by_id_as::<TextComponent>(readout).unwrap().text, "75 Hz");
    feedback.requested_hz = Some(75.0);
    scene.systems.graphics_settings.set_xr_refresh_feedback(&feedback, &mut scene.command_queue);
    update(&mut scene);
    assert_eq!(scene.world.get_component_by_id_as::<TextComponent>(status).unwrap().text, "Display 90 Hz (requested 75 Hz)");
    feedback.current_hz = Some(75.0);
    scene.systems.graphics_settings.set_xr_refresh_feedback(&feedback, &mut scene.command_queue);
    update(&mut scene);
    assert_eq!(scene.world.get_component_by_id_as::<TextComponent>(status).unwrap().text, "Display 75 Hz");
    click(&mut scene, next);
    assert_eq!(scene.systems.graphics_settings.xr_refresh_override_hz(), Some(90.0));
    click(&mut scene, next);
    assert_eq!(scene.systems.graphics_settings.xr_refresh_override_hz(), None);
}

#[test]
fn skinning_influences_sync_between_full_and_mobile_panels() {
    let mut scene = Universe::new(World::default());
    scene.load_mms_source_at_path(r#"
        import { graphics_settings_panel } from "../assets/components/panels/graphics_settings_panel.mms"
        GraphicsSettings.skinning.set_influences(2)
        graphics_settings_panel({root_name="full_graphics"})
        graphics_settings_panel({root_name="mobile_graphics" mobile=true})
    "#, "examples/graphics-settings.mms").unwrap();
    update(&mut scene);
    assert_eq!(scene.visuals.skinning_influences(), SkinningInfluences::Two);

    let full = named(&scene, None, "full_graphics");
    let mobile = named(&scene, None, "mobile_graphics");
    let toggle = named(&scene, Some(mobile), "graphics_skinning_influences_toggle");
    let full_readout = named(&scene, Some(full), "graphics_skinning_influences_readout");
    let mobile_readout = named(&scene, Some(mobile), "graphics_skinning_influences_readout");
    for id in [full_readout, mobile_readout] {
        assert_eq!(scene.world.get_component_by_id_as::<TextComponent>(id).unwrap().text, "2");
    }

    scene.systems.rx.push_event(toggle, EventSignal::ToggleChanged { toggle, value: false });
    update(&mut scene);
    assert_eq!(scene.systems.graphics_settings.skinning_influences(), SkinningInfluences::Four);
    assert_eq!(scene.visuals.skinning_influences(), SkinningInfluences::Four);
    for id in [full_readout, mobile_readout] {
        assert_eq!(scene.world.get_component_by_id_as::<TextComponent>(id).unwrap().text, "4");
    }

    let error = scene.load_mms_source_at_path(
        "GraphicsSettings.skinning.set_influences(3)",
        "examples/graphics-settings.mms",
    ).unwrap_err();
    assert!(error.contains("expects 2 or 4 influences"), "{error}");
}

/// Every C.rgba alpha under a node, in tree order.
fn alphas_under(scene: &Universe, root: ComponentId) -> Vec<f32> {
    let mut alphas = Vec::new();
    let mut nodes = vec![root];
    while let Some(id) = nodes.pop() {
        if let Some(color) = scene.world.get_component_by_id_as::<ColorComponent>(id) {
            alphas.push(color.rgba[3]);
        }
        nodes.extend(scene.world.children_of(id));
    }
    alphas
}

#[test]
fn glow_stacks_follow_the_layer_scale_and_keep_their_total_alpha() {
    let mut scene = Universe::new(World::default());
    scene.load_mms_source_at_path(r#"
        import { graphics_settings_panel } from "../assets/components/panels/graphics_settings_panel.mms"
        import { gaussian_glow_material } from "../assets/components/materials/glow_splat.mms"
        import { glow_stack } from "../assets/components/materials/glow_stack.mms"
        let alphas = [0.64, 0.35, 0.20, 0.11, 0.06]
        let layers = []
        for k in range(5) {
            layers.push({ position = [0.0, 1.5 - 0.05 * k, 0.2 * k] size = [0.4 + 0.1 * k, 0.5, 0.05 + 0.05 * k]
                color = [1.0, 0.84, 0.52, alphas[k]] })
        }
        T {
            name = "glow_test_rays"
            gaussian_glow_material(1.6)
            T { name = "glow_test_stack" glow_stack(layers) }
        }
        graphics_settings_panel({root_name="full_graphics"})
        graphics_settings_panel({root_name="mobile_graphics" mobile=true})
    "#, "examples/graphics-settings.mms").unwrap();
    update(&mut scene);
    let stack = named(&scene, None, "glow_test_stack");
    let authored = [0.64, 0.35, 0.20, 0.11, 0.06];
    let total: f32 = authored.iter().sum();
    let mut at_one = alphas_under(&scene, stack);
    at_one.sort_by(|a, b| b.total_cmp(a));
    assert_eq!(at_one.len(), 5);
    for (got, want) in at_one.iter().zip(authored) {
        assert!((got - want).abs() < 1e-5, "{at_one:?}");
    }

    for (scale, count) in [(0.2, 1), (0.4, 2), (0.6, 3), (2.0, 10), (1.0, 5)] {
        scene.systems.graphics_settings.set_glow_layer_scale(scale, &mut scene.command_queue);
        update(&mut scene);
        let alphas = alphas_under(&scene, stack);
        assert_eq!(alphas.len(), count, "scale {scale}: {alphas:?}");
        let sum: f32 = alphas.iter().sum();
        assert!((sum - total).abs() < 1e-4, "scale {scale}: {alphas:?}");
    }

    let mobile = named(&scene, None, "mobile_graphics");
    let full = named(&scene, None, "full_graphics");
    let slider = named(&scene, Some(mobile), "graphics_glow_layers_slider");
    scene.systems.rx.push_event(slider, EventSignal::SliderChanged { slider, value: 1.0 });
    update(&mut scene);
    assert_eq!(scene.systems.graphics_settings.glow_layer_scale(), 0.4);
    assert_eq!(alphas_under(&scene, stack).len(), 2);
    for panel in [full, mobile] {
        let readout = named(&scene, Some(panel), "graphics_glow_layers_readout");
        assert_eq!(scene.world.get_component_by_id_as::<TextComponent>(readout).unwrap().text, "x0.4");
    }

    scene.systems.graphics_settings.set_glow_layer_scale(9.0, &mut scene.command_queue);
    assert_eq!(scene.systems.graphics_settings.glow_layer_scale(), 2.0);
}

#[test]
fn foveation_builtin_and_shared_panels_sync_through_minimize_restore() {
    let mut scene = Universe::new(World::default());
    scene.load_mms_source_at_path(r#"
        import { graphics_settings_panel } from "../assets/components/panels/graphics_settings_panel.mms"
        GraphicsSettings.foveation.quality("low")
        graphics_settings_panel({root_name="foveation_panel_a"})
        graphics_settings_panel({root_name="foveation_panel_b"})
    "#, "examples/graphics-settings.mms").unwrap();
    update(&mut scene);
    let a = named(&scene, None, "foveation_panel_a");
    let b = named(&scene, None, "foveation_panel_b");
    assert_eq!(readout(&scene, a), "Low");
    assert_eq!(readout(&scene, b), "Low");
    let slider = named(&scene, Some(a), "graphics_foveation_quality_slider");
    scene
        .systems
        .rx
        .push_event(slider, EventSignal::SliderChanged { slider, value: 3.0 });
    update(&mut scene);
    assert_eq!(
        scene.systems.graphics_settings.foveation_quality(),
        XrFoveationQuality::High
    );
    assert_eq!(readout(&scene, a), "High");
    assert_eq!(readout(&scene, b), "High");

    let detail = named(&scene, Some(a), "graphics_destruction_detail_toggle");
    scene.systems.rx.push_event(detail, EventSignal::ToggleChanged { toggle: detail, value: true });
    update(&mut scene);
    assert!(scene.systems.graphics_settings.detailed_destruction());
    let other = named(&scene, Some(b), "graphics_destruction_detail_readout");
    assert_eq!(scene.world.get_component_by_id_as::<TextComponent>(other).unwrap().text, "High");

    // Detail distance: the slider's sixth step doubles every LOD threshold.
    let lod = named(&scene, Some(a), "graphics_lod_distance_slider");
    scene.systems.rx.push_event(lod, EventSignal::SliderChanged { slider: lod, value: 5.0 });
    update(&mut scene);
    assert_eq!(scene.systems.graphics_settings.lod_distance_scale(), 2.0);
    let other = named(&scene, Some(b), "graphics_lod_distance_readout");
    assert_eq!(scene.world.get_component_by_id_as::<TextComponent>(other).unwrap().text, "x2");

    let eye_control = named(&scene, Some(a), "graphics_foveation_eye_tracking_control");
    assert!(!scene.world.children_of(eye_control).iter().any(|&id| {
        scene
            .world
            .get_component_by_id_as::<ToggleComponent>(id)
            .is_some()
    }));
    assert!(scene.world.children_of(eye_control).iter().any(|&id| {
        scene
            .world
            .get_component_by_id_as::<RaycastableComponent>(id)
            .is_some_and(|ray| !ray.enable)
    }));
    click(&mut scene, eye_control);
    assert_eq!(
        scene.systems.graphics_settings.foveation_quality(),
        XrFoveationQuality::High
    );

    let toggle = named(&scene, Some(a), "accordion_toggle");
    click(&mut scene, toggle);
    assert!(scene.world.get_component_record(slider).is_none());
    scene
        .systems
        .graphics_settings
        .set_foveation_quality(XrFoveationQuality::Medium, &mut scene.command_queue);
    update(&mut scene);
    assert_eq!(readout(&scene, b), "Medium");
    click(&mut scene, toggle);
    assert_eq!(readout(&scene, a), "Medium");
    let slider = named(&scene, Some(a), "graphics_foveation_quality_slider");
    assert_eq!(
        scene
            .world
            .get_component_by_id_as::<SliderComponent>(slider)
            .unwrap()
            .value(),
        2.0
    );
    scene.systems.graphics_settings.reset();
    assert_eq!(
        scene.systems.graphics_settings.foveation_quality(),
        XrFoveationQuality::Off
    );
}

#[test]
fn foveation_builtin_round_trips_levels_and_rejects_invalid_names() {
    for name in ["off", "low", "medium", "high"] {
        let mut scene = Universe::new(World::default());
        scene
            .load_mms_source_at_path(
                &format!(
                    r#"
            GraphicsSettings.foveation.quality("{name}")
            Text {{ name="quality_readback" GraphicsSettings.foveation.quality_level() }}
        "#
                ),
                "examples/graphics-settings.mms",
            )
            .unwrap();
        let readback = named(&scene, None, "quality_readback");
        assert_eq!(
            scene
                .world
                .get_component_by_id_as::<TextComponent>(readback)
                .unwrap()
                .text,
            name
        );
    }
    for name in ["ultra", "LOW", "", "75"] {
        let mut scene = Universe::new(World::default());
        let error = scene
            .load_mms_source_at_path(
                &format!("GraphicsSettings.foveation.quality(\"{name}\")"),
                "examples/graphics-settings.mms",
            )
            .unwrap_err();
        assert!(
            error.contains("expects off, low, medium or high"),
            "{error}"
        );
        assert_eq!(
            scene.systems.graphics_settings.foveation_quality(),
            XrFoveationQuality::Off
        );
    }
}

#[test]
fn foveation_feedback_distinguishes_requested_accepted_failed_and_unavailable() {
    let mut scene = Universe::new(World::default());
    scene.load_mms_source_at_path(r#"
        import { graphics_settings_panel } from "../assets/components/panels/graphics_settings_panel.mms"
        GraphicsSettings.foveation.quality("low")
        graphics_settings_panel({root_name="feedback_panel"})
    "#, "examples/graphics-settings.mms").unwrap();
    update(&mut scene);
    let panel = named(&scene, None, "feedback_panel");
    let status_text = |scene: &Universe| {
        scene
            .world
            .get_component_by_id_as::<TextComponent>(named(
                scene,
                Some(panel),
                "graphics_foveation_status",
            ))
            .unwrap()
            .text
            .clone()
    };
    assert_eq!(status_text(&scene), "XR foveation backend unavailable.");
    scene.systems.graphics_settings.set_foveation_feedback(
        XrFoveationFeedback {
            status: XrFoveationStatus::Accepted,
            applied: Some(XrFoveationQuality::Low),
        },
        &mut scene.command_queue,
    );
    update(&mut scene);
    assert_eq!(status_text(&scene), "Applied: low");
    let slider = named(&scene, Some(panel), "graphics_foveation_quality_slider");
    scene
        .systems
        .rx
        .push_event(slider, EventSignal::SliderChanged { slider, value: 3.0 });
    update(&mut scene);
    assert_eq!(readout(&scene, panel), "High");
    assert_eq!(status_text(&scene), "Waiting to apply quality.");
    assert_eq!(
        scene.systems.graphics_settings.foveation_feedback().applied,
        Some(XrFoveationQuality::Low)
    );
    scene.systems.graphics_settings.set_foveation_feedback(
        XrFoveationFeedback {
            status: XrFoveationStatus::Failed,
            applied: Some(XrFoveationQuality::Low),
        },
        &mut scene.command_queue,
    );
    update(&mut scene);
    assert_eq!(status_text(&scene), "Request failed; last applied: low");
    scene
        .systems
        .graphics_settings
        .set_foveation_feedback(XrFoveationFeedback::default(), &mut scene.command_queue);
    update(&mut scene);
    assert_eq!(status_text(&scene), "XR foveation backend unavailable.");
    assert_eq!(
        readout(&scene, panel),
        "High",
        "unavailable backend must not erase preference"
    );
}
