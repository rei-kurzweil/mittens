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
    assert_eq!(path.selector, "transform#map_root > transform#ring_block > transform > transform#deck");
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
    assert_eq!(path.selector, "transform#pickup_truck_0");
    assert_eq!((path.index, path.count), (0, 1));
}

#[test]
fn names_mmq_cannot_write_after_hash_use_an_attribute() {
    let mut world = World::default();
    let root = node(&mut world, None, "map_root");
    let odd = node(&mut world, Some(root), "deck 2");
    let path = node_path(&world, odd).unwrap();
    assert_eq!(path.selector, "transform#map_root > transform[name='deck 2']");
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
fn the_patch_region_finds_each_node_and_calls_its_methods() {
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
    let region = patch_region(&merged_entries(&[], &edits));
    assert!(region.starts_with(PATCH_BEGIN));
    assert!(region.trim_end().ends_with(PATCH_END));
    assert!(region.contains(
        "let n0 = editor_patch_node(\"transform#map_root > transform#ring_block > transform > transform#deck\", 0, 3)"
    ));
    assert!(region.contains("if n0 { n0.update_transform([18.0, 0.0, -1.5], [0.0, 0.0, 0.0], [1.0, 1.0, 1.0]) }"));
    assert!(region.contains("if n1 { n1.remove_subtree() }"));
    let tokens = crate::scripting::tokenizer::MeowMeowTokenizer::new(&region)
        .tokenize()
        .expect("the region tokenizes");
    assert!(
        crate::scripting::parser::MeowMeowParser::new(tokens)
            .parse_program()
            .is_ok(),
        "{region}"
    );
}

#[test]
fn saving_replaces_the_region_and_keeps_the_rest_of_the_scene() {
    let scene = "// A scene\nradio_tower_scene({ morning = true })\n";
    let first = with_patch_region(scene, Some("REGION_A\n"));
    assert_eq!(first, "// A scene\nradio_tower_scene({ morning = true })\n\nREGION_A\n");
    let region = |body: &str| format!("{PATCH_BEGIN}\n{body}\n{PATCH_END}\n");
    let saved = with_patch_region(scene, Some(&region("one")));
    let again = with_patch_region(&saved, Some(&region("two")));
    assert_eq!(again, format!("{}\n{}", scene, region("two")));
    // An empty edit set takes the region out again.
    assert_eq!(with_patch_region(&again, None), scene);
}

fn entry(selector: &str, index: usize, action: &str) -> RegionEntry {
    RegionEntry {
        selector: selector.to_owned(),
        index,
        count: 4,
        action: action.to_owned(),
    }
}

#[test]
fn a_written_region_reads_back_as_the_same_entries() {
    let entries = vec![
        entry("transform#fountain_ring_3", 0, "update_transform([1.0, 0.0, -2.5], [0.0, 0.3, 0.0], [1.0, 1.0, 1.0])"),
        entry("transform#map_root > transform[name='deck 2']", 2, "remove_subtree()"),
    ];
    assert_eq!(parse_region_entries(&patch_region(&entries)), entries);
}

#[test]
fn saving_keeps_earlier_runs_moves_and_replaces_those_moved_again() {
    let mut world = World::default();
    let parts = build(&mut world, 3);
    world
        .get_component_by_id_as_mut::<TransformComponent>(parts[1])
        .unwrap()
        .transform
        .translation = [5.0, 0.0, 0.0];
    let mut edits = SceneEdits::default();
    edits.record_transform(&world, parts[1]);
    let moved_again = node_path(&world, parts[1]).unwrap();
    let existing = vec![
        entry("transform#fountain_truss_7", 0, "update_transform([2.0, 1.0, 0.0], [0.0, 0.0, 0.0], [1.0, 1.0, 1.0])"),
        entry(&moved_again.selector, moved_again.index, "update_transform([9.0, 9.0, 9.0], [0.0, 0.0, 0.0], [1.0, 1.0, 1.0])"),
    ];
    let merged = merged_entries(&existing, &edits);
    assert_eq!(merged.len(), 2);
    assert_eq!(merged[0], existing[0]);
    assert_eq!(merged[1].selector, moved_again.selector);
    assert!(merged[1].action.starts_with("update_transform([5.0, 0.0, 0.0]"));
}

#[test]
fn saving_twice_without_changes_writes_the_same_file() {
    let mut world = World::default();
    let parts = build(&mut world, 2);
    let mut edits = SceneEdits::default();
    edits.record_transform(&world, parts[0]);
    let scene = "radio_tower_scene({ morning = true })\n";
    let save = |source: &str| {
        let existing = existing_region(source).map(parse_region_entries).unwrap_or_default();
        let entries = merged_entries(&existing, &edits);
        with_patch_region(source, Some(&patch_region(&entries)))
    };
    let once = save(scene);
    assert_eq!(save(&once), once);
}
