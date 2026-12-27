//! Ambient occlusion kept in the vertices instead of a texture.
//!
//! The value is the vertex normal's length: shaders normalise normals anyway,
//! so it needs no texture, no UV set and no larger vertex, and a mesh without
//! AO (unit normals) reads as fully open. `toon-mesh.vert` and Android's
//! `surface.vert` multiply it into the vertex colour.
//!
//! Between vertices the value is a straight blend, so edges along which that
//! misses the real occlusion are split first.
use std::collections::HashMap;

use super::surface::Surface;
use super::{AoBakeSettings, occlusion, openness};
use crate::engine::graphics::composed_mesh::ComposedMesh;
use crate::engine::graphics::mesh::CpuVertex;
use crate::utils::math::{vec3_add, vec3_cross, vec3_len, vec3_lerp, vec3_normalize, vec3_scale, vec3_sub};

/// Rounds of splitting; each at most halves an edge.
const ROUNDS: usize = 5;
/// How far a blend may be from the real value, of full brightness.
const TOLERANCE: f32 = 0.04;
/// Edges shorter than this part of the smaller radius stay whole.
const SHORTEST: f32 = 0.2;
/// The most triangles: this many times the source's, and a few so that a
/// handful of large faces can be shaded too.
const GROWTH: usize = 4;
const SPARE: usize = 256;
/// Vertices read dark at most this much, so a normal keeps its direction.
/// Shaders take anything shorter for a missing normal.
const DARKEST: f32 = 0.05;
/// Where along an edge the blend is checked.
const ALONG: [f32; 3] = [0.25, 0.5, 0.75];

#[derive(Clone, Copy)]
struct Triangle {
    /// The triangle of the source mesh it lies in.
    source: u32,
    part: u32,
    corners: [u32; 3],
    /// Checked, and not split since.
    settled: bool,
}

struct Refined<'a> {
    settings: &'a AoBakeSettings,
    surface: Surface,
    vertices: Vec<CpuVertex>,
    /// Welded position of each vertex, so both sides of a seam split alike.
    welded: Vec<u32>,
    positions: u32,
    triangles: Vec<Triangle>,
}

/// The mesh with occlusion in its normals, and more triangles where it needs
/// them. The same parts in the same order.
pub fn bake_vertices(mesh: ComposedMesh, settings: &AoBakeSettings) -> ComposedMesh {
    if mesh.is_empty() {
        return mesh;
    }
    let ranges = mesh.parts().to_vec();
    let mesh = mesh.into_mesh();
    let surface = Surface::new(&mesh);
    let mut welded = vec![0; mesh.vertices.len()];
    for (corners, ids) in surface.triangles.iter().zip(&surface.welded) {
        for k in 0..3 {
            welded[corners[k] as usize] = ids[k];
        }
    }
    let triangles = ranges
        .iter()
        .enumerate()
        .flat_map(|(part, range)| (range.start / 3..range.end / 3).map(move |t| (part, t)))
        .map(|(part, t)| Triangle {
            source: t as u32,
            part: part as u32,
            corners: surface.triangles[t],
            settled: surface.degenerate[t],
        })
        .collect();
    let mut refined = Refined {
        settings,
        positions: welded.iter().max().map_or(0, |last| last + 1),
        welded,
        surface,
        vertices: mesh.vertices,
        triangles,
    };
    let limit = refined.triangles.len() * GROWTH + SPARE;
    for _ in 0..ROUNDS {
        let edges = refined.edges_to_split(limit);
        if edges.is_empty() {
            break;
        }
        refined.split(&edges);
    }
    refined.shade();

    let mut indices = Vec::with_capacity(refined.triangles.len() * 3);
    let mut parts = Vec::with_capacity(ranges.len());
    let mut triangles = refined.triangles.iter().peekable();
    for part in 0..ranges.len() as u32 {
        let start = indices.len();
        while let Some(triangle) = triangles.next_if(|triangle| triangle.part == part) {
            indices.extend(triangle.corners);
        }
        parts.push(start..indices.len());
    }
    ComposedMesh::from_parts(refined.vertices, indices, parts)
}

fn edge_key(u: u32, v: u32) -> (u32, u32) {
    (u.min(v), u.max(v))
}

