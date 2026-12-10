//! The only boundary exposing the third-party solid kernel internally.
use super::mesh::{CpuMesh, CpuVertex};
use manifold_rust::{linalg::Vec3, manifold::Manifold, types::Error};

#[path = "csg_mesh_import.rs"]
mod import;
#[path = "csg_mesh_output.rs"]
mod output;

#[derive(Clone)]
pub struct Solid(std::sync::Arc<Manifold>, Option<[f32; 2]>);

impl Solid {
    pub(crate) fn vacant() -> Self {
        Self(std::sync::Arc::new(Manifold::new()), None)
    }

    /// Import closed, outward-wound rigid geometry. The source stays immutable.
    /// Authored UV seams and interpolation survive boolean operations. New cut
    /// faces use a stable sample from the source atlas; normals remain faceted.
    pub fn from_mesh(mesh: &CpuMesh) -> Result<Self, String> {
        let mut source = import::from_cpu_mesh(mesh)?;
        // Solidify can produce closed but intersecting folds. Resolve their
        // material region before booleans; the shared render asset is untouched.
        if source.has_self_intersections() {
            source = source.rebuild_solid(manifold_rust::types::WindingRule::Positive);
        }
        let cut_uv = mesh
            .indices_u32
            .first()
            .map(|&i| mesh.vertices[i as usize].uv);
        let solid = checked(source, cut_uv)?;
        if solid.empty() || !solid.volume().is_finite() || solid.volume() <= 0.0 {
            return Err("CSG import requires a positive closed volume with outward winding".into());
        }
        Ok(solid)
    }

    pub fn box_between(min: [f32; 3], max: [f32; 3]) -> Self {
        Self(
            std::sync::Arc::new(
                Manifold::cube(
                    Vec3::new(
                        (max[0] - min[0]) as f64,
                        (max[1] - min[1]) as f64,
                        (max[2] - min[2]) as f64,
                    ),
                    false,
                )
                .translate(Vec3::new(min[0] as f64, min[1] as f64, min[2] as f64)),
            ),
            None,
        )
    }
    pub fn world_blast(center: [f32; 3], radius: f32, inverse: [[f32; 4]; 4]) -> Self {
        let solid = Manifold::sphere(radius as f64, 12).translate(Vec3::new(
            center[0] as f64,
            center[1] as f64,
            center[2] as f64,
        ));
        Self(std::sync::Arc::new(solid), None).transformed(inverse)
    }
    /// `world_blast` squashed to `depth` along `normal` (unit length).
    pub fn world_dent(
        center: [f32; 3],
        radius: f32,
        normal: [f32; 3],
        depth: f32,
        inverse: [[f32; 4]; 4],
    ) -> Self {
        let n = normal.map(f64::from);
        let helper = if n[0].abs() > 0.9 { [0., 0., 1.] } else { [1., 0., 0.] };
        let u = normalize(cross(helper, n));
        let v = cross(n, u);
        let r = radius as f64;
        let d = depth as f64;
        let mut m = manifold_rust::linalg::Mat3x4::default();
        for row in 0..3 {
            m[0][row] = u[row] * r;
            m[1][row] = v[row] * r;
            m[2][row] = n[row] * d;
            m[3][row] = center[row] as f64;
        }
        let solid = Manifold::sphere(1.0, 12).transform(&m);
        Self(std::sync::Arc::new(solid), None).transformed(inverse)
    }
    pub fn transformed(&self, matrix: [[f32; 4]; 4]) -> Self {
        let mut m = manifold_rust::linalg::Mat3x4::default();
        for col in 0..4 {
            for row in 0..3 {
                m[col][row] = matrix[col][row] as f64;
            }
        }
        Self(std::sync::Arc::new(self.0.transform(&m)), self.1)
    }
    pub fn triangle_count(&self) -> usize {
        self.0.num_tri()
    }
    pub fn volume(&self) -> f64 {
        self.0.volume()
    }

