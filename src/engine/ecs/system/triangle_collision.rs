//! Retained BVH for damaged surfaces and generated implicit terrain. Primitive
//! zones elsewhere keep their existing narrow phase and allocation behavior.
use super::zone_query::ZoneSweepHit;
use crate::engine::ecs::component::{CollisionShape, CutGeometryComponent};
use crate::engine::ecs::{ComponentId, World};
use crate::engine::graphics::{bounds::Aabb, mesh::CpuMesh, primitives::TransformMatrix};
use crate::utils::math::{
    mat4_mul_vec4, vec3_add as add, vec3_cross as cross, vec3_dot as dot, vec3_normalize as unit,
    vec3_scale as scale, vec3_sub as sub,
};

/// World-space rebuilds by `TriangleMesh::world` (a cache miss transforms
/// every triangle and rebuilds the BVH), and the triangles they rebuilt.
/// Read and reset by the zone observation profile (`MITTENS_PROFILE=1`).
pub(crate) static WORLD_REBUILDS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
pub(crate) static WORLD_REBUILT_TRIANGLES: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);

#[derive(Debug)]
pub struct TriangleMesh {
    triangles: Vec<[[f32; 3]; 3]>,
    nodes: Vec<Node>,
    pub bounds: Aabb,
    cache: std::sync::Mutex<Option<(TransformMatrix, std::sync::Arc<TriangleMesh>)>>,
}
#[derive(Debug)]
struct Node {
    bounds: Aabb,
    start: usize,
    end: usize,
    children: Option<[usize; 2]>,
}
impl TriangleMesh {
    pub(crate) fn snapshot(
        &self,
        out: &mut super::bvh_snapshot_mesh::SnapshotBoxes,
        base_depth: u32,
    ) {
        fn visit(
            mesh: &TriangleMesh,
            index: usize,
            depth: u32,
            out: &mut super::bvh_snapshot_mesh::SnapshotBoxes,
        ) {
            if out.full() {
                out.truncated = true;
                return;
            }
            let node = &mesh.nodes[index];
            out.push(node.bounds, depth);
            if let Some([a, b]) = node.children {
                visit(mesh, a, depth + 1, out);
                visit(mesh, b, depth + 1, out);
            }
        }
        if !self.nodes.is_empty() {
            out.push_important(self.nodes[0].bounds, base_depth);
            visit(self, 0, base_depth, out);
        }
    }
    pub fn new(mesh: &CpuMesh) -> Self {
        let triangles: Vec<_> = mesh
            .indices_u32
            .chunks_exact(3)
            .map(|f| std::array::from_fn(|i| mesh.vertices[f[i] as usize].pos))
            .collect();
        let bounds = Aabb::from_points(&triangles.iter().flatten().copied().collect::<Vec<_>>())
            .unwrap_or(Aabb {
                min: [0.; 3],
                max: [0.; 3],
            });
        let mut result = Self {
            triangles,
            nodes: vec![],
            bounds,
            cache: std::sync::Mutex::new(None),
        };
        if !result.triangles.is_empty() {
            result.build(0, result.triangles.len());
        }
        result
    }
    pub fn world(&self, frame: TransformMatrix) -> std::sync::Arc<Self> {
        let mut cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((previous, mesh)) = &*cache {
            if *previous == frame {
                return mesh.clone();
            }
        }
        let mesh = std::sync::Arc::new(self.transformed(frame));
        WORLD_REBUILDS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        WORLD_REBUILT_TRIANGLES
            .fetch_add(self.triangles.len() as u64, std::sync::atomic::Ordering::Relaxed);
        *cache = Some((frame, mesh.clone()));
        mesh
    }
    pub fn contains(&self, point: [f32; 3]) -> bool {
        let direction = [0.819231, 0.317823, 0.477193];
        let mut crossings = 0;
        self.query(self.bounds, |tri| {
            if ray_triangle(point, direction, tri).is_some_and(|t| t > 1e-6) {
                crossings += 1;
            }
        });
        crossings % 2 == 1
    }
    pub fn transformed(&self, frame: TransformMatrix) -> Self {
        let mesh = CpuMesh::new(
            self.triangles
                .iter()
                .flatten()
                .map(|p| {
                    let q = mat4_mul_vec4(frame, [p[0], p[1], p[2], 1.]);
                    crate::engine::graphics::mesh::CpuVertex {
                        pos: [q[0], q[1], q[2]],
                        uv: [0.; 2],
                        normal: [0.; 3],
                    }
                })
                .collect(),
            (0..self.triangles.len() as u32 * 3).collect(),
        );
        Self::new(&mesh)
    }
    fn build(&mut self, start: usize, end: usize) -> usize {
        let bounds = Aabb::from_points(
            &self.triangles[start..end]
                .iter()
                .flatten()
                .copied()
                .collect::<Vec<_>>(),
        )
        .unwrap();
        let index = self.nodes.len();
        self.nodes.push(Node {
            bounds,
            start,
            end,
            children: None,
        });
        if end - start > 8 {
            let axis = (0..3)
                .max_by(|&a, &b| {
                    (bounds.max[a] - bounds.min[a]).total_cmp(&(bounds.max[b] - bounds.min[b]))
                })
                .unwrap();
            let middle = (start + end) / 2;
            self.triangles[start..end].select_nth_unstable_by(middle - start, |a, b| {
                a.iter()
                    .map(|p| p[axis])
                    .sum::<f32>()
                    .total_cmp(&b.iter().map(|p| p[axis]).sum::<f32>())
            });
            let left = self.build(start, middle);
            let right = self.build(middle, end);
            self.nodes[index].children = Some([left, right]);
        }
        index
    }
    fn query(&self, bounds: Aabb, mut visit: impl FnMut([[f32; 3]; 3])) {
        fn walk(
            mesh: &TriangleMesh,
            index: usize,
            bounds: Aabb,
            visit: &mut impl FnMut([[f32; 3]; 3]),
        ) {
            let node = &mesh.nodes[index];
            if !(0..3)
                .all(|i| bounds.min[i] <= node.bounds.max[i] && bounds.max[i] >= node.bounds.min[i])
            {
                return;
            }
            if let Some([a, b]) = node.children {
                walk(mesh, a, bounds, visit);
                walk(mesh, b, bounds, visit);
            } else {
                for tri in &mesh.triangles[node.start..node.end] {
                    visit(*tri);
                }
            }
        }
        if !self.nodes.is_empty() {
            walk(self, 0, bounds, &mut visit);
        }
    }
    pub fn ray(&self, origin: [f32; 3], dir: [f32; 3]) -> Option<f32> {
        self.ray_hit::<false>(origin, dir)
            .map(|(distance, _)| distance)
    }

