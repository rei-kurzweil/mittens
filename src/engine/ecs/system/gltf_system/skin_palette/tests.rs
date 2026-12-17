use super::super::GLTFSystem;
use crate::engine::ecs::component::{GLTFComponent, RenderableComponent, TransformComponent};
use crate::engine::ecs::system::{RenderableSystem, SkinnedMeshSystem};
use crate::engine::ecs::{CommandQueue, World};
use crate::engine::graphics::VisualWorld;
use serde_json::json;

fn fixture(weighted_slot: Option<u8>) -> Vec<u8> {
    let mut binary = Vec::new();
    for value in [0.0f32, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0] {
        binary.extend_from_slice(&value.to_le_bytes());
    }
    for joint in [weighted_slot.unwrap_or(2), 3, 0] {
        binary.extend_from_slice(&[joint, 1, 1, 1].repeat(3));
    }
    for weight in [if weighted_slot.is_some() { 1.0f32 } else { 0.0 }, 1.0, 0.0] {
        for value in [weight, 0.0, 0.0, 0.0].repeat(3) {
            binary.extend_from_slice(&value.to_le_bytes());
        }
    }
    for i in 0..4 {
        for value in [
            1.0f32, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, i as f32, 0.0, 0.0, 1.0,
        ] {
            binary.extend_from_slice(&value.to_le_bytes());
        }
    }

    let document = json!({
        "asset": { "version": "2.0" },
        "scene": 0,
        "scenes": [{"nodes": [0, 4, 5, 6, 7]}],
        "nodes": [
            {"name": "RigRoot", "children": [1, 2, 3]},
            {"name": "SpringTip"},
            {"name": "FirstWeighted"},
            {"name": "SecondWeighted"},
            {"name": "SharedA", "mesh": 0, "skin": 0},
            {"name": "SharedB", "mesh": 0, "skin": 1},
            {"name": "Additional", "mesh": 1, "skin": 0},
            {"name": "NoWeights", "mesh": 2, "skin": 2}
        ],
        "skins": [
            {"joints": [0, 1, 2, 3], "inverseBindMatrices": 7},
            {"joints": [0, 1, 2]},
            {"joints": [0, 1]}
        ],
        "meshes": [
            {"primitives": [{"attributes": {"POSITION": 0, "JOINTS_0": 1, "WEIGHTS_0": 4}}]},
            {"primitives": [{"attributes": {"POSITION": 0, "JOINTS_0": 2, "WEIGHTS_0": 5}}]},
            {"primitives": [{"attributes": {"POSITION": 0, "JOINTS_0": 3, "WEIGHTS_0": 6}}]}
        ],
        "buffers": [{"byteLength": binary.len()}],
        "bufferViews": [
            {"buffer": 0, "byteOffset": 0, "byteLength": 36},
            {"buffer": 0, "byteOffset": 36, "byteLength": 12},
            {"buffer": 0, "byteOffset": 48, "byteLength": 12},
            {"buffer": 0, "byteOffset": 60, "byteLength": 12},
            {"buffer": 0, "byteOffset": 72, "byteLength": 48},
            {"buffer": 0, "byteOffset": 120, "byteLength": 48},
            {"buffer": 0, "byteOffset": 168, "byteLength": 48},
            {"buffer": 0, "byteOffset": 216, "byteLength": 256}
        ],
        "accessors": [
            {"bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3", "min": [0, 0, 0], "max": [1, 1, 0]},
            {"bufferView": 1, "componentType": 5121, "count": 3, "type": "VEC4"},
            {"bufferView": 2, "componentType": 5121, "count": 3, "type": "VEC4"},
            {"bufferView": 3, "componentType": 5121, "count": 3, "type": "VEC4"},
            {"bufferView": 4, "componentType": 5126, "count": 3, "type": "VEC4"},
            {"bufferView": 5, "componentType": 5126, "count": 3, "type": "VEC4"},
            {"bufferView": 6, "componentType": 5126, "count": 3, "type": "VEC4"},
            {"bufferView": 7, "componentType": 5126, "count": 4, "type": "MAT4"}
        ],
    });
    let mut json = serde_json::to_vec(&document).unwrap();
    json.resize(json.len().next_multiple_of(4), b' ');
    let glb = gltf::binary::Glb {
        header: gltf::binary::Header {
            magic: *b"glTF",
            version: 2,
            length: 0,
        },
        json: json.into(),
        bin: Some(binary.into()),
    };
    glb.to_vec().unwrap()
}

struct Asset(std::path::PathBuf);

