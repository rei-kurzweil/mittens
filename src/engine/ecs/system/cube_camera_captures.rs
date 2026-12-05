//! CubeCamera bakes on the camera-capture path: each asked-for bake becomes
//! one capture view per enabled face, from the probe's world position; the
//! renderer copies each view into its layer of the probe's cube texture
//! (`capture.cube.<guid>`) and reports the bake done after the last face.
use super::{Camera3D, invert_affine_transform, transform_from_matrix_world};
use crate::engine::ecs::World;
use crate::engine::ecs::component::{CubeCameraComponent, RenderableComponent};
use crate::engine::ecs::system::TransformSystem;
use crate::engine::graphics::VisualWorld;
use crate::engine::graphics::primitives::InstanceHandle;
use crate::engine::graphics::visual_world::{CameraData, VisualCameraCapture};

/// Faces by world direction (+x -x +y -y +z -z): the cube layer each is
/// copied into, and the camera's forward and up.
///
/// Vulkan's cube faces are laid out left-handed. Rendered with ordinary
/// right-handed cameras, the stored cube is the world mirrored in z, so
/// world +z lands in layer 5 (-Z) and the +y/-y faces turn to keep +x to
/// the right; shaders sample a world direction `d` as `vec3(d.x, d.y, -d.z)`.
pub(crate) const FACES: [(u32, [f32; 3], [f32; 3]); 6] = [
    (0, [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
    (1, [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
    (2, [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]),
    (3, [0.0, -1.0, 0.0], [0.0, 0.0, -1.0]),
    (5, [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]),
    (4, [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]),
];

/// Hand the renderer each asked-for bake, one view per enabled face.
pub(super) fn publish(world: &mut World, visuals: &mut VisualWorld) {
    let probes: Vec<_> = world
        .ids_of::<CubeCameraComponent>()
        .filter(|&id| {
            world
                .get_component_by_id_as::<CubeCameraComponent>(id)
                .is_some_and(|probe| probe.bake_requests > 0)
        })
        .collect();
    for component in probes {
        let Some(probe) = world.get_component_by_id_as::<CubeCameraComponent>(component) else {
            continue;
        };
        let (size, faces, z_near, z_far, exclude) =
            (probe.size, probe.faces, probe.z_near, probe.z_far, probe.exclude);
        let Some(model) = TransformSystem::world_model(world, component) else {
            continue;
        };
        let position = [model[3][0], model[3][1], model[3][2]];
        let guid = world
            .get_component_node(component)
            .map(|node| node.guid)
            .unwrap_or_default();
        let target_key = CubeCameraComponent::capture_selector(guid);
        let excluded_instance = exclude.and_then(|node| first_instance(world, node));
        let proj = Camera3D::perspective_rh_zo(90f32.to_radians(), 1.0, z_near, z_far);
        let enabled: Vec<_> = FACES
            .iter()
            .enumerate()
            .filter(|(face, _)| faces & (1 << face) != 0)
            .map(|(_, face)| *face)
            .collect();
        let last = enabled.len().saturating_sub(1);
        for (index, (layer, forward, up)) in enabled.into_iter().enumerate() {
            let model = face_model(position, forward, up);
            visuals.push_camera_capture(VisualCameraCapture {
                component,
                target_key: target_key.clone(),
                camera: CameraData {
                    view: invert_affine_transform(&model),
                    proj,
                    transform: transform_from_matrix_world(model),
                },
                extent: [size, size],
                cube_face: Some(layer),
                excluded_instance,
                completes: index == last,
            });
        }
        if let Some(probe) = world.get_component_by_id_as_mut::<CubeCameraComponent>(component) {
            probe.bake_requests = 0;
        }
    }
}

/// A camera at `position` looking along `forward` (its local -Z) with `up`
/// as its local +Y.
fn face_model(position: [f32; 3], forward: [f32; 3], up: [f32; 3]) -> [[f32; 4]; 4] {
    let right = [
        forward[1] * up[2] - forward[2] * up[1],
        forward[2] * up[0] - forward[0] * up[2],
        forward[0] * up[1] - forward[1] * up[0],
    ];
    [
        [right[0], right[1], right[2], 0.0],
        [up[0], up[1], up[2], 0.0],
        [-forward[0], -forward[1], -forward[2], 0.0],
        [position[0], position[1], position[2], 1.0],
    ]
}

/// The first published renderable at or below `node`.
fn first_instance(world: &World, node: crate::engine::ecs::ComponentId) -> Option<InstanceHandle> {
    if let Some(handle) = world
        .get_component_by_id_as::<RenderableComponent>(node)
        .and_then(|renderable| renderable.handle)
    {
        return Some(handle);
    }
    world
        .children_of(node)
        .iter()
        .find_map(|&child| first_instance(world, child))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each face camera, read through Vulkan's cube addressing of the z-
    /// mirrored direction, sees what the world shows that way: the centre
    /// of layer L looks along the face's forward, and the layer's +s edge
    /// lies along the camera's right.
    #[test]
    fn face_cameras_match_vulkan_cube_layers_with_z_mirrored() {
        // Vulkan's (major axis, sc, tc) table, as directions of +s and +t.
        let layer_axes: [([f32; 3], [f32; 3], [f32; 3]); 6] = [
            ([1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, -1.0, 0.0]),
            ([-1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, -1.0, 0.0]),
            ([0.0, 1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
            ([0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, -1.0]),
            ([0.0, 0.0, 1.0], [1.0, 0.0, 0.0], [0.0, -1.0, 0.0]),
            ([0.0, 0.0, -1.0], [-1.0, 0.0, 0.0], [0.0, -1.0, 0.0]),
        ];
        let mirror = |v: [f32; 3]| [v[0], v[1], -v[2]];
        for (layer, forward, up) in FACES {
            let (major, s, t) = layer_axes[layer as usize];
            let model = face_model([0.0; 3], forward, up);
            let right = [model[0][0], model[0][1], model[0][2]];
            // The world direction the layer's centre stores, and its +s and
            // down (+t) edges, all through the z mirror.
            assert_eq!(mirror(major), forward, "layer {layer} centre");
            assert_eq!(mirror(s), right, "layer {layer} +s");
            assert_eq!(mirror(t), up.map(|v| -v), "layer {layer} +t (image down)");
        }
    }
}
