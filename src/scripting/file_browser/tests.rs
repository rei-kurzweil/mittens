use super::*;
use crate::engine::Universe;
use crate::engine::ecs::component::{RenderableComponent, TextComponent};
use model::Model;
use std::path::Path;

#[test]
fn parent_navigation_preserves_root_and_invalidates_entry_ids() {
    let mut model = Model::local("examples", "mitten-droid").unwrap();
    assert_eq!(model.path, "examples/mitten-droid");
    assert!(model.can_up);
    assert!(model.entries.iter().any(|e| e.name == "hello.mms"));
    let old = model.entries[0].id.clone();
    model.activate("up", "").unwrap();
    assert_eq!(model.path, "examples");
    assert!(!model.can_up);
    assert!(model.activate("open", &old).is_err());
    assert!(model.navigate(Path::new("..")).is_err());
    let folder = model
        .entries
        .iter()
        .find(|e| e.name == "mitten-droid")
        .unwrap()
        .id
        .clone();
    model.activate("open", &folder).unwrap();
    assert_eq!(model.path, "examples/mitten-droid");
}
#[test]
fn selection_reports_root_relative_path_for_launching() {
    let mut model = Model::local(".", "examples/mitten-droid").unwrap();
    assert_eq!(model.selected_root_path(), "");
    let hello = model
        .entries
        .iter()
        .find(|e| e.name == "hello.mms")
        .unwrap()
        .id
        .clone();
    model.activate("open", &hello).unwrap();
    assert_eq!(model.selected_root_path(), "examples/mitten-droid/hello.mms");
    // Leaving the directory leaves nothing launchable selected.
    model.activate("up", "").unwrap();
    assert_eq!(model.selected_root_path(), "");
}
#[test]
fn remote_listing_has_no_pc_paths_and_actions_reference_displayed_revision() {
    let local = Model::local("examples", "mitten-droid").unwrap();
    let mut remote = Model::default();
    assert!(remote.set_listing(&local.snapshot()).unwrap());
    assert!(!remote.set_listing(&local.snapshot()).unwrap());
    assert!(remote.entries.iter().all(|entry| entry.path.is_none()));
    let id = remote.entries[0].id.clone();
    remote.activate("open", &id).unwrap();
    assert!(remote.action.is_some());
    assert!(remote.set_listing(&mms::TransportValue::Null).is_err());
}
/// The `button()` root (assets/components/button.mms) whose label is `label`.
fn labeled_button(scene: &Universe, label: &str) -> ComponentId {
    let world = &scene.world;
    world
        .all_components()
        .filter(|&id| world.component_label(id) == Some("button_root"))
        .find(|&id| {
            world.children_of(id).iter().any(|&child| {
                world
                    .get_component_by_id_as::<TextComponent>(child)
                    .is_some_and(|text| text.text == label)
            })
        })
        .unwrap_or_else(|| panic!("missing button {label:?}"))
}
fn named(scene: &Universe, name: &str) -> ComponentId {
    scene
        .world
        .all_components()
        .find(|&id| scene.world.component_label(id) == Some(name))
        .unwrap_or_else(|| panic!("missing {name}"))
}
#[test]
fn mms_shells_load_and_native_grid_reuses_twenty_cells() {
    for (source, path) in [
        (
            include_str!("../../../examples/shell-client.mms"),
            "examples/shell-client.mms",
        ),
        (
            include_str!("../../../android/examples/shell-server.mms"),
            "android/examples/shell-server.mms",
        ),
    ] {
        let mut scene = Universe::new(World::default());
        scene
            .load_mms_source_at_path(&source.replace("0.0.0.0:7000", "127.0.0.1:0"), path)
            .unwrap();
        for _ in 0..3 {
            scene.update(1.0 / 60.0, &Default::default());
        }
        if path == "examples/shell-client.mms" {
            let terminal = named(&scene, "shell_TERMINAL_title");
            let files = named(&scene, "shell_FILES_title");
            let target = |handle| {
                crate::engine::ecs::system::grabbable_system::grabbable_owner_for_hit(
                    &scene.world,
                    handle,
                )
                .expect("title bar must grab its panel")
            };
            assert_eq!(Some(target(terminal)), scene.world.parent_of(terminal));
            assert_eq!(Some(target(files)), scene.world.parent_of(files));
            assert_ne!(target(terminal), target(files));
        }
        let browser = named(&scene, "file_browser");
        assert_eq!(
            scene
                .world
                .all_components()
                .filter(|&id| scene
                    .world
                    .component_label(id)
                    .is_some_and(|name| name.starts_with("browser_tile_")))
                .count(),
            20
        );
        for id in scene.world.all_components().filter(|&id| {
            scene
                .world
                .get_component_by_id_as::<RenderableComponent>(id)
                .is_some()
        }) {
            assert!(
                matches!(
                    crate::engine::ecs::system::material_system::MaterialSystem::resolve_surface(
                        &scene.world,
                        id
                    ),
                    Some(crate::engine::ecs::system::material_system::SurfaceSource::Material(_))
                ),
                "{path}: shell geometry {id:?} must inherit a generic custom material"
            );
        }
        let before = scene.render_assets.cpu_mesh_count();
        for _ in 0..3 {
            click(
                &mut scene.world,
                &mut scene.command_queue,
                browser,
                Control::Next,
            );
        }
        assert_eq!(scene.render_assets.cpu_mesh_count(), before);
        assert!(scene.world.all_components().any(|id| {
            scene
                .world
                .get_component_by_id_as::<RenderableComponent>(id)
                .is_some()
        }));
        assert!(scene.world.all_components().any(|id| {
            scene
                .world
                .get_component_by_id_as::<TextComponent>(id)
                .is_some()
        }));
    }
}