    pub fn empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn boolean(&self, other: &Self, operation: Operation) -> Result<Self, String> {
        let result = match operation {
            Operation::Union => self.0.union(&other.0),
            Operation::Subtract => self.0.difference(&other.0),
            Operation::Intersect => self.0.intersection(&other.0),
        };
        checked(result, self.1.or(other.1))
    }
    pub fn cut(&self, cutter: &Self) -> Result<(Self, Vec<Self>), String> {
        let removed = self.boolean(cutter, Operation::Intersect)?;
        if removed.empty() {
            return Ok((self.clone(), vec![]));
        }
        let remainder = self.boolean(cutter, Operation::Subtract)?;
        Ok((remainder, removed.fragments()?))
    }
    pub fn fragments(&self) -> Result<Vec<Self>, String> {
        self.fragments_at_scale([1.; 3])
    }
    pub(crate) fn fragments_at_scale(&self, scale: [f32; 3]) -> Result<Vec<Self>, String> {
        // Slice the actual removed solid into three closed volumes along
        // the longest axis at its drawn scale.
        let bounds = self.0.bounding_box();
        let size = bounds.size();
        let lengths = [size.x, size.y, size.z];
        let axis = (0..3).rev().max_by(|&a, &b| {
            (lengths[a] * f64::from(scale[a])).total_cmp(&(lengths[b] * f64::from(scale[b])))
        }).unwrap();
        let low = [bounds.min.x, bounds.min.y, bounds.min.z][axis];
        let length = [size.x, size.y, size.z][axis];
        let normal = [
            Vec3::new(1., 0., 0.),
            Vec3::new(0., 1., 0.),
            Vec3::new(0., 0., 1.),
        ][axis];
        let (rest, first) = self.0.split_by_plane(normal, low + length / 3.);
        let (third, second) = rest.split_by_plane(normal, low + 2. * length / 3.);
        let mut pieces = Vec::new();
        for part in [first, second, third] {
            let part = checked(part, self.1)?;
            if !part.empty() && part.volume() > 1e-12 {
                pieces.push(part);
            }
        }
        Ok(pieces)
    }
    pub fn mesh(&self) -> CpuMesh {
        let mut mesh = self.0.get_mesh_gl64(-1);
        // Kernel volume() is absolute; plane splitting can return an inward
        // standalone fragment. Export outward faces for that new object.
        let origin = mesh
            .vert_properties
            .get(..3)
            .map(|p| [p[0], p[1], p[2]])
            .unwrap_or([0.0; 3]);
        let signed: f64 = mesh
            .tri_verts
            .chunks_exact(3)
            .map(|face| {
                let p: [[f64; 3]; 3] = std::array::from_fn(|i| mesh.get_vert_pos(face[i] as usize));
                let a: [f64; 3] = std::array::from_fn(|i| p[1][i] - p[0][i]);
                let b: [f64; 3] = std::array::from_fn(|i| p[2][i] - p[0][i]);
                let cross = [
                    a[1] * b[2] - a[2] * b[1],
                    a[2] * b[0] - a[0] * b[2],
                    a[0] * b[1] - a[1] * b[0],
                ];
                (0..3)
                    .map(|i| (p[0][i] - origin[i]) * cross[i])
                    .sum::<f64>()
                    / 6.0
            })
            .sum();
        if signed < 0.0 {
            for face in mesh.tri_verts.chunks_exact_mut(3) {
                face.swap(0, 1);
            }
        }
        let faces = mesh
            .tri_verts
            .chunks_exact(3)
            .map(|face| {
                let positions: [[f32; 3]; 3] =
                    std::array::from_fn(|i| mesh.get_vert_pos(face[i] as usize).map(|v| v as f32));
                let normal = crate::utils::math::vec3_normalize(crate::utils::math::vec3_cross(
                    crate::utils::math::vec3_sub(positions[1], positions[0]),
                    crate::utils::math::vec3_sub(positions[2], positions[0]),
                ));
                let axis = if normal[0].abs() > normal[1].abs() && normal[0].abs() > normal[2].abs()
                {
                    0
                } else if normal[1].abs() > normal[2].abs() {
                    1
                } else {
                    2
                };
                std::array::from_fn(|i| {
                    let pos = positions[i];
                    let offset = face[i] as usize * mesh.num_prop as usize;
                    let uv = if mesh.num_prop >= 6 && mesh.vert_properties[offset + 5] > 0.5 {
                        [
                            mesh.vert_properties[offset + 3] as f32,
                            mesh.vert_properties[offset + 4] as f32,
                        ]
                    } else {
                        self.1
                            .unwrap_or([pos[(axis + 1) % 3] + 0.5, 0.5 - pos[(axis + 2) % 3]])
                    };
                    CpuVertex { pos, normal, uv }
                })
            })
            .collect();
        let vertices: Vec<_> = output::conforming_vertices(faces)
            .into_iter()
            .flatten()
            .collect();
        let indices = (0..vertices.len() as u32).collect();
        CpuMesh::new(vertices, indices)
    }
}
/// A hollow tube along +Y from y = 0 to `length` (outer `radius`, `wall`
/// thick), with `rows` rings of `holes` round holes of `hole_radius` cut
/// through its wall, alternate rows turned half a hole round: a heat sink's
/// shroud. Each opposite pair of holes is one cutter through the axis.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PerforatedTube {
    pub radius: f32,
    pub wall: f32,
    pub length: f32,
    pub rows: u32,
    pub holes: u32,
    pub hole_radius: f32,
}

