//! The surface normal at a reported ray hit. The narrow phase answers only
//! how far along the ray a renderable is hit; scripts that react to the
//! surface (a dent, a decal, a glancing shot) need its facing too. Worked
//! out once per reported hit, from the same shape the narrow phase used, so
//! candidate tests stay as cheap as they were.
use super::RayCastSystem;
use crate::engine::ecs::system::triangle_collision;
use crate::engine::ecs::component::RaycastableShapeType;
use crate::engine::ecs::system::TransformSystem;
use crate::engine::ecs::{ComponentId, World};
use crate::utils::math;

impl RayCastSystem {
    /// The world-space unit normal of `renderable` where the ray
    /// `origin + dir * t` hits it, facing back along the ray. Falls back to
    /// `-dir` (a square-on hit) when the shape gives none.
    pub(crate) fn hit_normal(
        world: &World,
        renderable: ComponentId,
        origin: [f32; 3],
        dir: [f32; 3],
        t: f32,
    ) -> [f32; 3] {
        let facing = |n: [f32; 3]| {
            let n = math::vec3_normalize(n);
            if !n.iter().all(|v| v.is_finite()) || math::vec3_len(n) < 0.5 {
                return None;
            }
            Some(if math::vec3_dot(n, dir) > 0.0 { math::vec3_scale(n, -1.0) } else { n })
        };
        Self::local_hit_normal(world, renderable, origin, dir, t)
            .and_then(|(inverse, n)| {
                // Normals transform by the inverse transpose (column-major).
                facing(std::array::from_fn(|j| {
                    (0..3).map(|i| inverse[j][i] * n[i]).sum::<f32>()
                }))
            })
            .unwrap_or_else(|| math::vec3_scale(math::vec3_normalize(dir), -1.0))
    }

    /// The renderable's inverse world matrix and the hit's normal in its
    /// local space.
    fn local_hit_normal(
        world: &World,
        renderable: ComponentId,
        origin: [f32; 3],
        dir: [f32; 3],
        t: f32,
    ) -> Option<([[f32; 4]; 4], [f32; 3])> {
        let inverse = math::mat4_inverse(TransformSystem::world_model(world, renderable)?)?;
        let o = math::mat4_mul_vec4(inverse, [origin[0], origin[1], origin[2], 1.0]);
        let d = math::mat4_mul_vec4(inverse, [dir[0], dir[1], dir[2], 0.0]);
        let (o, d) = ([o[0], o[1], o[2]], [d[0], d[1], d[2]]);
        if let Some(mesh) = triangle_collision::on(world, renderable) {
            let (_, face) = mesh.ray_hit::<true>(o, d)?;
            let [a, b, c] = mesh.triangle(face)?;
            return Some((inverse, math::vec3_cross(math::vec3_sub(b, a), math::vec3_sub(c, a))));
        }
        let hit = [origin[0] + dir[0] * t, origin[1] + dir[1] * t, origin[2] + dir[2] * t];
        let p = math::mat4_mul_vec4(inverse, [hit[0], hit[1], hit[2], 1.0]);
        let p = [p[0], p[1], p[2]];
        let n = match Self::resolved_shape_for_renderable(world, renderable) {
            RaycastableShapeType::Quad2D
            | RaycastableShapeType::Triangle2D
            | RaycastableShapeType::Ring2D
            | RaycastableShapeType::Circle2D => [0.0, 0.0, 1.0],
            RaycastableShapeType::Cone => {
                // The narrow phase's cylinder proxy: a cap, else the side.
                if p[2].abs() >= 0.5 - 1e-3 {
                    [0.0, 0.0, p[2].signum()]
                } else {
                    [p[0], p[1], 0.0]
                }
            }
            RaycastableShapeType::Tetrahedron => {
                let p0 = [0.0, 0.0, 0.6123724];
                let p1 = [-0.5, -0.2886751, -0.2041241];
                let p2 = [0.5, -0.2886751, -0.2041241];
                let p3 = [0.0, 0.5773503, -0.2041241];
                // The face whose plane the hit lies closest to.
                [[p0, p1, p2], [p0, p3, p1], [p0, p2, p3], [p1, p3, p2]]
                    .into_iter()
                    .map(|[a, b, c]| {
                        let n = math::vec3_normalize(math::vec3_cross(
                            math::vec3_sub(b, a),
                            math::vec3_sub(c, a),
                        ));
                        (math::vec3_dot(n, math::vec3_sub(p, a)).abs(), n)
                    })
                    .min_by(|x, y| x.0.total_cmp(&y.0))?
                    .1
            }
            // Boxes, and shapes tested by bounds: the unit cube's face the
            // hit is nearest.
            RaycastableShapeType::Box
            | RaycastableShapeType::Aabb
            | RaycastableShapeType::InferFromBaseMesh => {
                let axis = (0..3).max_by(|&x, &y| p[x].abs().total_cmp(&p[y].abs()))?;
                let mut n = [0.0; 3];
                n[axis] = p[axis].signum();
                n
            }
        };
        Some((inverse, n))
    }
}
