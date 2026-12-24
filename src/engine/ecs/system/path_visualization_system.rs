//! The editor's "show paths" (docs/task/path-and-path-constraint.md): each
//! Path drawn as a pink emissive tube, straight runs between its samples
//! (every `STEP` metres or so), under the path's frame. Built while the row
//! is on and an editor is open, removed when either goes; nothing runs while
//! it's off.
use std::collections::HashMap;
use std::sync::Arc;

use crate::engine::ecs::component::{
    ColorComponent, EmissiveComponent, PathComponent, RaycastableComponent, RenderableComponent,
    SelectableComponent, SerializeComponent, TransformComponent,
};
use crate::engine::ecs::system::path_samples::PathSamples;
use crate::engine::ecs::system::pointer_system::nearest_ancestor_transform;
use crate::engine::ecs::{ComponentId, IntentValue, SignalEmitter, World};
use crate::engine::graphics::mesh::{CpuMesh, CpuVertex};
use crate::engine::graphics::primitives::{CpuMeshHandle, MaterialHandle};
use crate::engine::graphics::RenderAssets;
use crate::utils::math::{vec3_cross, vec3_len, vec3_normalize, vec3_sub};

const COLOR: [f32; 4] = [1.0, 0.25, 0.75, 1.0];
const EMISSIVE: f32 = 1.5;
const RADIUS: f32 = 0.06;
const SIDES: usize = 6;
/// About how long each straight run is: samples are skipped down to this.
const STEP: f32 = 2.0;

#[derive(Debug)]
struct PathMarker {
    root: ComponentId,
    frame: ComponentId,
    samples: Arc<PathSamples>,
}

#[derive(Debug, Default)]
pub struct PathVisualizationSystem {
    markers: HashMap<ComponentId, PathMarker>,
    /// Each path's tube mesh, kept across toggles while its samples last.
    meshes: HashMap<ComponentId, (Arc<PathSamples>, CpuMeshHandle)>,
}

impl PathVisualizationSystem {
    pub fn marker_count(&self) -> usize {
        self.markers.len()
    }

    pub fn tick_with_queue(
        &mut self,
        world: &mut World,
        assets: &mut RenderAssets,
        emit: &mut dyn SignalEmitter,
        visible: bool,
    ) {
        if !visible {
            for (_, marker) in self.markers.drain() {
                remove(marker.root, emit);
            }
            return;
        }
        let paths: Vec<ComponentId> = world.ids_of::<PathComponent>().collect();
        self.markers.retain(|path, marker| {
            let keep = paths.contains(path) && world.get_component_record(marker.root).is_some();
            if !keep {
                remove(marker.root, emit);
            }
            keep
        });
        self.meshes.retain(|path, _| paths.contains(path));
        for path in paths {
            let Some(frame) = nearest_ancestor_transform(world, path) else {
                continue;
            };
            let Some(samples) = world
                .get_component_by_id_as_mut::<PathComponent>(path)
                .map(|component| component.samples())
            else {
                continue;
            };
            if let Some(marker) = self.markers.get(&path) {
                if marker.frame == frame && Arc::ptr_eq(&marker.samples, &samples) {
                    continue;
                }
                let marker = self.markers.remove(&path).unwrap();
                remove(marker.root, emit);
            }
            let mesh = match self.meshes.get(&path) {
                Some((built, handle)) if Arc::ptr_eq(built, &samples) => *handle,
                _ => {
                    let handle = assets.register_mesh(tube_mesh(&samples));
                    self.meshes.insert(path, (samples.clone(), handle));
                    handle
                }
            };
            let root = spawn(world, emit, frame, mesh);
            self.markers.insert(path, PathMarker { root, frame, samples });
        }
    }
}

fn remove(root: ComponentId, emit: &mut dyn SignalEmitter) {
    emit.push_intent_now(root, IntentValue::RemoveSubtree { component_id: root });
}