impl PerforatedTube {
    pub fn validate(&self) -> Result<(), String> {
        let finite = [self.radius, self.wall, self.length, self.hole_radius]
            .iter()
            .all(|v| v.is_finite() && *v > 0.0);
        if !finite || self.wall >= self.radius {
            return Err("perforated_tube needs positive sizes and a wall thinner than its radius".into());
        }
        if self.rows == 0 || self.holes < 2 || self.holes % 2 != 0 || self.rows > 32 || self.holes > 32 {
            return Err("perforated_tube needs 1 to 32 rows and an even 2 to 32 holes a row".into());
        }
        let pitch = self.length / self.rows as f32;
        if 2.0 * self.hole_radius >= pitch {
            return Err("perforated_tube's holes must be narrower than its row spacing".into());
        }
        Ok(())
    }

    /// The tube's mesh (faceted normals), cut once by the solid kernel.
    pub fn mesh(&self) -> Result<CpuMesh, String> {
        self.validate()?;
        const SIDES: i32 = 32;
        const HOLE_SIDES: i32 = 10;
        let length = self.length as f64;
        let radius = self.radius as f64;
        let inner = radius - self.wall as f64;
        // The kernel's cylinders run along Z, centred on the origin.
        let mut tube = Manifold::cylinder_centered(length, radius, radius, SIDES, true)
            .difference(&Manifold::cylinder_centered(length + 0.02, inner, inner, SIDES, true));
        let pairs = self.holes / 2;
        let pitch = length / self.rows as f64;
        let hole = self.hole_radius as f64;
        for row in 0..self.rows {
            let z = -length / 2.0 + (row as f64 + 0.5) * pitch;
            let stagger = if row % 2 == 1 { 0.5 } else { 0.0 };
            for k in 0..pairs {
                let degrees = (k as f64 + stagger) * 180.0 / pairs as f64;
                // Along X through the axis, turned about it, moved to its row.
                let cutter = Manifold::cylinder_centered(2.0 * radius + 0.1, hole, hole, HOLE_SIDES, true)
                    .rotate(0.0, 90.0, degrees)
                    .translate(Vec3::new(0.0, 0.0, z));
                tube = tube.difference(&cutter);
            }
        }
        // Turned so the tube runs along +Y, standing on y = 0.
        let tube = tube.rotate(-90.0, 0.0, 0.0).translate(Vec3::new(0.0, length / 2.0, 0.0));
        let solid = checked(tube, None)?;
        if solid.empty() {
            return Err("perforated_tube: the holes left nothing".into());
        }
        Ok(solid.mesh())
    }
}

