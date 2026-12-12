use mittens_engine::engine::{
    Universe,
    ecs::{World, component::{RendererSettingsComponent, TextComponent}},
    graphics::xr_resolution::XrResolutionInfo,
};

fn resolution(source: &str) -> Result<Option<[u32; 2]>, String> {
    let mut universe = Universe::new(World::default());
    universe.load_mms_source_at_path(source, "android/examples/sakura-stage.mms")?;
    Ok(universe
        .world
        .all_components()
        .filter_map(|id| {
            universe
                .world
                .get_component_by_id_as::<RendererSettingsComponent>(id)
        })
        .last()
        .and_then(|settings| settings.desired_xr_resolution))
}

#[test]
fn mms_xr_resolution_is_read_from_the_scene() {
    assert_eq!(
        resolution("RendererSettings { desired_xr_resolution([1712, 1800]) }").unwrap(),
        Some([1712, 1800])
    );
    assert_eq!(
        resolution("RendererSettings.desired_xr_resolution([1000, 900]) {}").unwrap(),
        Some([1000, 900])
    );
    assert_eq!(resolution("RendererSettings {}").unwrap(), None);
    for value in ["[0, 2]", "[-1, 2]", "[1.5, 2]", "[1]", "[1, 2, 3]"] {
        assert!(
            resolution(&format!(
                "RendererSettings {{ desired_xr_resolution({value}) }}"
            ))
            .is_err(),
            "accepted {value}"
        );
    }
}

#[test]
fn mms_reads_openxr_caps_at_load_and_at_runtime() {
    let mut universe = Universe::new(World::default());
    universe.load_mms_source_at_path(r#"
        Text { name = "no_xr" "" + (GraphicsSettings.resolution.info() == null) }
    "#, "android/examples/sakura-stage.mms").unwrap();
    let lookup = |universe: &Universe, name: &str| {
        universe.world.all_components().find_map(|id| {
            if universe.world.component_label(id) == Some(name) {
                return Some(universe.world.get_component_by_id_as::<TextComponent>(id).unwrap().text.clone());
            }
            None
        }).unwrap()
    };
    assert_eq!(lookup(&universe, "no_xr"), "true");

    let mut info = XrResolutionInfo {
        recommended: [1712, 1712],
        view_maximum: [3440, 3440],
        swapchain_maximum: [1712, 1712],
        active: None,
    };
    universe.systems.xr.set_external_frame(Some(Default::default()));
    universe.systems.graphics_settings.set_xr_resolution_info(Some(info), &mut universe.command_queue);
    universe.load_mms_source_at_path(r#"
        let eye = GraphicsSettings.resolution.info()
        RendererSettings.desired_xr_resolution(eye.suggested[1]) {}
        Text { name = "caps" "" + eye.recommended[0] + " " + eye.view_maximum[0] + " " + eye.maximum[0] }
        let active = Text { name = "active_eye" "" + (eye.active == null) }
        active
        on_global("DataEvent", fn(event) {
            if event == "GraphicsSettingsChanged" {
                let current = GraphicsSettings.resolution.info()
                if current.active != null { active.set_text("" + current.active[0]) }
            }
        })
    "#, "android/examples/sakura-stage.mms").unwrap();
    assert_eq!(lookup(&universe, "caps"), "1712 3440 1712");
    assert_eq!(lookup(&universe, "active_eye"), "true");
    let settings = universe.world.all_components().find_map(|id| {
        universe.world.get_component_by_id_as::<RendererSettingsComponent>(id)
    }).unwrap();
    assert_eq!(settings.desired_xr_resolution, Some([1284, 1284]));

    info.active = Some([1284, 1284]);
    universe.systems.graphics_settings.set_xr_resolution_info(Some(info), &mut universe.command_queue);
    for _ in 0..3 {
        universe.update(0.016, &Default::default());
    }
    assert_eq!(lookup(&universe, "active_eye"), "1284");
}
