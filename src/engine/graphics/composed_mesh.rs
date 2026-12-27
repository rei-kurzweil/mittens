//! What mesh operators take and return: one flat mesh, and which of its
//! triangles belong to which part.
//!
//! Parts are numbers, not components, so identical objects can share the
//! result; whoever composed it knows what each number stands for
//! ([`PartTable`](super::part_table::PartTable) for `CombineMesh`).
use std::ops::Range;

use super::mesh::{CpuMesh, CpuVertex};
use crate::utils::math::{mat4_mul_vec4, vec3_cross, vec3_dot, vec3_normalize};

#[derive(Debug, Clone, Default)]
pub struct ComposedMesh {
    vertices: Vec<CpuVertex>,
    indices: Vec<u32>,
    /// Each part's run of `indices`, in order and without gaps.
    parts: Vec<Range<usize>>,
}

impl ComposedMesh {
    /// An operator's result. `parts` cover `indices` in order.
    pub(crate) fn from_parts(
        vertices: Vec<CpuVertex>,
        indices: Vec<u32>,
        parts: Vec<Range<usize>>,
    ) -> Self {
        debug_assert_eq!(parts.last().map_or(0, |part| part.end), indices.len());
        Self {
            vertices,
            indices,
            parts,
        }
    }

    /// Add a triangle list as the next part, carried into this mesh's frame
    /// by `model`. Normals come out at unit length, so without any baked
    /// occlusion (`ao_bake::bake_vertices`): that is worked out for the whole.
    pub fn push(
        &mut self,
        model: [[f32; 4]; 4],
        vertices: impl IntoIterator<Item = CpuVertex>,
        indices: &[u32],
    ) {
        let end = self.indices.len();
        self.parts.push(end..end);
        self.extend(model, vertices, indices);
    }

    /// Add more triangles to the last part (the first, if there is none).
    pub fn extend(
        &mut self,
        model: [[f32; 4]; 4],
        vertices: impl IntoIterator<Item = CpuVertex>,
        indices: &[u32],
    ) {
        let base = self.vertices.len() as u32;
        let normals = normal_matrix(model);
        self.vertices.extend(vertices.into_iter().map(|v| {
            let p = mat4_mul_vec4(model, [v.pos[0], v.pos[1], v.pos[2], 1.0]);
            CpuVertex {
                pos: [p[0], p[1], p[2]],
                normal: vec3_normalize(std::array::from_fn(|i| {
                    (0..3).map(|j| normals[j][i] * v.normal[j]).sum()
                })),
                uv: v.uv,
            }
        }));
        self.indices.extend(indices.iter().map(|index| base + index));
        let end = self.indices.len();
        match self.parts.last_mut() {
            Some(part) => part.end = end,
            None => self.parts.push(0..end),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.vertices.is_empty()
    }

    pub fn vertices(&self) -> &[CpuVertex] {
        &self.vertices
    }

    pub fn indices(&self) -> &[u32] {
        &self.indices
    }

    /// Each part's triangles, as a range of the mesh's indices.
    pub fn parts(&self) -> &[Range<usize>] {
        &self.parts
    }

    pub fn into_mesh(self) -> CpuMesh {
        CpuMesh::new(self.vertices, self.indices)
    }
}

/// Columns that carry a normal by `model`, up to its length: the inverse
/// transpose, so it stays square to a surface stretched unevenly. Written as
/// cofactors, which also hold for a model flattened to a plane.
fn normal_matrix(model: [[f32; 4]; 4]) -> [[f32; 3]; 3] {
    let [x, y, z] = [0, 1, 2].map(|c| [model[c][0], model[c][1], model[c][2]]);
    let columns = [vec3_cross(y, z), vec3_cross(z, x), vec3_cross(x, y)];
    let side = if vec3_dot(x, columns[0]) < 0.0 { -1.0 } else { 1.0 };
    columns.map(|column| column.map(|value| value * side))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::graphics::mesh::MeshFactory;
    use crate::utils::math::mat4_identity;

    #[test]
    fn parts_cover_the_indices_in_the_order_they_came() {
        let cube = MeshFactory::cube();
        let count = cube.indices_u32.len();
        let mut aside = mat4_identity();
        aside[3][0] = 5.0;
        let mut composed = ComposedMesh::default();
        composed.extend(mat4_identity(), cube.vertices.iter().copied(), &cube.indices_u32);
        composed.push(aside, cube.vertices.iter().copied(), &cube.indices_u32);
        composed.extend(aside, cube.vertices.iter().copied(), &cube.indices_u32);
        assert_eq!(composed.parts(), [0..count, count..count * 3]);

        let mesh = composed.into_mesh();
        assert_eq!(mesh.indices_u32[..count], cube.indices_u32[..]);
        let moved = &mesh.vertices[mesh.indices_u32[count] as usize];
        let original = &cube.vertices[cube.indices_u32[0] as usize];
        assert_eq!(moved.pos[0], original.pos[0] + 5.0);
        assert_eq!(moved.uv, original.uv);
    }

    #[test]
    fn normals_stay_square_to_a_stretched_mirrored_or_flattened_surface() {
        // The slope x + y = const, facing out along (1, 1, 0).
        let half = std::f32::consts::FRAC_1_SQRT_2;
        let slope = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [1.0, 0.0, 1.0]].map(|pos| CpuVertex {
            pos,
            uv: [0.0; 2],
            normal: [half, half, 0.0],
        });
        let scaled = |scale: [f32; 3]| {
            let mut model = mat4_identity();
            for axis in 0..3 {
                model[axis][axis] = scale[axis];
            }
            model
        };
        for (scale, toward) in [
            ([4.0, 1.0, 1.0], [1.0, 1.0]),
            ([-2.0, 1.0, 3.0], [-1.0, 1.0]),
        ] {
            let mut composed = ComposedMesh::default();
            composed.push(scaled(scale), slope, &[0, 1, 2]);
            let mesh = composed.into_mesh();
            let [a, b] = [0, 1].map(|i| mesh.vertices[i].pos);
            let along = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let normal = mesh.vertices[0].normal;
            assert!(vec3_dot(normal, along).abs() < 1e-5, "{scale:?}: {normal:?}");
            assert!(normal[0] * toward[0] > 0.0 && normal[1] * toward[1] > 0.0);
        }
        // Flattened along z, a tilted normal can only face out of the plane.
        let mut composed = ComposedMesh::default();
        let tilted = slope.map(|v| CpuVertex { normal: [half, 0.0, half], ..v });
        composed.push(scaled([2.0, 1.0, 0.0]), tilted, &[0, 1, 2]);
        assert_eq!(composed.into_mesh().vertices[0].normal, [0.0, 0.0, 1.0]);
    }
}