    pub(super) fn ray_hit<const FACE: bool>(
        &self,
        origin: [f32; 3],
        dir: [f32; 3],
    ) -> Option<(f32, usize)> {
        fn walk<const FACE: bool>(
            mesh: &TriangleMesh,
            index: usize,
            o: [f32; 3],
            d: [f32; 3],
            best: &mut (f32, usize),
        ) {
            let node = &mesh.nodes[index];
            let mut near = 0f32;
            let mut far = best.0;
            for i in 0..3 {
                if d[i].abs() < 1e-12 {
                    if o[i] < node.bounds.min[i] || o[i] > node.bounds.max[i] {
                        return;
                    }
                } else {
                    let a = (node.bounds.min[i] - o[i]) / d[i];
                    let b = (node.bounds.max[i] - o[i]) / d[i];
                    near = near.max(a.min(b));
                    far = far.min(a.max(b));
                }
            }
            if far < near {
                return;
            }
            if let Some([a, b]) = node.children {
                walk::<FACE>(mesh, a, o, d, best);
                walk::<FACE>(mesh, b, o, d, best);
            } else {
                for (offset, triangle) in mesh.triangles[node.start..node.end].iter().enumerate() {
                    if let Some(t) = ray_triangle(o, d, *triangle)
                        && t < best.0
                    {
                        best.0 = t;
                        if FACE {
                            best.1 = node.start + offset;
                        }
                    }
                }
            }
        }
        let mut best = (f32::INFINITY, 0);
        if !self.nodes.is_empty() {
            walk::<FACE>(self, 0, origin, dir, &mut best);
        }
        best.0.is_finite().then_some(best)
    }

