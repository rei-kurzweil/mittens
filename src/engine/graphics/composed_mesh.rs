//! What mesh operators take and return: one flat mesh, and which of its
//! triangles belong to which part.
//!
//! Parts are numbers, not components, so identical objects can share the
//! result; whoever composed it knows what each number stands for
//! ([`PartTable`](super::part_table::PartTable) for `CombineMesh`).
use std::ops::Range;

use super::mesh::{CpuMesh, CpuVertex};
use crate::utils::math::{mat4_mul_vec4, vec3_normalize};

#[derive(Debug, Clone, Default)]
pub struct ComposedMesh {
    vertices: Vec<CpuVertex>,
    indices: Vec<u32>,
    /// Each part's run of `indices`, in order and without gaps.
    parts: Vec<Range<usize>>,
}

impl ComposedMesh {
    /// Add a triangle list as the next part, carried into this mesh's frame
    /// by `model`.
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
        self.vertices.extend(vertices.into_iter().map(|v| {
            let p = mat4_mul_vec4(model, [v.pos[0], v.pos[1], v.pos[2], 1.0]);
            let n = mat4_mul_vec4(model, [v.normal[0], v.normal[1], v.normal[2], 0.0]);
            CpuVertex {
                pos: [p[0], p[1], p[2]],
                normal: vec3_normalize([n[0], n[1], n[2]]),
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

    /// Each part's triangles, as a range of the mesh's indices.
    pub fn parts(&self) -> &[Range<usize>] {
        &self.parts
    }

    pub fn into_mesh(self) -> CpuMesh {
        CpuMesh::new(self.vertices, self.indices)
    }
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
}
