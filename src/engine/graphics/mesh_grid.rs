//! A tessellated unit plane: for surfaces a vertex stage moves (wave grids).
use super::{CpuMesh, CpuVertex, MeshFactory};

impl MeshFactory {
    /// A unit square in the XZ plane (-0.5..0.5), facing +Y, split into
    /// cells_x by cells_z quads; UVs run 0..1 across it.
    pub fn grid(cells_x: u32, cells_z: u32) -> Result<CpuMesh, String> {
        if !(1..=1024).contains(&cells_x) || !(1..=1024).contains(&cells_z) {
            return Err("grid needs 1..=1024 cells each way".into());
        }
        let (nx, nz) = (cells_x as usize + 1, cells_z as usize + 1);
        let mut vertices = Vec::with_capacity(nx * nz);
        for j in 0..nz {
            let v = j as f32 / cells_z as f32;
            for i in 0..nx {
                let u = i as f32 / cells_x as f32;
                vertices.push(CpuVertex {
                    pos: [u - 0.5, 0.0, v - 0.5],
                    uv: [u, v],
                    normal: [0.0, 1.0, 0.0],
                });
            }
        }
        let mut indices = Vec::with_capacity(cells_x as usize * cells_z as usize * 6);
        for j in 0..cells_z as usize {
            for i in 0..cells_x as usize {
                let a = (j * nx + i) as u32;
                let b = a + 1;
                let c = a + nx as u32;
                let d = c + 1;
                // Counter-clockwise seen from above (+Y).
                indices.extend_from_slice(&[a, c, b, b, c, d]);
            }
        }
        Ok(CpuMesh::new(vertices, indices))
    }
}

#[cfg(test)]
mod tests {
    use super::MeshFactory;

    #[test]
    fn grid_faces_up_with_one_vertex_per_corner() {
        let mesh = MeshFactory::grid(4, 3).unwrap();
        assert_eq!(mesh.vertices.len(), 5 * 4);
        assert_eq!(mesh.indices_u32.len(), 4 * 3 * 6);
        for triangle in mesh.indices_u32.chunks(3) {
            let [a, b, c] = [0, 1, 2].map(|k| mesh.vertices[triangle[k] as usize].pos);
            let e1 = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let e2 = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
            // Cross product's y: the triangle faces +Y.
            assert!(e1[2] * e2[0] - e1[0] * e2[2] > 0.0, "{triangle:?}");
        }
        assert!(MeshFactory::grid(0, 3).is_err());
    }
}
