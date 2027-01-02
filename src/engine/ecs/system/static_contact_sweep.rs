//! Stops a fast mover at the first surface on its way. The contact pass
//! otherwise tests where a mover ended up (only floors and meshes are swept),
//! so a player flying a metre a frame would pass whole walls between frames.
use super::*;
use crate::engine::ecs::component::CollisionShape;
use crate::utils::math::{vec3_add, vec3_cross, vec3_dot, vec3_len, vec3_scale, vec3_sub};

/// Moves up to this share of the mover's radius can't pass a surface without
/// overlapping it on the near side, so they aren't swept.
const SWEEP_FROM_RADIUS: f32 = 0.9;
/// Surfaces met in one move before what is left of it is dropped.
const MAX_BOUNCES: usize = 4;

/// The mover being swept, and whose zones it ignores.
pub(super) struct SweptMover<'a> {
    pub collidable: ComponentId,
    pub zone: ComponentId,
    pub owner: ComponentId,
    pub target: ComponentId,
    pub carried: Option<&'a [ComponentId]>,
}

impl StaticContactSystem {
    /// Move from `previous` toward `center`, sliding along what is in the
    /// way. Returns where it ends, or `None` if the move is slow or clear.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn sweep_fast_move(
        &mut self,
        world: &mut World,
        spaces: &Spaces,
        mover: &SweptMover,
        previous: [f32; 3],
        center: [f32; 3],
        shape: CollisionShape,
        apply_friction: bool,
        candidates: &mut Vec<(usize, usize)>,
    ) -> Option<[f32; 3]> {
        let (CollisionShape::CapsuleY { radius, .. } | CollisionShape::Sphere { radius }) = shape
        else {
            return None;
        };
        let mut left = vec3_sub(center, previous);
        let length = vec3_len(left);
        if !length.is_finite() || length <= radius * SWEEP_FROM_RADIUS {
            return None;
        }
        let mut at = previous;
        let mut planes = [[0.0; 3]; MAX_BOUNCES];
        for bounce in 0..MAX_BOUNCES {
            let end = vec3_add(at, left);
            self.query_candidates(spaces, at, end, shape, true, candidates);
            let mut first: Option<(f32, [f32; 3], usize, usize)> = None;
            for &(slot, index) in candidates.iter() {
                let space = spaces[slot].expect("queried space");
                let surface = surface_in(&self.broad_phase, &space, index);
                self.narrow_phase_tests += 1;
                let Some(hit) =
                    surface.capsule_cast(mover.zone, space.point(at), space.point(end), shape)
                else {
                    continue;
                };
                if first.is_some_and(|(fraction, ..)| hit.fraction >= fraction) {
                    continue;
                }
                // Few surfaces are hit, so whose they are is asked last.
                if surface.zone == mover.zone
                    || own_zone(world, surface.zone, mover.owner, mover.target)
                    || space
                        .exclude
                        .is_some_and(|root| is_body_part(world, surface.zone, root))
                    || mover.carried.is_some_and(|roots| {
                        roots.iter().any(|&r| is_body_part(world, surface.zone, r))
                    })
                {
                    continue;
                }
                first = Some((hit.fraction, space.vector_to_world(hit.normal), slot, index));
            }
            let Some((fraction, normal, slot, index)) = first else {
                return (bounce > 0).then_some(end);
            };
            at = vec3_add(at, vec3_scale(left, fraction));
            let rest = vec3_scale(left, 1.0 - fraction);
            let space = spaces[slot].expect("queried space");
            let surface = surface_in(&self.broad_phase, &space, index);
            let friction = if apply_friction { surface.friction } else { 0.0 };
            if surface.observes_contacts() {
                self.contacts.push(ContactObservation {
                    collidable: surface.collidable,
                    zone: surface.zone,
                    other: mover.collidable,
                    other_zone: mover.zone,
                    separation: vec3_scale(normal, vec3_dot(rest, normal).min(0.0)),
                });
            }
            let zone = surface.zone;
            self.note_push(
                world,
                zone,
                vec3_scale(normal, -vec3_dot(rest, normal).min(0.0)),
            );
            resolve_contact_velocity(world, mover.target, normal, friction);
            self.correction_iterations += 1;
            left = slide(rest, normal, &planes[..bounce]);
            planes[bounce] = normal;
            if vec3_len(left) < 1.0e-4 {
                break;
            }
        }
        Some(at)
    }
}

/// What is left of a move after meeting a surface: along it, along the
/// crease with one met earlier, or nothing in a corner.
fn slide(rest: [f32; 3], normal: [f32; 3], earlier: &[[f32; 3]]) -> [f32; 3] {
    let blocked = |motion: [f32; 3], plane: &[f32; 3]| vec3_dot(motion, *plane) < -1.0e-5;
    let along = vec3_sub(rest, vec3_scale(normal, vec3_dot(rest, normal).min(0.0)));
    let Some(plane) = earlier.iter().find(|plane| blocked(along, plane)) else {
        // Off the surface by a hair, so the next cast doesn't meet it again.
        return vec3_add(along, vec3_scale(normal, 1.0e-5));
    };
    let crease = vec3_cross(normal, *plane);
    let length = vec3_len(crease);
    if length < 1.0e-4 {
        return [0.0; 3];
    }
    let crease = vec3_scale(crease, 1.0 / length);
    let along = vec3_scale(crease, vec3_dot(rest, crease));
    if earlier.iter().any(|plane| blocked(along, plane)) {
        return [0.0; 3];
    }
    along
}