fn spawn(
    world: &mut World,
    emit: &mut dyn SignalEmitter,
    frame: ComponentId,
    mesh: CpuMeshHandle,
) -> ComponentId {
    let root = world.add_component_boxed_named(
        "path_visualization_marker",
        Box::new(TransformComponent::new()),
    );
    let serialize = world.add_component(SerializeComponent::off());
    let selectable = world.add_component(SelectableComponent::off());
    let renderable = world.add_component(RenderableComponent::from_cpu_mesh_handle(
        mesh,
        MaterialHandle::TOON_MESH,
    ));
    let raycastable = world.add_component(RaycastableComponent::disabled());
    let color = world.add_component(ColorComponent::rgba(COLOR[0], COLOR[1], COLOR[2], COLOR[3]));
    let emissive = world.add_component(EmissiveComponent::new(EMISSIVE));
    let _ = world.add_child(root, serialize);
    let _ = world.add_child(root, selectable);
    let _ = world.add_child(root, renderable);
    let _ = world.add_child(renderable, raycastable);
    let _ = world.add_child(renderable, color);
    let _ = world.add_child(renderable, emissive);
    let _ = world.add_child(frame, root);
    world.init_component_tree(root, emit);
    root
}

/// Straight open tubes between samples about `STEP` apart (always the first
/// and last), each its own ring pair: no joins, as authored.
pub(crate) fn tube_mesh(samples: &PathSamples) -> CpuMesh {
    let stride = ((STEP / samples.spacing).round() as usize).max(1);
    let last = samples.positions.len() - 1;
    let mut nodes: Vec<[f32; 3]> = (0..=last).step_by(stride).map(|i| samples.positions[i]).collect();
    if last % stride != 0 {
        nodes.push(samples.positions[last]);
    }
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    for pair in nodes.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let d = vec3_sub(b, a);
        if vec3_len(d) < 1e-6 {
            continue;
        }
        let d = vec3_normalize(d);
        let helper = if d[1].abs() < 0.9 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] };
        let u = vec3_normalize(vec3_cross(helper, d));
        let v = vec3_cross(d, u);
        let base = vertices.len() as u32;
        for end in [a, b] {
            for j in 0..SIDES {
                let angle = std::f32::consts::TAU * j as f32 / SIDES as f32;
                let (sin, cos) = angle.sin_cos();
                let normal: [f32; 3] = std::array::from_fn(|k| u[k] * cos + v[k] * sin);
                vertices.push(CpuVertex {
                    pos: std::array::from_fn(|k| end[k] + normal[k] * RADIUS),
                    uv: [j as f32 / SIDES as f32, 0.0],
                    normal,
                });
            }
        }
        let sides = SIDES as u32;
        for j in 0..sides {
            let next = (j + 1) % sides;
            let (a0, a1, b0, b1) = (base + j, base + next, base + sides + j, base + sides + next);
            // Wound so the faces point outward.
            indices.extend_from_slice(&[a0, a1, b0, a1, b1, b0]);
        }
    }
    CpuMesh::new(vertices, indices)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tube_runs_between_samples_about_a_step_apart_and_faces_out() {
        let samples = PathSamples::from_points(
            &[[0.0, 0.0, 0.0, 0.0], [0.0, 0.0, 9.0, 0.0]],
            0.5,
            [0.0, 1.0, 0.0],
        );
        let mesh = tube_mesh(&samples);
        // Nodes at 0, 2, 4, 6, 8 and the end, 9: five runs.
        assert_eq!(mesh.vertices.len(), 5 * 2 * SIDES);
        for vertex in &mesh.vertices {
            let radial = [vertex.pos[0], vertex.pos[1], 0.0];
            assert!((vec3_len(radial) - RADIUS).abs() < 1e-5);
            // Normals point away from the axis.
            assert!(vertex.normal[0] * radial[0] + vertex.normal[1] * radial[1] > 0.0);
        }
        // The first triangle's winding agrees with its outward normal.
        let [i0, i1, i2] = [mesh.indices_u32[0], mesh.indices_u32[1], mesh.indices_u32[2]];
        let p = |i: u32| mesh.vertices[i as usize].pos;
        let face = vec3_cross(vec3_sub(p(i1), p(i0)), vec3_sub(p(i2), p(i0)));
        let n = mesh.vertices[i0 as usize].normal;
        let n1 = mesh.vertices[i1 as usize].normal;
        let outward: [f32; 3] = std::array::from_fn(|k| n[k] + n1[k]);
        assert!(face.iter().zip(outward).map(|(a, b)| a * b).sum::<f32>() > 0.0);
    }
}