    pub(super) fn triangle(&self, index: usize) -> Option<[[f32; 3]; 3]> {
        self.triangles.get(index).copied()
    }
    pub fn translation(&self, center: [f32; 3], shape: CollisionShape) -> Option<[f32; 3]> {
        match shape {
            CollisionShape::Cube { half_extents } => self.box_translation(center, half_extents),
            _ => {
                let (radius, half) = capsule(shape);
                self.capsule_translation(center, [0., half, 0.], radius)
            }
        }
    }
    pub fn sweep(
        &self,
        moving: ComponentId,
        surface: ComponentId,
        end: [f32; 3],
        shape: CollisionShape,
        start: [f32; 3],
    ) -> Option<ZoneSweepHit> {
        let (radius, half) = capsule(shape);
        self.capsule_sweep(moving, surface, start, end, [0., half, 0.], radius)
    }

    /// `translation` against this mesh placed at `frame`, tested in the
    /// mesh's own space (the query mapped in, the push mapped out) when the
    /// frame is a rotation, translation and uniform scale, and for boxes
    /// unrotated; otherwise against the world-space copy (`world`). A mesh
    /// that moves then costs no copy and BVH rebuild per pose.
    pub fn translation_at(
        &self,
        frame: TransformMatrix,
        center: [f32; 3],
        shape: CollisionShape,
    ) -> Option<[f32; 3]> {
        let Some(placement) = Placement::of(frame) else {
            return self.world(frame).translation(center, shape);
        };
        let local_center = placement.point_in(center);
        let push = match shape {
            CollisionShape::Cube { half_extents } => {
                if !placement.unrotated() {
                    return self.world(frame).translation(center, shape);
                }
                self.box_translation(local_center, half_extents.map(|e| e / placement.scale))
            }
            _ => {
                let (radius, half) = capsule(shape);
                self.capsule_translation(
                    local_center,
                    placement.vector_in([0., half, 0.]),
                    radius / placement.scale,
                )
            }
        };
        push.map(|push| placement.vector_out(push))
    }

    /// `sweep` against this mesh placed at `frame`, in the mesh's own space
    /// when the frame allows it (see `translation_at`).
    pub fn sweep_at(
        &self,
        frame: TransformMatrix,
        moving: ComponentId,
        surface: ComponentId,
        end: [f32; 3],
        shape: CollisionShape,
        start: [f32; 3],
    ) -> Option<ZoneSweepHit> {
        let Some(placement) = Placement::of(frame) else {
            return self.world(frame).sweep(moving, surface, end, shape, start);
        };
        let (radius, half) = capsule(shape);
        let hit = self.capsule_sweep(
            moving,
            surface,
            placement.point_in(start),
            placement.point_in(end),
            placement.vector_in([0., half, 0.]),
            radius / placement.scale,
        )?;
        Some(ZoneSweepHit {
            point: placement.point_out(hit.point),
            normal: unit(placement.vector_out(hit.normal)),
            ..hit
        })
    }

    /// `contains` for this mesh placed at `frame`: the point is mapped into
    /// the mesh's space (crossings keep their parity under any affine map).
    pub fn contains_at(&self, frame: TransformMatrix, point: [f32; 3]) -> bool {
        match crate::utils::math::mat4_inverse(frame) {
            Some(inverse) => {
                let q = mat4_mul_vec4(inverse, [point[0], point[1], point[2], 1.]);
                self.contains([q[0], q[1], q[2]])
            }
            None => self.world(frame).contains(point),
        }
    }

