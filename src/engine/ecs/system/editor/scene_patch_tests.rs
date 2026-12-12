use super::*;
use crate::engine::ecs::component::TransformComponent;

fn node(world: &mut World, parent: Option<ComponentId>, name: &str) -> ComponentId {
    let id = world.add_component_boxed_named(name, Box::new(TransformComponent::new()));
    if let Some(parent) = parent {
        world.add_child(parent, id).unwrap();
    }
    id
}

/// A scene shaped like a script-built map: a uniquely named root, a loop of
/// identically named blocks, each with an unnamed wrapper and a named part.
fn build(world: &mut World, blocks: usize) -> Vec<ComponentId> {
    let root = node(world, None, "map_root");
    let mut parts = Vec::new();
    for _ in 0..blocks {
        let block = node(world, Some(root), "ring_block");
        let wrapper = node(world, Some(block), "");
        parts.push(node(world, Some(wrapper), "deck"));
    }
    parts
}

#[test]
fn a_loop_built_node_resolves_to_the_same_place_in_a_second_build() {
    let mut first = World::default();
    let parts = build(&mut first, 4);
    let path = node_path(&first, parts[2]).unwrap();
    assert_eq!(path.selector, "Transform#map_root > Transform#ring_block > Transform > Transform#deck");
    assert_eq!((path.index, path.count), (2, 4));

    let mut second = World::default();
    // Something else spawned first (an NPC) must not shift the match.
    node(&mut second, None, "");
    let rebuilt = build(&mut second, 4);
    let found = query_all_matches(&second, &path.selector);
    assert_eq!(found.len(), path.count);
    assert_eq!(found[path.index], rebuilt[2]);
}

#[test]
fn a_uniquely_named_node_is_its_own_anchor() {
    let mut world = World::default();
    let root = node(&mut world, None, "map_root");
    let truck = node(&mut world, Some(root), "pickup_truck_0");
    let path = node_path(&world, truck).unwrap();
    assert_eq!(path.selector, "Transform#pickup_truck_0");
    assert_eq!((path.index, path.count), (0, 1));
}

#[test]
fn names_mmq_cannot_write_after_hash_use_an_attribute() {
    let mut world = World::default();
    let root = node(&mut world, None, "map_root");
    let odd = node(&mut world, Some(root), "deck 2");
    let path = node_path(&world, odd).unwrap();
    assert_eq!(path.selector, "Transform#map_root > Transform[name='deck 2']");
    assert_eq!(query_all_matches(&world, &path.selector), vec![odd]);
}

#[test]
fn euler_angles_round_trip_through_update_transforms_order() {
    for euler in [
        [0.0, 0.0, 0.0],
        [0.3, -1.1, 0.7],
        [-0.35, std::f32::consts::FRAC_PI_2 * 0.5, 2.5],
        [1.2, 0.4, -2.9],
    ] {
        let q = TransformComponent::new()
            .with_rotation_euler(euler[0], euler[1], euler[2])
            .transform
            .rotation;
        let back = quat_to_euler_xyz(q);
        let again = TransformComponent::new()
            .with_rotation_euler(back[0], back[1], back[2])
            .transform
            .rotation;
        // Same rotation (q and -q are the same).
        let dot: f32 = (0..4).map(|i| q[i] * again[i]).sum();
        assert!(dot.abs() > 0.99999, "{euler:?} -> {back:?}");
    }
}

#[test]
fn recording_keeps_one_entry_per_node_and_the_latest_transform() {
    let mut world = World::default();
    let parts = build(&mut world, 2);
    let mut edits = SceneEdits::default();
    assert!(edits.record_transform(&world, parts[1]));
    world
        .get_component_by_id_as_mut::<TransformComponent>(parts[1])
        .unwrap()
        .transform
        .translation = [1.0, 2.0, 3.0];
    assert!(edits.record_transform(&world, parts[1]));
    assert_eq!(edits.entries.len(), 1);
    let SceneEditKind::Transform(trs) = &edits.entries[0].kind else {
        panic!("a transform edit")
    };
    assert_eq!(trs.translation, [1.0, 2.0, 3.0]);
    assert!(edits.record_removed(&world, parts[0]));
    assert_eq!(edits.entries.len(), 2);
}

#[test]
fn the_patch_source_finds_each_node_and_calls_its_methods() {
    let mut world = World::default();
    let parts = build(&mut world, 3);
    world
        .get_component_by_id_as_mut::<TransformComponent>(parts[0])
        .unwrap()
        .transform
        .translation = [18.0, 0.0, -1.5];
    let mut edits = SceneEdits::default();
    edits.record_transform(&world, parts[0]);
    edits.record_removed(&world, parts[2]);
    let source = patch_source("map.mms", &edits);
    assert!(source.contains("export fn apply_patch() {"));
    assert!(source.contains(
        "let n0 = patch_node(\"Transform#map_root > Transform#ring_block > Transform > Transform#deck\", 0, 3)"
    ));
    assert!(source.contains("if n0 { n0.update_transform([18.0, 0.0, -1.5], [0.0, 0.0, 0.0], [1.0, 1.0, 1.0]) }"));
    assert!(source.contains("if n1 { n1.remove_subtree() }"));
    let tokens = crate::scripting::tokenizer::MeowMeowTokenizer::new(&source)
        .tokenize()
        .expect("the patch tokenizes");
    assert!(
        crate::scripting::parser::MeowMeowParser::new(tokens)
            .parse_program()
            .is_ok(),
        "{source}"
    );
}

#[test]
fn the_patch_file_sits_beside_the_scene() {
    assert_eq!(
        patch_path_for_scene(Path::new("examples/radio-morning.mms")),
        PathBuf::from("examples/radio-morning.patch.mms")
    );
}