impl Refined<'_> {
    fn corners(&self, triangle: &Triangle) -> [[f32; 3]; 3] {
        triangle.corners.map(|i| self.vertices[i as usize].pos)
    }

    fn edge(&self, triangle: &Triangle, e: usize) -> (u32, u32) {
        edge_key(
            self.welded[triangle.corners[e] as usize],
            self.welded[triangle.corners[(e + 1) % 3] as usize],
        )
    }

    /// How open the surface is at each point, seen from its triangle.
    fn open_at(&self, samples: &[(u32, [f32; 3])]) -> Vec<f32> {
        // Surfaces closer than half a hundredth of the radius coincide.
        let texels_per_unit = 50.0 / self.settings.proximity_radius.max(1e-6);
        occlusion::evaluate(&self.surface, samples, self.settings, texels_per_unit)
            .into_iter()
            .map(|term| openness(term, self.settings))
            .collect()
    }

    /// A point just inside the triangle, where the surfaces that meet at its
    /// edge are clearly to one side.
    fn inside(&self, corners: &[[f32; 3]; 3], p: [f32; 3]) -> [f32; 3] {
        let [a, b, c] = *corners;
        let inward = vec3_sub(vec3_scale(vec3_add(a, vec3_add(b, c)), 1.0 / 3.0), p);
        let step = 0.01 * self.settings.proximity_radius / vec3_len(inward).max(1e-9);
        vec3_add(p, vec3_scale(inward, step.min(0.02)))
    }

    /// Edges to split this round, worst first while there is room under
    /// `limit` triangles. Settles every triangle it looks at.
    fn edges_to_split(&mut self, limit: usize) -> Vec<(u32, u32)> {
        const POINTS: usize = 3 + 3 * ALONG.len() + 1;
        let shortest =
            SHORTEST * self.settings.proximity_radius.min(self.settings.cavity_radius);
        let open: Vec<usize> = (0..self.triangles.len())
            .filter(|&t| !self.triangles[t].settled)
            .collect();
        let mut samples = Vec::with_capacity(open.len() * POINTS);
        for &t in &open {
            let triangle = self.triangles[t];
            let corners = self.corners(&triangle);
            let mut add = |p| samples.push((triangle.source, self.inside(&corners, p)));
            corners.into_iter().for_each(&mut add);
            for e in 0..3 {
                for along in ALONG {
                    add(vec3_lerp(corners[e], corners[(e + 1) % 3], along));
                }
            }
            let [a, b, c] = corners;
            add(vec3_scale(vec3_add(a, vec3_add(b, c)), 1.0 / 3.0));
        }
        let values = self.open_at(&samples);

        // How wrong each edge is, and how many triangles it adds.
        let mut wanted: HashMap<(u32, u32), (f32, usize)> = HashMap::new();
        for (&t, values) in open.iter().zip(values.chunks_exact(POINTS)) {
            self.triangles[t].settled = true;
            let triangle = self.triangles[t];
            let corners = self.corners(&triangle);
            let middle = (values[POINTS - 1] - (values[0] + values[1] + values[2]) / 3.0).abs();
            for e in 0..3 {
                let (from, to) = (values[e], values[(e + 1) % 3]);
                let error = ALONG
                    .iter()
                    .zip(&values[3 + e * ALONG.len()..])
                    .map(|(&along, &value)| (value - (from + (to - from) * along)).abs())
                    .fold(middle, f32::max);
                let length = vec3_len(vec3_sub(corners[(e + 1) % 3], corners[e]));
                let edge = self.edge(&triangle, e);
                if error > TOLERANCE && length > shortest && edge.0 != edge.1 {
                    let worst = &mut wanted.entry(edge).or_default().0;
                    *worst = worst.max(error);
                }
            }
        }
        for triangle in &self.triangles {
            for e in 0..3 {
                if let Some((_, added)) = wanted.get_mut(&self.edge(triangle, e)) {
                    *added += 1;
                }
            }
        }
        let mut wanted: Vec<_> = wanted.into_iter().collect();
        wanted.sort_by(|(a, (worse_a, _)), (b, (worse_b, _))| {
            worse_b.total_cmp(worse_a).then(a.cmp(b))
        });
        let mut room = limit.saturating_sub(self.triangles.len());
        wanted
            .into_iter()
            .take_while(|&(_, (_, added))| {
                let fits = added <= room;
                room = room.saturating_sub(added);
                fits
            })
            .map(|(edge, _)| edge)
            .collect()
    }

    /// Halve these edges in every triangle that has them.
    fn split(&mut self, edges: &[(u32, u32)]) {
        let middles: HashMap<(u32, u32), u32> = edges
            .iter()
            .zip(self.positions..)
            .map(|(&edge, position)| (edge, position))
            .collect();
        self.positions += edges.len() as u32;
        // Triangles that share an edge's vertices share its middle one too.
        let mut made: HashMap<(u32, u32), u32> = HashMap::new();
        let mut out = Vec::with_capacity(self.triangles.len() + edges.len() * 2);
        for triangle in std::mem::take(&mut self.triangles) {
            let mut mids = [None; 3];
            for e in 0..3 {
                let Some(&position) = middles.get(&self.edge(&triangle, e)) else {
                    continue;
                };
                let (from, to) = (triangle.corners[e], triangle.corners[(e + 1) % 3]);
                mids[e] = Some(*made.entry(edge_key(from, to)).or_insert_with(|| {
                    let [a, b] = [from, to].map(|i| self.vertices[i as usize]);
                    let normal = vec3_normalize(vec3_add(a.normal, b.normal));
                    self.vertices.push(CpuVertex {
                        pos: vec3_lerp(a.pos, b.pos, 0.5),
                        uv: [0, 1].map(|k| (a.uv[k] + b.uv[k]) * 0.5),
                        normal: if vec3_len(normal) > 0.0 { normal } else { a.normal },
                    });
                    self.welded.push(position);
                    self.vertices.len() as u32 - 1
                }));
            }
            let mut push = |corners| {
                out.push(Triangle {
                    corners,
                    settled: false,
                    ..triangle
                })
            };
            // Turn the triangle so that its split edges come first.
            let turn = (0..3)
                .find(|&r| {
                    let [first, second, third] = [0, 1, 2].map(|e| mids[(e + r) % 3].is_some());
                    first >= second && second >= third
                })
                .unwrap_or(0);
            let [a, b, c] = [0, 1, 2].map(|k| triangle.corners[(k + turn) % 3]);
            match [0, 1, 2].map(|e| mids[(e + turn) % 3]) {
                [Some(ab), Some(bc), Some(ca)] => {
                    push([a, ab, ca]);
                    push([ab, b, bc]);
                    push([ca, bc, c]);
                    push([ab, bc, ca]);
                }
                [Some(ab), Some(bc), None] => {
                    push([ab, b, bc]);
                    push([a, ab, bc]);
                    push([a, bc, c]);
                }
                [Some(ab), None, None] => {
                    push([a, ab, c]);
                    push([ab, b, c]);
                }
                _ => out.push(triangle),
            }
        }
        self.triangles = out;
    }

    /// Scale each vertex's normal by how open it is, averaged over the
    /// triangles it belongs to by their area.
    fn shade(&mut self) {
        let mut samples = Vec::with_capacity(self.triangles.len() * 3);
        for triangle in &self.triangles {
            let corners = self.corners(triangle);
            samples.extend(corners.map(|p| (triangle.source, self.inside(&corners, p))));
        }
        let values = self.open_at(&samples);
        let mut sums = vec![[0.0f32; 2]; self.vertices.len()];
        for (triangle, values) in self.triangles.iter().zip(values.chunks_exact(3)) {
            let [a, b, c] = self.corners(triangle);
            let area = vec3_len(vec3_cross(vec3_sub(b, a), vec3_sub(c, a)));
            for (&vertex, value) in triangle.corners.iter().zip(values) {
                let sum = &mut sums[vertex as usize];
                sum[0] += value * area;
                sum[1] += area;
            }
        }
        for (vertex, [value, area]) in self.vertices.iter_mut().zip(sums) {
            if area > 0.0 {
                vertex.normal = vec3_scale(vertex.normal, (value / area).clamp(DARKEST, 1.0));
            }
        }
    }
}