#[test]
fn native_grid_round_trips_headset_navigation_through_the_mms_pair() {
    use std::{
        net::TcpListener,
        time::{Duration, Instant},
    };
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let address = format!("127.0.0.1:{port}");
    let mut headset = Universe::new(World::default());
    headset
        .load_mms_source_at_path(
            &include_str!("../../../android/examples/shell-server.mms")
                .replace("0.0.0.0:7000", &address),
            "android/examples/shell-server.mms",
        )
        .unwrap();
    let mut desktop = Universe::new(World::default());
    desktop
        .load_mms_source_at_path(
            &include_str!("../../../examples/shell-client.mms").replace("127.0.0.1:7000", &address),
            "examples/shell-client.mms",
        )
        .unwrap();
    let pc_browser = named(&desktop, "file_browser");
    let xr_browser = named(&headset, "file_browser");
    for _ in 0..20 {
        headset.update(0.01, &Default::default());
        std::thread::sleep(Duration::from_millis(2));
    }
    let button = named(&desktop, "shell_connect");
    desktop.systems.rx.push_event(
        button,
        EventSignal::Click {
            raycaster: button,
            renderable: button,
            hit_point: [0.0; 3],
            screen_pos_px: None,
        },
    );
    let drive = |desktop: &mut Universe,
                 headset: &mut Universe,
                 predicate: &dyn Fn(&mut Universe, &mut Universe) -> bool| {
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(5) {
            desktop.update(0.02, &Default::default());
            headset.update(0.02, &Default::default());
            if predicate(desktop, headset) {
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("MMS shell exchange timed out");
    };
    drive(&mut desktop, &mut headset, &|_, xr| {
        with_browser(&mut xr.world, xr_browser, |b, _| {
            !b.model.demo && b.model.path == "examples/mitten-droid"
        })
        .unwrap()
    });
    click(
        &mut headset.world,
        &mut headset.command_queue,
        xr_browser,
        Control::Up,
    );
    drive(&mut desktop, &mut headset, &|pc, xr| {
        with_browser(&mut pc.world, pc_browser, |b, _| b.model.path == "examples").unwrap()
            && with_browser(&mut xr.world, xr_browser, |b, _| b.model.path == "examples").unwrap()
    });
    // The directory's native IDs drive the same operation as a pointer click.
    let slot = with_browser(&mut headset.world, xr_browser, |b, _| {
        let index = b
            .model
            .entries
            .iter()
            .position(|e| e.name == "mitten-droid")
            .unwrap();
        b.model.page = (index / 5).min(b.model.entries.len().div_ceil(5).saturating_sub(4));
        index - b.model.page * 5
    })
    .unwrap();
    pointer_select(&mut headset, slot);

    drive(&mut desktop, &mut headset, &|pc, _| {
        with_browser(&mut pc.world, pc_browser, |b, _| {
            b.model.path == "examples/mitten-droid"
        })
        .unwrap()
    });
}

fn pointer_select(scene: &mut Universe, slot: usize) {
    let tile = named(scene, &format!("browser_tile_{slot}"));
    scene.systems.rx.push_event(
        tile,
        EventSignal::Click {
            raycaster: tile,
            renderable: tile,
            hit_point: [0.0; 3],
            screen_pos_px: None,
        },
    );
}
#[test]
fn pointer_selection_uses_selection_component_and_scroll_reuses_the_grid() {
    use crate::engine::ecs::component::{SelectionComponent, StyleComponent};
    let mut scene = Universe::new(World::default());
    scene
        .load_mms_source_at_path(
            &include_str!("../../../android/examples/shell-server.mms")
                .replace("0.0.0.0:7000", "127.0.0.1:0")
                .replace("FileBrowser.remote()", "FileBrowser.demo()"),
            "android/examples/shell-server.mms",
        )
        .unwrap();
    for _ in 0..3 {
        scene.update(0.01, &Default::default());
    }
    let browser = named(&scene, "file_browser");
    pointer_select(&mut scene, 6);
    for _ in 0..3 {
        scene.update(0.01, &Default::default());
    }
    let selected_id = with_browser(&mut scene.world, browser, |b, w| {
        assert!(
            !w.get_component_by_id_as::<SelectionComponent>(b.view.selection)
                .unwrap()
                .visual_feedback
        );
        assert_eq!(
            w.get_component_by_id_as::<SelectionComponent>(b.view.selection)
                .unwrap()
                .selected_component,
            Some(b.view.tiles[6].owner)
        );
        assert_eq!(
            w.get_component_by_id_as::<StyleComponent>(b.view.tiles[6].style)
                .unwrap()
                .background_color,
            Some([0.94, 0.8864, 0.69, 1.0])
        );
        b.model.selected_id.clone()
    })
    .unwrap();
    interaction::scroll(&mut scene.world, &mut scene.command_queue, browser, 1.0);
    for _ in 0..2 {
        scene.update(0.01, &Default::default());
    }
    with_browser(&mut scene.world, browser, |b, w| {
        assert_eq!(b.model.page, 1);
        assert_eq!(b.model.selected_id, selected_id);
        assert_eq!(
            w.get_component_by_id_as::<SelectionComponent>(b.view.selection)
                .unwrap()
                .selected_component,
            Some(b.view.tiles[1].owner)
        );
        assert_eq!(b.view.tiles.len(), 20);
    })
    .unwrap();
}
#[test]
fn launcher_launches_the_selected_script_through_the_host() {
    use crate::engine::app_launch::{self, LaunchRequest};
    use crate::engine::ecs::{IntentValue, component::{ControllerHand, XrButtonControl}};
    let _lock = app_launch::TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    app_launch::set_enabled(true);
    let _ = app_launch::take();
    // Browse the bundled folder so the first tile is a known MMS file.
    let source = include_str!("../../../android/examples/launcher.mms")
        .replace("if pushed { start = \"examples\" }", "");
    let load = || {
        let mut scene = Universe::new(World::default());
        scene
            .load_mms_source_at_path(&source, "android/examples/launcher.mms")
            .unwrap();
        for _ in 0..3 {
            scene.update(0.01, &Default::default());
        }
        crate::scripting::display_car_tests::wait_for_material_compilation(&scene.visuals);
        scene
    };
    let config = std::env::temp_dir().join(format!("mittens-launcher-pins-{}.json", std::process::id()));
    app_launch::set_pins_file(config.clone());
    app_launch::save_pins_json(r#"[{"path":"android/examples/noise-bench.mms","name":"Noise bench","x":0.0,"y":0.0,"strength":1.0}]"#).unwrap();
    let cards = |scene: &Universe| {
        let panel = named(scene, "launcher_pins_panel");
        scene.world.children_of(panel).iter().copied()
            .filter(|&id| scene.world.component_label(id) == Some("launcher_filename_card"))
            .collect::<Vec<_>>()
    };
    let mut scene = load();
    for id in scene.world.all_components().filter(|&id| {
        scene
            .world
            .get_component_by_id_as::<RenderableComponent>(id)
            .is_some()
    }) {
        assert!(
            matches!(
                crate::engine::ecs::system::material_system::MaterialSystem::resolve_surface(
                    &scene.world,
                    id
                ),
                Some(crate::engine::ecs::system::material_system::SurfaceSource::Material(_))
            ),
            "launcher geometry {id:?} must use a generic custom material for Android"
        );
    }
    let initial_cards = cards(&scene);
    assert_eq!(initial_cards.len(), 8);
    let position = |scene: &Universe, id| {
        scene.world.get_component_by_id_as::<crate::engine::ecs::component::TransformComponent>(id)
            .unwrap().transform.translation
    };
    let first = position(&scene, initial_cards[0]);
    let fourth = position(&scene, initial_cards[3]);
    let fifth = position(&scene, initial_cards[4]);
    assert!(fourth[0] > first[0] && fourth[1] == first[1]);
    assert!(fifth[0] == first[0] && fifth[1] < first[1]);
    for (pin, path) in initial_cards.iter().copied().zip([
        "android/examples/dreams-of-fountains-droid.mms",
        "android/examples/puppy-droid.mms",
        "android/examples/mitten-first-person.mms",
        "android/examples/sakura-stage-lean.mms",
        "android/examples/sakura-stage-collision.mms",
        "android/examples/shell-server.mms",
        "android/examples/ttc-union-check.mms",
        "android/examples/noise-bench.mms",
    ]) {
        assert!(scene.world.all_components().any(|id| {
            scene.world.component_label(id) == Some("browser_page_icon")
                && std::iter::successors(Some(id), |&child| scene.world.parent_of(child)).any(|id| id == pin)
        }), "pin {path} needs the native file icon");
        scene.systems.rx.push_event(pin, EventSignal::Click {
            raycaster: pin, renderable: pin, hit_point: [0.0; 3], screen_pos_px: None,
        });
        for _ in 0..3 {
            scene.update(0.01, &Default::default());
        }
        assert_eq!(app_launch::take(), Some(LaunchRequest::Scene(path.into())));
    }
    pointer_select(&mut scene, 0);
    for _ in 0..3 {
        scene.update(0.01, &Default::default());
    }
    let launch = labeled_button(&scene, "Launch");
    scene.systems.rx.push_event(
        launch,
        EventSignal::Click {
            raycaster: launch,
            renderable: launch,
            hit_point: [0.0; 3],
            screen_pos_px: None,
        },
    );
    for _ in 0..3 {
        scene.update(0.01, &Default::default());
    }
    let request = app_launch::take();
    assert_eq!(
        request,
        Some(LaunchRequest::Scene("android/examples/dreams-of-fountains-droid.mms".into()))
    );

    let first_pin = cards(&scene)[0];
    let tack = scene.world.children_of(first_pin).iter().copied().find(|&id| {
        scene.world.component_label(id) == Some("thumbtack")
    }).unwrap();
    let frame = named(&scene, "launcher_left_pointer_frame");
    let pointer = named(&scene, "launcher_left_pointer");
    scene.world.set_parent(tack, Some(frame)).unwrap();
    scene.systems.rx.push_event(pointer, EventSignal::PointerGrabbed { pointer, target: tack });
    for _ in 0..3 { scene.update(0.01, &Default::default()); }
    assert_eq!(cards(&scene).len(), 7);
    let saved: serde_json::Value = serde_json::from_str(&app_launch::pins_json()).unwrap();
    assert!(saved.as_array().unwrap().iter().any(|record| {
        record["path"] == "android/examples/dreams-of-fountains-droid.mms" && record["hidden"] == true
    }));
    let mut scene = load();
    assert_eq!(cards(&scene).len(), 7);
    let tile = named(&scene, "browser_tile_0");
    let pointer = named(&scene, "launcher_left_pointer");
    let frame = named(&scene, "launcher_left_pointer_frame");
    let panel = named(&scene, "launcher_pins_panel");
    scene.command_queue.push_intent_now(frame, IntentValue::UpdateTransform {
        component_id: frame, translation: [-3.3, 1.835, -4.26],
        rotation_quat_xyzw: [0.0, 0.0, 0.0, 1.0], scale: [1.0; 3],
    });
    scene.systems.rx.push_event(tile, EventSignal::HoverStart {
        pointer, raycaster: pointer, renderable: tile, hit_point: [0.0; 3],
    });
    scene.update(0.01, &Default::default());
    scene.systems.rx.push_event(pointer, EventSignal::XrButtonDown {
        source_component: pointer, hand: ControllerHand::Left,
        control: XrButtonControl::LeftGrip, value: 1.0,
    });
    for _ in 0..3 {
        scene.update(0.01, &Default::default());
    }
    let card = *cards(&scene).last().unwrap();
    let tack = scene.world.children_of(panel).iter().copied().find(|&id| {
        scene.world.component_label(id) == Some("thumbtack")
    }).unwrap();
    let angle = std::f32::consts::FRAC_PI_4;
    scene.command_queue.push_intent_now(tack, IntentValue::UpdateTransform {
        component_id: tack, translation: [0.0, 0.020, 0.014],
        rotation_quat_xyzw: [angle.sin(), 0.0, 0.0, angle.cos()], scale: [3.0; 3],
    });
    scene.update(0.01, &Default::default());
    scene.systems.rx.push_event(pointer, EventSignal::PointerReleased { pointer, target: tack });
    for _ in 0..3 { scene.update(0.01, &Default::default()); }
    assert_eq!(scene.world.parent_of(tack), Some(card));
    let saved: serde_json::Value = serde_json::from_str(&app_launch::pins_json()).unwrap();
    assert_eq!(saved.as_array().unwrap().len(), 1);
    assert_eq!(saved[0]["path"], "android/examples/noise-bench.mms");
    assert_eq!(saved[0]["strength"], 1.0);
    assert!(app_launch::save_pins_json(&app_launch::pins_json().replace("android/examples/", "../")).is_err());
    let mut reopened = load();
    let restored = cards(&reopened)[0];
    assert_eq!(cards(&reopened).len(), 8);
    reopened.systems.rx.push_event(restored, EventSignal::Click {
        raycaster: restored, renderable: restored, hit_point: [0.0; 3], screen_pos_px: None,
    });
    for _ in 0..3 { reopened.update(0.01, &Default::default()); }
    assert_eq!(app_launch::take(), request);
    app_launch::set_enabled(false);
    app_launch::clear_pins_file();
    std::fs::remove_file(config).unwrap();
}

#[test]
fn launcher_theme_switches_lights_and_restores_choice_from_disk() {
    use crate::engine::app_launch;
    use crate::engine::ecs::component::{AmbientLightComponent, DirectionalLightComponent};

    let _lock = app_launch::TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let config = std::env::temp_dir().join(format!("mittens-launcher-theme-{}.json", std::process::id()));
    app_launch::set_settings_file(config.clone());
    app_launch::save_launcher_theme("light").unwrap();

    let load = || {
        let mut scene = Universe::new(World::default());
        scene
            .load_mms_source_at_path(
                include_str!("../../../android/examples/launcher.mms"),
                "android/examples/launcher.mms",
            )
            .unwrap();
        for _ in 0..4 {
            scene.update(0.01, &Default::default());
        }
        scene
    };
    let click = |scene: &mut Universe, name| {
        let target = named(scene, name);
        scene.systems.rx.push_event(
            target,
            EventSignal::Click {
                raycaster: target,
                renderable: target,
                hit_point: [0.0; 3],
                screen_pos_px: None,
            },
        );
        for _ in 0..4 {
            scene.update(0.01, &Default::default());
        }
    };
    let light_colors = |scene: &Universe| {
        let ambient = named(scene, "launcher_ambient_light");
        let key = named(scene, "launcher_key_light");
        (
            scene.world.get_component_by_id_as::<AmbientLightComponent>(ambient).unwrap().rgb,
            scene.world.get_component_by_id_as::<DirectionalLightComponent>(key).unwrap().color,
        )
    };

    let mut scene = load();
    let clouds = named(&scene, "launcher_cloud_banks");
    let dawn = named(&scene, "launcher_sky_light");
    assert_eq!(light_colors(&scene), ([0.40, 0.34, 0.38], [1.0, 0.88, 0.67]));
    click(&mut scene, "dock_theme");
    click(&mut scene, "launcher_theme_option_dark");
    assert_eq!(light_colors(&scene), ([0.16, 0.17, 0.32], [0.59, 0.70, 1.0]));
    assert!(scene.world.render_hidden_roots().any(|id| id == dawn));
    assert_eq!(named(&scene, "launcher_cloud_banks"), clouds);
    assert_eq!(app_launch::launcher_theme(), "dark");
    assert_eq!(light_colors(&load()), light_colors(&scene));

    click(&mut scene, "launcher_theme_option_light");
    let night = named(&scene, "launcher_sky_dark");
    assert!(scene.world.render_hidden_roots().any(|id| id == night));
    assert!(!scene.world.render_hidden_roots().any(|id| id == dawn));
    assert_eq!(app_launch::launcher_theme(), "light");
    std::fs::remove_file(config).unwrap();
    app_launch::clear_settings_file();
}

/// The Launch button must lay out a visible, hittable background quad: on the
/// headset the button text row rendered but the button did not, and clicks on
/// it did nothing. Prints the quad's placement next to the status text.
#[test]
fn launcher_launch_button_has_a_visible_hittable_quad() {
    use crate::engine::ecs::component::{RaycastableComponent, TransformComponent};
    let mut scene = Universe::new(World::default());
    scene
        .load_mms_source_at_path(
            include_str!("../../../android/examples/launcher.mms"),
            "android/examples/launcher.mms",
        )
        .unwrap();
    for _ in 0..5 {
        scene.update(0.01, &Default::default());
    }
    let world = &scene.world;
    let launch = labeled_button(&scene, "Launch");
    let world_matrix = |id| {
        world
            .get_component_by_id_as::<TransformComponent>(id)
            .map(|t| t.transform.matrix_world())
    };
    let bg = world
        .children_of(launch)
        .iter()
        .copied()
        .find(|&child| world.component_label(child) == Some("__bg"))
        .expect("Launch button has no generated __bg quad");
    let renderable = world
        .all_components()
        .find(|&id| {
            world.get_component_by_id_as::<RenderableComponent>(id).is_some()
                && std::iter::successors(Some(id), |&c| world.parent_of(c)).any(|a| a == bg)
        })
        .expect("Launch __bg has no renderable");
    let m = world_matrix(bg).expect("__bg transform");
    let scale_x = (m[0][0].powi(2) + m[0][1].powi(2) + m[0][2].powi(2)).sqrt();
    let scale_y = (m[1][0].powi(2) + m[1][1].powi(2) + m[1][2].powi(2)).sqrt();
    let status = named(&scene, "launcher_status");
    eprintln!(
        "launch __bg world translation={:?} size=({scale_x:.4}, {scale_y:.4}); status translation={:?}",
        [m[3][0], m[3][1], m[3][2]],
        world_matrix(status).map(|s| [s[3][0], s[3][1], s[3][2]]),
    );
    assert!(scale_x > 1e-4 && scale_y > 1e-4, "Launch __bg is degenerate");
    assert!(
        matches!(
            crate::engine::ecs::system::material_system::MaterialSystem::resolve_surface(
                world, renderable
            ),
            Some(crate::engine::ecs::system::material_system::SurfaceSource::Material(_))
        ),
        "Launch __bg must resolve a custom material for Android"
    );
    assert!(
        world.children_of(renderable).iter().any(|&child| {
            world.get_component_by_id_as::<RaycastableComponent>(child).is_some()
        }),
        "Launch __bg renderable is not raycastable"
    );
}