    /// The deepest push out of the triangles meeting `bounds`, by `push`.
    fn deepest(
        &self,
        bounds: Aabb,
        mut push: impl FnMut([[f32; 3]; 3]) -> Option<[f32; 3]>,
    ) -> Option<[f32; 3]> {
        let mut best = None;
        let mut deepest = 0.;
        self.query(bounds, |tri| {
            if let Some(d) = push(tri) {
                let depth = dot(d, d);
                if depth > deepest {
                    deepest = depth;
                    best = Some(d);
                }
            }
        });
        best
    }
    fn box_translation(&self, center: [f32; 3], half_extents: [f32; 3]) -> Option<[f32; 3]> {
        let bounds = Aabb {
            min: sub(center, half_extents),
            max: add(center, half_extents),
        };
        self.deepest(bounds, |tri| box_triangle(center, half_extents, tri))
    }
    /// The capsule from `center - axis` to `center + axis`, any direction.
    fn capsule_translation(&self, center: [f32; 3], axis: [f32; 3], radius: f32) -> Option<[f32; 3]> {
        let reach = axis.map(|a| a.abs() + radius);
        let bounds = Aabb {
            min: sub(center, reach),
            max: add(center, reach),
        };
        self.deepest(bounds, |tri| {
            let (a, b) = segment_triangle(sub(center, axis), add(center, axis), tri);
            let diff = sub(a, b);
            let distance = dot(diff, diff).sqrt();
            (distance < radius).then(|| {
                scale(
                    if distance > 1e-7 {
                        scale(diff, 1. / distance)
                    } else {
                        unit(cross(sub(tri[1], tri[0]), sub(tri[2], tri[0])))
                    },
                    radius - distance,
                )
            })
        })
    }
    fn capsule_sweep(
        &self,
        moving: ComponentId,
        surface: ComponentId,
        start: [f32; 3],
        end: [f32; 3],
        axis: [f32; 3],
        radius: f32,
    ) -> Option<ZoneSweepHit> {
        let motion = sub(end, start);
        let speed = dot(motion, motion).sqrt();
        if speed < 1e-7 {
            return None;
        }
        if radius <= 0. {
            return None;
        }
        let reach = axis.map(|a| a.abs() + radius + 1e-5);
        let bounds = Aabb {
            min: std::array::from_fn(|i| start[i].min(end[i]) - reach[i]),
            max: std::array::from_fn(|i| start[i].max(end[i]) + reach[i]),
        };
        let mut result: Option<ZoneSweepHit> = None;
        self.query(bounds, |tri| {
            let mut t = 0.;
            for _ in 0..48 {
                let center = add(start, scale(motion, t));
                let (a, b) = segment_triangle(sub(center, axis), add(center, axis), tri);
                let diff = sub(a, b);
                let distance = dot(diff, diff).sqrt();
                let gap = distance - radius;
                if gap <= 1e-5 {
                    let normal = if distance > 1e-7 {
                        scale(diff, 1. / distance)
                    } else {
                        unit(cross(sub(tri[1], tri[0]), sub(tri[2], tri[0])))
                    };
                    if dot(motion, normal) < -1e-7 && result.as_ref().is_none_or(|r| t < r.fraction)
                    {
                        result = Some(ZoneSweepHit {
                            moving,
                            surface,
                            fraction: t,
                            point: b,
                            normal,
                        });
                    }
                    break;
                }
                // The triangle lies behind the plane through its nearest
                // point: only motion toward that plane can close the gap.
                let closing = -dot(motion, diff) / distance;
                if closing <= 1e-7 {
                    break;
                }
                t += gap / closing;
                if t > 1. || result.as_ref().is_some_and(|r| t >= r.fraction) {
                    break;
                }
            }
        });
        result
    }
}

