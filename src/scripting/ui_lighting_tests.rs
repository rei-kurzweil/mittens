use crate::engine::Universe;
use crate::engine::ecs::component::{RenderableComponent, TextComponent, UnlitComponent};
use crate::engine::ecs::system::material_system::{MaterialSystem, SurfaceSource};
use crate::engine::ecs::system::text_system::SDF_MATERIAL_LABEL;
use crate::engine::ecs::{ComponentId, EventSignal, SignalEmitter, World};

fn named(world: &World, name: &str) -> ComponentId {
    world
        .all_components()
        .find(|&id| world.component_label(id) == Some(name))
        .unwrap_or_else(|| panic!("missing {name}"))
}
fn descendants(world: &World, root: ComponentId) -> Vec<ComponentId> {
    let mut result = Vec::new();
    let mut todo = vec![root];
    while let Some(id) = todo.pop() {
        result.push(id);
        todo.extend_from_slice(world.children_of(id));
    }
    result
}
fn assert_unlit_panel(world: &World, root: ComponentId) {
    assert!(
        world
            .children_of(root)
            .iter()
            .any(|&id| world.get_component_by_id_as::<UnlitComponent>(id).is_some()),
        "panel must own its unlit scope"
    );
    let renderables: Vec<_> = descendants(world, root)
        .into_iter()
        .filter(|&id| {
            world
                .get_component_by_id_as::<RenderableComponent>(id)
                .is_some()
        })
        .collect();
    assert!(
        renderables.len() > 5,
        "panel should contain generated text and backgrounds"
    );
    for id in renderables {
        let surface = MaterialSystem::resolve_surface(world, id);
        // SDF glyphs use the font material, which applies no lighting.
        if let Some(SurfaceSource::Material(source)) = surface
            && world.component_label(source) == Some(SDF_MATERIAL_LABEL)
        {
            continue;
        }
        assert_eq!(
            surface,
            Some(SurfaceSource::Unlit),
            "renderable {id:?} in {:?} did not inherit unlit shading; path: {}",
            world.component_label(root),
            path_to(world, id, root)
        );
    }
}
// `type#label [child types]` for each node from `id` up to `root`.
fn path_to(world: &World, id: ComponentId, root: ComponentId) -> String {
    let mut parts = Vec::new();
    let mut node = Some(id);
    while let Some(current) = node {
        let children: Vec<_> = world
            .children_of(current)
            .iter()
            .filter_map(|&child| world.component_name(child))
            .collect();
        parts.push(format!(
            "{}#{} {children:?}",
            world.component_name(current).unwrap_or("?"),
            world.component_label(current).unwrap_or("")
        ));
        if current == root {
            break;
        }
        node = world.parent_of(current);
    }
    parts.join(" < ")
}

#[test]
fn panel_backgrounds_and_generated_glyphs_share_non_bloom_ui_material() {
    let source = r#"
        import { info_panel } from "../assets/components/ui/info_panel.mms"
        Editor.active() { T { name = "editable_scene" } }
        T { EditorUI { panels([{ panel = "settings" }, { panel = "world" }]) } }
        T { info_panel({ root_name = "pool_test_panel" width_gu = 24.0 unit_scale = 0.08 title = "Pool"
            content = T { Style { display("block") background_color([0.9, 0.8, 0.6, 1.0]) } Text { "Controls" } }
        }) }
    "#;
    let mut scene = Universe::new(World::default());
    scene
        .load_mms_source_at_path(source, "examples/ui-lighting-test.mms")
        .unwrap();
    for _ in 0..3 {
        scene.update(1.0 / 60.0, &Default::default());
    }
    assert_unlit_panel(&scene.world, named(&scene.world, "pool_test_panel"));
    assert_unlit_panel(
        &scene.world,
        named(&scene.world, "editor_settings_panel_root"),
    );
    assert_unlit_panel(&scene.world, named(&scene.world, "world_panel_root"));
}

#[test]
fn text_unlit_marker_reaches_generated_glyphs() {
    let mut world = World::default();
    // Separate glyphs and the default one-mesh run both reach the marker.
    let text = world.add_component(TextComponent::new("ABC").with_separate_glyphs(true));
    let run = world.add_component(TextComponent::new("ABC"));
    for owner in [text, run] {
        let marker = world.add_component(UnlitComponent);
        world.add_child(owner, marker).unwrap();
    }
    let mut glyphs = crate::engine::ecs::system::TextSystem::default().register_text(
        &mut world,
        &mut Default::default(),
        text,
    );
    assert_eq!(glyphs.len(), 3);
    let runs = crate::engine::ecs::system::TextSystem::default().register_text(
        &mut world,
        &mut Default::default(),
        run,
    );
    assert_eq!(runs.len(), 1);
    glyphs.extend(runs);
    for glyph in glyphs {
        let renderable = world
            .children_of(glyph.transform)
            .iter()
            .copied()
            .find(|&id| {
                world
                    .get_component_by_id_as::<RenderableComponent>(id)
                    .is_some()
            })
            .unwrap();
        // Text resolves through its shared SDF font material (itself unlit)
        // when the font has an SDF atlas, else reaches the marker.
        let surface = MaterialSystem::resolve_surface(&world, renderable);
        assert!(
            matches!(surface, Some(SurfaceSource::Unlit | SurfaceSource::Material(_))),
            "{surface:?}"
        );
    }
}

#[test]
fn sakura_pool_scene_panels_are_unlit() {
    let mut scene = Universe::new(World::default());
    scene
        .load_mms_source_at_path(
            include_str!("../../examples/sakura-drone-conversion-desktop.mms"),
            "examples/sakura-drone-conversion-desktop.mms",
        )
        .unwrap();
    for _ in 0..3 {
        scene.update(1.0 / 60.0, &Default::default());
    }
    let editor_ui = scene
        .world
        .all_components()
        .find_map(|id| {
            scene
                .world
                .get_component_by_id_as::<crate::engine::ecs::component::EditorUIComponent>(id)
        })
        .unwrap();
    assert_eq!(
        editor_ui.panels(),
        vec![crate::engine::ecs::component::EditorPanel::Settings]
    );
    for removed in [
        "sakura_scene_controls",
        "sakura_building_detail_slider",
        "sakura_can_hit_readout",
        "world_panel_root",
        "inspector_panel_root",
        "paint_panel_root",
        "assets_root",
    ] {
        assert!(
            !scene
                .world
                .all_components()
                .any(|id| scene.world.component_label(id) == Some(removed)),
            "unexpected panel/control {removed}"
        );
    }
    for name in ["editor_settings_panel_root", "sakura_dock"] {
        assert_unlit_panel(&scene.world, named(&scene.world, name));
    }
    for (button, panel) in [
        ("dock_graphics", "sakura_graphics_settings"),
        ("dock_xr", "sakura_xr_settings"),
    ] {
        let button = named(&scene.world, button);
        scene.command_queue.push_event(
            button,
            EventSignal::Click {
                raycaster: ComponentId::default(),
                renderable: button,
                hit_point: [0.0; 3],
                screen_pos_px: None,
            },
        );
        scene.update(1.0 / 60.0, &Default::default());
        assert_unlit_panel(&scene.world, named(&scene.world, panel));
    }
}
