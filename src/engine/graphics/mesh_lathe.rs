//! Surfaces of revolution: a profile of `[radius, height]` points spun about +Y.
use super::{CpuMesh, CpuVertex, MeshFactory};

impl MeshFactory {
    /// Spins `profile` (points `[radius, height]`, radius >= 0) a full turn
    /// about +Y in `segments` steps. The surface faces the profile's right
    /// as it is walked: walking up an outer wall faces outward, walking down
    /// the inside of a bowl faces inward, so one profile can run up the
    /// outside, over a rim and down into a bowl as a single surface. Normals
    /// are smooth along the profile; repeating a point makes a crease there.
    /// U runs once round, V along the profile's length.
    pub fn lathe(profile: &[[f32; 2]], segments: u32) -> Result<CpuMesh, String> {
        if profile.len() < 2 {
            return Err("lathe needs at least two profile points".into());
        }
        if !(3..=4096).contains(&segments) {
            return Err("lathe needs 3..=4096 segments".into());
        }
        if profile
            .iter()
            .any(|[r, y]| !r.is_finite() || !y.is_finite() || *r < 0.0)
        {
            return Err("lathe profile points need finite values and radius >= 0".into());
        }
        let count = profile.len();
        // Each point's 2D normal (toward the profile's right) from the segments
        // either side of it; a zero-length segment (a repeated point) is a
        // crease, so the point takes only its other side.
        let direction = |from: [f32; 2], to: [f32; 2]| -> Option<[f32; 2]> {
            let d = [to[0] - from[0], to[1] - from[1]];
            let length = (d[0] * d[0] + d[1] * d[1]).sqrt();
            (length > 1e-6).then(|| [d[0] / length, d[1] / length])
        };
        let mut normals = Vec::with_capacity(count);
        let mut lengths = Vec::with_capacity(count);
        let mut travelled = 0.0f32;
        for i in 0..count {
            if i > 0 {
                let d = [profile[i][0] - profile[i - 1][0], profile[i][1] - profile[i - 1][1]];
                travelled += (d[0] * d[0] + d[1] * d[1]).sqrt();
            }
            lengths.push(travelled);
            let before = (i > 0).then(|| direction(profile[i - 1], profile[i])).flatten();
            let after = (i + 1 < count)
                .then(|| direction(profile[i], profile[i + 1]))
                .flatten();
            let tangent = match (before, after) {
                (Some(a), Some(b)) => {
                    let sum = [a[0] + b[0], a[1] + b[1]];
                    let length = (sum[0] * sum[0] + sum[1] * sum[1]).sqrt();
                    if length > 1e-6 {
                        [sum[0] / length, sum[1] / length]
                    } else {
                        b
                    }
                }
                (Some(a), None) => a,
                (None, Some(b)) => b,
                (None, None) => [0.0, 1.0],
            };
            normals.push([tangent[1], -tangent[0]]);
        }
        let total = travelled.max(1e-6);
        let columns = segments as usize + 1;
        let mut vertices = Vec::with_capacity(count * columns);
        for i in 0..count {
            let [r, y] = profile[i];
            let [nr, ny] = normals[i];
            let v = lengths[i] / total;
            for j in 0..columns {
                let a = std::f32::consts::TAU * j as f32 / segments as f32;
                let (sin, cos) = a.sin_cos();
                vertices.push(CpuVertex {
                    pos: [r * cos, y, r * sin],
                    uv: [j as f32 / segments as f32, v],
                    normal: [nr * cos, ny, nr * sin],
                });
            }
        }
        let mut indices = Vec::with_capacity((count - 1) * segments as usize * 6);
        for i in 0..count - 1 {
            // A repeated point (a crease) has no area between its two rings.
            if direction(profile[i], profile[i + 1]).is_none() {
                continue;
            }
            for j in 0..segments as usize {
                let a = (i * columns + j) as u32;
                let b = ((i + 1) * columns + j) as u32;
                indices.extend_from_slice(&[a, b, a + 1, b, b + 1, a + 1]);
            }
        }
        Ok(CpuMesh::new(vertices, indices))
    }
}

#[cfg(test)]
mod tests {
    use super::MeshFactory;

    fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    }

    fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
        a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
    }

    #[test]
    fn a_bowl_profile_faces_out_over_the_rim_and_in_down_the_bowl() {
        // Up the outside, a crease at the rim's top, down the inside.
        let profile = [[0.3, 0.0], [0.3, 0.4], [0.3, 0.4], [0.25, 0.4], [0.25, 0.4], [0.0, 0.1]];
        let mesh = MeshFactory::lathe(&profile, 16).unwrap();
        assert_eq!(mesh.vertices.len(), profile.len() * 17);
        // Two creases leave 3 of the 5 profile spans with faces.
        assert_eq!(mesh.indices_u32.len(), 3 * 16 * 6);
        for triangle in mesh.indices_u32.chunks(3) {
            let [a, b, c] = [0, 1, 2].map(|k| mesh.vertices[triangle[k] as usize]);
            let face = cross(
                [b.pos[0] - a.pos[0], b.pos[1] - a.pos[1], b.pos[2] - a.pos[2]],
                [c.pos[0] - a.pos[0], c.pos[1] - a.pos[1], c.pos[2] - a.pos[2]],
            );
            // Each triangle winds toward its vertices' normals (front faces).
            if dot(face, face) > 1e-12 {
                assert!(dot(face, a.normal) > 0.0, "{triangle:?}");
            }
        }
        // The outer wall faces out (+X at angle 0), the bowl's inside faces in.
        assert!(mesh.vertices[0].normal[0] > 0.99);
        let inner = mesh.vertices[4 * 17].normal;
        assert!(inner[0] < 0.0 && inner[1] > 0.0);
        // The rim's top faces up on its crease points.
        assert!(mesh.vertices[2 * 17].normal[1] > 0.99);
        assert!(mesh.vertices[3 * 17].normal[1] > 0.99);
    }

    #[test]
    fn lathe_rejects_bad_profiles() {
        assert!(MeshFactory::lathe(&[[0.1, 0.0]], 8).is_err());
        assert!(MeshFactory::lathe(&[[0.1, 0.0], [0.2, 1.0]], 2).is_err());
        assert!(MeshFactory::lathe(&[[-0.1, 0.0], [0.2, 1.0]], 8).is_err());
    }
}