/// A mesh frame that is a rotation, translation and uniform scale, so a
/// query can be mapped into the mesh's own space and its answer back, with
/// lengths divided by `scale` on the way in.
struct Placement {
    frame: TransformMatrix,
    inverse: TransformMatrix,
    scale: f32,
}
impl Placement {
    fn of(frame: TransformMatrix) -> Option<Self> {
        let columns: [[f32; 3]; 3] = std::array::from_fn(|i| [frame[i][0], frame[i][1], frame[i][2]]);
        let squared = dot(columns[0], columns[0]);
        if !(squared.is_finite() && squared > 1e-12)
            || frame[0][3] != 0.
            || frame[1][3] != 0.
            || frame[2][3] != 0.
            || frame[3][3] != 1.
        {
            return None;
        }
        let tolerance = 1e-4 * squared;
        let uniform = columns
            .iter()
            .all(|c| (dot(*c, *c) - squared).abs() <= tolerance);
        let orthogonal = [(0, 1), (0, 2), (1, 2)]
            .iter()
            .all(|&(i, j)| dot(columns[i], columns[j]).abs() <= tolerance);
        if !(uniform && orthogonal) {
            return None;
        }
        Some(Self {
            frame,
            inverse: crate::utils::math::mat4_inverse(frame)?,
            scale: squared.sqrt(),
        })
    }
    /// No rotation (or reflection): an axis-aligned box stays one.
    fn unrotated(&self) -> bool {
        (0..3).all(|i| {
            (0..3).all(|j| {
                let value = self.frame[i][j];
                if i == j {
                    value > 0.
                } else {
                    value.abs() <= 1e-4 * self.scale
                }
            })
        })
    }
    fn point_in(&self, p: [f32; 3]) -> [f32; 3] {
        let q = mat4_mul_vec4(self.inverse, [p[0], p[1], p[2], 1.]);
        [q[0], q[1], q[2]]
    }
    fn vector_in(&self, v: [f32; 3]) -> [f32; 3] {
        let q = mat4_mul_vec4(self.inverse, [v[0], v[1], v[2], 0.]);
        [q[0], q[1], q[2]]
    }
    fn point_out(&self, p: [f32; 3]) -> [f32; 3] {
        let q = mat4_mul_vec4(self.frame, [p[0], p[1], p[2], 1.]);
        [q[0], q[1], q[2]]
    }
    fn vector_out(&self, v: [f32; 3]) -> [f32; 3] {
        let q = mat4_mul_vec4(self.frame, [v[0], v[1], v[2], 0.]);
        [q[0], q[1], q[2]]
    }
}
pub fn on(world: &World, owner: ComponentId) -> Option<std::sync::Arc<TriangleMesh>> {
    world.children_of(owner).iter().find_map(|&id| {
        world
            .get_component_by_id_as::<CutGeometryComponent>(id)
            .map(|g| g.mesh.clone())
    })
}
fn capsule(shape: CollisionShape) -> (f32, f32) {
    match shape {
        CollisionShape::CapsuleY {
            radius,
            half_segment,
        } => (radius, half_segment),
        CollisionShape::Sphere { radius } => (radius, 0.),
        CollisionShape::Cube { .. } => (0., 0.),
    }
}
fn ray_triangle(o: [f32; 3], d: [f32; 3], p: [[f32; 3]; 3]) -> Option<f32> {
    let e = sub(p[1], p[0]);
    let f = sub(p[2], p[0]);
    let h = cross(d, f);
    let det = dot(e, h);
    if det.abs() < 1e-9 {
        return None;
    }
    let s = sub(o, p[0]);
    let u = dot(s, h) / det;
    if !(0. ..=1.).contains(&u) {
        return None;
    }
    let q = cross(s, e);
    let v = dot(d, q) / det;
    if v < 0. || u + v > 1. {
        return None;
    }
    let t = dot(f, q) / det;
    (t >= 0.).then_some(t)
}
fn closest(p: [f32; 3], t: [[f32; 3]; 3]) -> [f32; 3] {
    let [a, b, c] = t;
    let ab = sub(b, a);
    let ac = sub(c, a);
    let ap = sub(p, a);
    let d1 = dot(ab, ap);
    let d2 = dot(ac, ap);
    if d1 <= 0. && d2 <= 0. {
        return a;
    }
    let bp = sub(p, b);
    let d3 = dot(ab, bp);
    let d4 = dot(ac, bp);
    if d3 >= 0. && d4 <= d3 {
        return b;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0. && d1 >= 0. && d3 <= 0. {
        return add(a, scale(ab, d1 / (d1 - d3)));
    }
    let cp = sub(p, c);
    let d5 = dot(ab, cp);
    let d6 = dot(ac, cp);
    if d6 >= 0. && d5 <= d6 {
        return c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0. && d2 >= 0. && d6 <= 0. {
        return add(a, scale(ac, d2 / (d2 - d6)));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0. && (d4 - d3) >= 0. && (d5 - d6) >= 0. {
        return add(b, scale(sub(c, b), (d4 - d3) / ((d4 - d3) + (d5 - d6))));
    }
    let denominator = 1. / (va + vb + vc);
    add(
        a,
        add(scale(ab, vb * denominator), scale(ac, vc * denominator)),
    )
}
fn segments(p: [f32; 3], q: [f32; 3], a: [f32; 3], b: [f32; 3]) -> ([f32; 3], [f32; 3]) {
    let d = sub(q, p);
    let e = sub(b, a);
    let r = sub(p, a);
    let aa = dot(d, d);
    let ee = dot(e, e);
    let f = dot(e, r);
    let mut s = if aa < 1e-12 {
        0.
    } else {
        let c = dot(d, r);
        let be = dot(d, e);
        let den = aa * ee - be * be;
        if den.abs() > 1e-12 {
            ((be * f - c * ee) / den).clamp(0., 1.)
        } else {
            0.
        }
    };
    let t = if ee < 1e-12 {
        0.
    } else {
        ((dot(d, e) * s + f) / ee).clamp(0., 1.)
    };
    if aa > 1e-12 {
        s = ((dot(d, e) * t - dot(d, r)) / aa).clamp(0., 1.);
    }
    (add(p, scale(d, s)), add(a, scale(e, t)))
}
fn segment_triangle(a: [f32; 3], b: [f32; 3], tri: [[f32; 3]; 3]) -> ([f32; 3], [f32; 3]) {
    if let Some(t) = ray_triangle(a, sub(b, a), tri) {
        if t <= 1. {
            let p = add(a, scale(sub(b, a), t));
            return (p, p);
        }
    }
    let mut best = (a, closest(a, tri));
    let candidate = (b, closest(b, tri));
    if dot(sub(candidate.0, candidate.1), sub(candidate.0, candidate.1))
        < dot(sub(best.0, best.1), sub(best.0, best.1))
    {
        best = candidate;
    }
    for i in 0..3 {
        let candidate = segments(a, b, tri[i], tri[(i + 1) % 3]);
        if dot(sub(candidate.0, candidate.1), sub(candidate.0, candidate.1))
            < dot(sub(best.0, best.1), sub(best.0, best.1))
        {
            best = candidate;
        }
    }
    best
}
fn box_triangle(center: [f32; 3], ext: [f32; 3], tri: [[f32; 3]; 3]) -> Option<[f32; 3]> {
    let tri = tri.map(|p| sub(p, center));
    let edges = [
        sub(tri[1], tri[0]),
        sub(tri[2], tri[1]),
        sub(tri[0], tri[2]),
    ];
    let basis = [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];
    let mut axes = [[0.; 3]; 13];
    axes[..3].copy_from_slice(&basis);
    axes[3] = cross(edges[0], edges[1]);
    for i in 0..3 {
        for j in 0..3 {
            axes[4 + i * 3 + j] = cross(edges[i], basis[j]);
        }
    }
    let mut depth = f32::INFINITY;
    let mut result = [0.; 3];
    for axis in axes {
        if dot(axis, axis) < 1e-12 {
            continue;
        }
        let n = unit(axis);
        let projected = tri.map(|p| dot(p, n));
        let low = projected.into_iter().fold(f32::INFINITY, f32::min);
        let high = projected.into_iter().fold(f32::NEG_INFINITY, f32::max);
        let radius = (0..3).map(|i| ext[i] * n[i].abs()).sum::<f32>();
        if low >= radius || high <= -radius {
            return None;
        }
        let delta = if high + radius < radius - low {
            high + radius
        } else {
            low - radius
        };
        if delta.abs() < depth {
            depth = delta.abs();
            result = scale(n, delta);
        }
    }
    depth.is_finite().then_some(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::graphics::csg_mesh::Solid;
    fn floor() -> TriangleMesh {
        let solid = Solid::box_between([-2., -0.2, -2.], [2., 0., 2.]);
        let cutter = Solid::box_between([-0.6, -1., -0.6], [0.6, 1., 0.6]);
        TriangleMesh::new(&solid.cut(&cutter).unwrap().0.mesh())
    }
    #[test]
    fn hole_has_no_ray_or_capsule_collision_but_rim_does() {
        let floor = floor();
        assert!(floor.ray([0., 1., 0.], [0., -1., 0.]).is_none());
        assert!((floor.ray([1., 1., 0.], [0., -1., 0.]).unwrap() - 1.).abs() < 1e-5);
        let (distance, face) = floor.ray_hit::<true>([1., 1., 0.], [0., -1., 0.]).unwrap();
        assert!((distance - 1.).abs() < 1e-5);
        assert!(
            floor
                .triangle(face)
                .unwrap()
                .iter()
                .all(|point| point[1].abs() < 1e-5)
        );
        let shape = CollisionShape::capsule_y(0.1, 0.4);
        assert!(floor.translation([0., 0., 0.], shape).is_none());
        assert!(floor.translation([0.58, 0., 0.], shape).is_some());
        assert!(floor.translation([1., 0.45, 0.], shape).unwrap()[1] > 0.);
        assert!(
            floor
                .sweep(
                    ComponentId::default(),
                    ComponentId::default(),
                    [0., -2., 0.],
                    shape,
                    [0., 2., 0.]
                )
                .is_none()
        );
        let hit = floor
            .sweep(
                ComponentId::default(),
                ComponentId::default(),
                [1., -2., 0.],
                shape,
                [1., 2., 0.],
            )
            .unwrap();
        assert!((hit.fraction - 0.375).abs() < 1e-3);
        assert!(hit.normal[1] > 0.99);
    }
    #[test]
    fn placed_queries_match_the_world_copy_without_building_it() {
        use crate::utils::math::mat4_mul;
        let floor = floor();
        let uniform = |k: f32, at: [f32; 3]| {
            [[k, 0., 0., 0.], [0., k, 0., 0.], [0., 0., k, 0.], [at[0], at[1], at[2], 1.]]
        };
        let (c, s) = (0.7f32.cos(), 0.7f32.sin());
        let yaw = [[c, 0., -s, 0.], [0., 1., 0., 0.], [s, 0., c, 0.], [0., 0., 0., 1.]];
        let (c, s) = (0.3f32.cos(), 0.3f32.sin());
        let tilt = [[1., 0., 0., 0.], [0., c, s, 0.], [0., -s, c, 0.], [0., 0., 0., 1.]];
        // Rotated (the capsule's axis tilts in the mesh's space), scaled, moved.
        let mut rotated = mat4_mul(mat4_mul(yaw, tilt), uniform(1.5, [0.; 3]));
        rotated[3] = [3., 1., -2., 1.];
        let scaled = uniform(1.5, [-1., 0.5, 4.]);
        let place = |frame: TransformMatrix, p: [f32; 3]| {
            let q = mat4_mul_vec4(frame, [p[0], p[1], p[2], 1.]);
            [q[0], q[1], q[2]]
        };
        let near = |a: Option<[f32; 3]>, b: Option<[f32; 3]>| match (a, b) {
            (Some(a), Some(b)) => (0..3).all(|i| (a[i] - b[i]).abs() < 1e-3),
            (None, None) => true,
            _ => false,
        };
        let capsule = CollisionShape::capsule_y(0.1, 0.4);
        let cube = CollisionShape::cube_half_extents([0.1; 3]);
        let id = ComponentId::default();
        // In the mesh's space: in the hole, just off its rim, resting a
        // little into the floor, well clear of it. Shallow from above, so
        // every triangle that pushes agrees (deeper probes tie between
        // opposite faces, settled by BVH order, which the copy doesn't share).
        let capsule_probes = [[0., 0., 0.], [0.66, 0.3, 0.], [1., 0.3, 0.3], [1.5, 1.5, -1.]];
        let cube_probes = [[0., 0., 0.], [0.68, 0.04, 0.], [1., 0.04, 0.3], [1.5, 1.5, -1.]];
        for (frame, shape, probes) in [
            (rotated, capsule, capsule_probes),
            (scaled, capsule, capsule_probes),
            (scaled, cube, cube_probes),
        ] {
            let probes = probes.map(|p| place(frame, p));
            let placed = probes.map(|p| floor.translation_at(frame, p, shape));
            let (start, end) = (place(frame, [1., 2., 0.]), place(frame, [1., -2., 0.]));
            let swept = floor.sweep_at(frame, id, id, end, capsule, start).unwrap();
            let solid = place(frame, [1., -0.1, 1.]);
            assert!(floor.contains_at(frame, solid));
            assert!(floor.cache.lock().unwrap().is_none(), "no world-space copy built");

            let copy = floor.world(frame);
            assert!(placed[1].is_some(), "the rim pushes");
            for (p, placed) in probes.into_iter().zip(placed) {
                assert!(near(placed, copy.translation(p, shape)), "{shape:?} at {p:?}");
            }
            let expected = copy.sweep(id, id, end, capsule, start).unwrap();
            assert!((swept.fraction - expected.fraction).abs() < 1e-3);
            assert!(near(Some(swept.normal), Some(expected.normal)));
            assert!(near(Some(swept.point), Some(expected.point)));
            assert!(copy.contains(solid));
            *floor.cache.lock().unwrap() = None;
        }
    }
    #[test]
    fn fast_capsule_hits_wall_and_box_contacts_work() {
        let wall = TriangleMesh::new(&Solid::box_between([-2., -2., -0.1], [2., 2., 0.1]).mesh());
        let shape = CollisionShape::capsule_y(0.1, 0.3);
        let hit = wall
            .sweep(
                ComponentId::default(),
                ComponentId::default(),
                [0., 0., -3.],
                shape,
                [0., 0., 3.],
            )
            .unwrap();
        assert!(hit.normal[2] > 0.99);
        assert!(
            wall.translation([0., 0., 0.15], CollisionShape::cube_half_extents([0.1; 3]))
                .unwrap()[2]
                > 0.
        );
    }
}