impl Asset {
    fn new(weighted_slot: Option<u8>) -> Self {
        let path =
            std::env::temp_dir().join(format!("mittens-palette-{}.glb", uuid::Uuid::new_v4()));
        std::fs::write(&path, fixture(weighted_slot)).unwrap();
        Self(path)
    }

    fn uri(&self) -> &str {
        self.0.to_str().unwrap()
    }
}

impl Drop for Asset {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

#[test]
fn import_compacts_shared_palettes_and_keeps_full_armature() {
    let asset = Asset::new(Some(2));
    let mut world = World::default();
    let anchor = world.add_component(TransformComponent::new());
    let gltf = world.add_component(GLTFComponent::new(asset.uri()));
    world.add_child(anchor, gltf).unwrap();

    let mut system = GLTFSystem::new();
    system.register_component(gltf);
    let mut visuals = VisualWorld::default();
    let mut skinned = SkinnedMeshSystem::new();
    system.tick_with_queue(
        &mut world,
        &mut visuals,
        &mut skinned,
        &mut RenderableSystem::default(),
        &mut CommandQueue::new(),
        0.0,
    );

    let loaded = system.resources_by_uri.values().next().unwrap();
    for (slot, expected) in [[0, 0, 0, 0], [1, 0, 0, 0], [0, 0, 0, 0]]
        .into_iter()
        .enumerate()
    {
        let mesh = loaded.meshes[slot].mesh.as_ref().unwrap();
        assert_eq!(mesh.joints0.as_deref().unwrap(), [expected; 3]);
        let weight = if slot == 2 { 0.0 } else { 1.0 };
        assert_eq!(
            mesh.weights0.as_deref().unwrap(),
            [[weight, 0.0, 0.0, 0.0]; 3]
        );
    }

    let gltf_component = world.get_component_by_id_as::<GLTFComponent>(gltf).unwrap();
    assert!(gltf_component.spawned);
    assert_eq!(gltf_component.armature_joint_transforms.len(), 4);
    let root = world.find_component(anchor, "#RigRoot").unwrap();
    let spring_tip = world.find_component(anchor, "#SpringTip").unwrap();
    assert!(
        gltf_component
            .armature_joint_transforms
            .contains(&spring_tip)
    );
    assert_eq!(world.parent_of(spring_tip), Some(root));
    let first = world.find_component(anchor, "#FirstWeighted").unwrap();
    let second = world.find_component(anchor, "#SecondWeighted").unwrap();

    for (node, asset_joints, transforms) in [
        ("#SharedA", &[2, 3][..], &[Some(first), Some(second)][..]),
        ("#SharedB", &[2][..], &[Some(first)][..]),
        ("#NoWeights", &[0][..], &[Some(root)][..]),
    ] {
        let mesh = world.find_component(anchor, node).unwrap();
        let renderable = world
            .children_of(mesh)
            .iter()
            .copied()
            .find(|&child| {
                world
                    .get_component_by_id_as::<RenderableComponent>(child)
                    .is_some()
            })
            .unwrap();
        let skin = skinned.skin_id_for_renderable(renderable).unwrap();
        assert_eq!(visuals.skin(skin).unwrap().joint_node_indices, asset_joints);
        assert_eq!(
            skinned.instance_joints_for_skin(gltf, skin).unwrap(),
            transforms
        );
        if node == "#SharedA" {
            let inverse_bind = &visuals.skin(skin).unwrap().inverse_bind_matrices;
            assert_eq!(inverse_bind[0][3][0], 2.0);
            assert_eq!(inverse_bind[1][3][0], 3.0);
        }
    }
}

#[test]
fn import_rejects_weighted_joint_outside_one_of_its_skins() {
    let asset = Asset::new(Some(3));
    let error = GLTFSystem::load_gltf_resources(asset.uri(), None).unwrap_err();
    assert!(
        error.contains("weights joint 3 but a skin binding has only 3 joints"),
        "{error}"
    );
}

#[test]
fn all_zero_shared_mesh_keeps_a_valid_slot_in_each_skin() {
    let asset = Asset::new(None);
    let loaded = GLTFSystem::load_gltf_resources(asset.uri(), None).unwrap();
    assert_eq!(loaded.skins[0].joints, [0, 3]);
    assert_eq!(loaded.skins[1].joints, [0]);
    let shared = loaded.meshes[0].mesh.as_ref().unwrap();
    assert_eq!(shared.joints0.as_deref().unwrap(), [[0; 4]; 3]);
}