#[derive(Debug, Clone, Copy)]
pub enum Operation {
    Union,
    Subtract,
    Intersect,
}
fn checked(mesh: Manifold, cut_uv: Option<[f32; 2]>) -> Result<Solid, String> {
    if mesh.status() != Error::NoError {
        return Err(format!("CSG: {:?}", mesh.status()));
    }
    if mesh.num_tri() > 16_384 {
        return Err("CSG chunk exceeded 16384 triangles".into());
    }
    Ok(Solid(std::sync::Arc::new(mesh), cut_uv))
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn normalize(a: [f64; 3]) -> [f64; 3] {
    let length = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
    [a[0] / length, a[1] / length, a[2] / length]
}

#[cfg(test)]
mod tests {
    use super::*;
    const IDENTITY: [[f32; 4]; 4] =
        [[1., 0., 0., 0.], [0., 1., 0., 0.], [0., 0., 1., 0.], [0., 0., 0., 1.]];
    #[test]
    fn a_perforated_tube_stands_on_y0_with_holes_through_its_wall() {
        let spec = PerforatedTube { radius: 0.5, wall: 0.08, length: 2.0, rows: 4, holes: 8, hole_radius: 0.12 };
        let mesh = spec.mesh().unwrap();
        assert!(!mesh.indices_u32.is_empty());
        // Boolean cuts can put vertices between corners of the inner polygon.
        let inner_apothem = (spec.radius - spec.wall) * (std::f32::consts::PI / 32.0).cos();
        for v in &mesh.vertices {
            assert!(v.pos[1] >= -1e-4 && v.pos[1] <= 2.0 + 1e-4, "{:?}", v.pos);
            let r = (v.pos[0] * v.pos[0] + v.pos[2] * v.pos[2]).sqrt();
            assert!(r <= spec.radius + 1e-4 && r >= inner_apothem - 1e-4, "{r}");
        }
        // A ray along +X through a hole's middle (row 0, angle 0) meets no
        // triangle; one between rows meets the wall.
        let hits = |y: f32| {
            mesh.indices_u32.as_chunks::<3>().0.iter().any(|t| {
                // The line along X at (y, z = 0) meets the triangle where
                // that point lies inside its projection on the YZ plane.
                let p = t.map(|i| mesh.vertices[i as usize].pos).map(|q| [q[1], q[2]]);
                let area = (p[1][0] - p[0][0]) * (p[2][1] - p[0][1])
                    - (p[1][1] - p[0][1]) * (p[2][0] - p[0][0]);
                if area.abs() < 1e-8 {
                    return false;
                }
                let side = |a: [f32; 2], b: [f32; 2]| (b[0] - a[0]) * (0.0 - a[1]) - (b[1] - a[1]) * (y - a[0]);
                let d = [side(p[0], p[1]), side(p[1], p[2]), side(p[2], p[0])];
                d.iter().all(|v| v * area.signum() >= -1e-6)
            })
        };
        assert!(!hits(0.25), "row 0's hole at angle 0");
        assert!(hits(0.5), "the wall between rows");
        // Alternate rows are turned: row 1's holes are off angle 0.
        assert!(hits(0.75), "row 1 is staggered");
        let bad = PerforatedTube { wall: 0.6, ..spec };
        assert!(bad.mesh().is_err());
        let odd = PerforatedTube { holes: 7, ..spec };
        assert!(odd.mesh().is_err());
        // RenderAssets cuts a spec once and shares it.
        let mut assets = crate::engine::graphics::render_assets::RenderAssets::new();
        let a = assets.perforated_tube_mesh(&spec).unwrap();
        let b = assets.perforated_tube_mesh(&spec).unwrap();
        assert_eq!(a, b);
    }
    #[test]
    fn a_dent_is_shallow_along_its_normal_and_wide_across_it() {
        // A slab's top face at y = 0, hit at its centre.
        let slab = Solid::box_between([-1., -1., -1.], [1., 0., 1.]);
        let dent = Solid::world_dent([0.; 3], 0.4, [0., 1., 0.], 0.1, IDENTITY);
        let round = Solid::world_blast([0.; 3], 0.4, IDENTITY);
        let (_, dented) = slab.cut(&dent).unwrap();
        let (_, holed) = slab.cut(&round).unwrap();
        let dented: f64 = dented.iter().map(Solid::volume).sum();
        let holed: f64 = holed.iter().map(Solid::volume).sum();
        // Half an ellipsoid (2/3 pi r^2 d) vs half a sphere, within tessellation.
        assert!((dented / holed - 0.25).abs() < 0.03, "{dented} / {holed}");
        // Nothing removed deeper than the dent.
        let deep = Solid::box_between([-1., -1., -1.], [1., -0.11, 1.]);
        assert!(deep.cut(&dent).unwrap().1.is_empty());
        // Tilted normals keep the same volume.
        let tilted = Solid::world_dent([0.; 3], 0.4, [0., 0.6, 0.8], 0.1, IDENTITY);
        assert!((tilted.volume() - dent.volume()).abs() < 1e-3);
    }
    #[test]
    fn cuts_conserve_volume_and_return_closed_fragments() {
        let base = Solid::box_between([-0.5; 3], [0.5; 3]);
        let cutter = Solid::box_between([-0.2, -1., -0.2], [0.2, 1., 0.2]);
        let (rest, pieces) = base.cut(&cutter).unwrap();
        assert_eq!(pieces.len(), 3);
        assert!((rest.volume() + pieces.iter().map(Solid::volume).sum::<f64>() - 1.).abs() < 1e-7);
        assert!((rest.volume() - 0.84).abs() < 1e-7);
        let (again, empty) = rest.cut(&cutter).unwrap();
        assert!(empty.is_empty());
        assert!((again.volume() - rest.volume()).abs() < 1e-8);
    }
    #[test]
    fn union_disjoint_and_full_removal() {
        let a = Solid::box_between([0.; 3], [1.; 3]);
        let b = Solid::box_between([2.; 3], [3.; 3]);
        assert_eq!(a.boolean(&b, Operation::Union).unwrap().volume(), 2.);
        assert!(a.cut(&b).unwrap().1.is_empty());
        assert!(a.cut(&a).unwrap().0.empty());
    }
}

impl std::fmt::Debug for Solid {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Solid")
            .field("triangles", &self.0.num_tri())
            .finish()
    }
}

#[cfg(test)]
#[path = "csg_mesh_uv_tests.rs"]
mod uv_tests;
