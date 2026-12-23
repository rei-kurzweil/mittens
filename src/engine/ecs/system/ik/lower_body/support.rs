//! Read-only flat support queries against the shared, retained contact BVH.
use super::LowerBodyStatus;
use super::rig::{below, matrix};
use crate::engine::ecs::component::{
    AvatarControlComponent, CollidableComponent, ComponentRef, QueryRootMode, ZoneComponent,
    resolve_component_ref,
};
use crate::engine::ecs::system::{
    collidable_bvh::{CollidableBvh, SupportSurface},
    collision_geometry,
};
use crate::engine::ecs::{ComponentId, World};
use crate::engine::transform::{TransformMatrix, TransformTrs};
use crate::utils::math::{mat4_inverse, mat4_mul_vec4};
use std::cell::RefCell;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Support {
    pub zone: ComponentId,
    pub height: f32,
    pub probe: [f32; 2],
}

/// Rigs with scene-owned collision can name a floor-relative movement root.
/// Resolve its selector on topology changes and read the current pose directly.
#[derive(Debug, Default)]
pub(super) struct VisualFloorAnchor {
    source: Option<ComponentRef>,
    revision: Option<u64>,
    target: Option<ComponentId>,
}

impl VisualFloorAnchor {
    pub fn position(
        &mut self,
        world: &World,
        owner: ComponentId,
        source: Option<&ComponentRef>,
    ) -> Option<[f32; 3]> {
        let source = source?;
        let revision = world.query_revision();
        let source_changed = self.source.as_ref() != Some(source);
        if source_changed || self.revision != Some(revision) {
            self.target =
                resolve_component_ref(world, source, Some(owner), QueryRootMode::WorldRoot)
                    .filter(|&target| below(world, owner, target));
            self.revision = Some(revision);
            if source_changed {
                self.source = Some(source.clone());
            }
        }
        let frame = matrix(world, self.target?).ok()?;
        let position = [frame[3][0], frame[3][1], frame[3][2]];
        position.into_iter().all(f32::is_finite).then_some(position)
    }
}

pub(super) struct SupportQuery<'a> {
    world: &'a World,
    index: &'a CollidableBvh,
    candidates: &'a [usize],
    owner: ComponentId,
    center: [f32; 3],
    bottom: f32,
    margin: f32,
    trace: Option<&'a RefCell<Vec<SupportSurface>>>,
    /// A carried body's deck: its CollisionContext's surfaces, which the
    /// world index keeps out of its tree, searched in the deck's frame.
    deck: Option<DeckSupport<'a>>,
}

/// A deck's CollisionContext for a support query: the context, its frame's
/// world matrix and inverse, and its surfaces near the body.
pub(super) struct DeckSupport<'a> {
    context: ComponentId,
    to_world: TransformMatrix,
    to_deck: TransformMatrix,
    candidates: &'a [usize],
}

fn transform_point(m: TransformMatrix, p: [f32; 3]) -> [f32; 3] {
    let v = mat4_mul_vec4(m, [p[0], p[1], p[2], 1.0]);
    [v[0], v[1], v[2]]
}

impl<'a> SupportQuery<'a> {
    pub fn center(&self) -> [f32; 3] {
        self.center
    }
    pub fn new(
        world: &'a World,
        index: &'a CollidableBvh,
        avatar: &AvatarControlComponent,
        id: ComponentId,
        soles: [[f32; 3]; 2],
        previous_floor: Option<f32>,
        kneeling: bool,
        visual_floor_origin: Option<[f32; 3]>,
        scale: f32,
        horizontal_padding: f32,
        vertical_padding: f32,
        stack: &mut Vec<usize>,
        candidates: &'a mut Vec<usize>,
        deck: Option<(ComponentId, TransformMatrix)>,
        deck_candidates: &'a mut Vec<usize>,
        trace: Option<&'a RefCell<Vec<SupportSurface>>>,
    ) -> Result<Self, LowerBodyStatus> {
        use LowerBodyStatus::{Pending, UnsupportedRig};
        let (center, mut min, mut max, bottom) = if avatar.collision_enabled {
            if !avatar.capsule_ready {
                return Err(Pending);
            }
            let capsule = avatar.capsule_transform_id.ok_or(Pending)?;
            let collider = avatar.capsule_collidable_id.ok_or(Pending)?;
            let zone = world.parent_of(collider).ok_or(Pending)?;
            let shape = world
                .get_component_by_id_as::<ZoneComponent>(zone)
                .filter(|z| z.enabled)
                .ok_or(Pending)?
                .shape;
            let frame = matrix(world, capsule).map_err(UnsupportedRig)?;
            let (mut center, shape) = collision_geometry::axis_aligned_world_shape(shape, frame)
                .ok_or(UnsupportedRig("invalid capsule frame"))?;
            if kneeling
                && let Some(target) = avatar.capsule_vertical_source.or_else(|| {
                    avatar.movement_target.as_ref()?;
                    world
                        .get_component_by_id_as::<CollidableComponent>(collider)?
                        .movement_target_id
                })
                && below(world, id, target)
                && let Ok(frame) = matrix(world, target)
                && let Some((standing, standing_y)) = avatar.capsule_standing
            {
                // Network and scripted rigs can parent the collision body to
                // their pitched model. Probe near the locomotion floor origin
                // so a floating crawl pose can't move the query off the floor.
                let base = frame[3][1] + standing_y + standing.aabb_local().0[1];
                center[1] = base - shape.aabb_local().0[1];
            }
            let (min, max) = collision_geometry::transformed_aabb(
                shape,
                TransformTrs::new(center, [0.0, 0.0, 0.0, 1.0], [1.0; 3])
                    .to_matrix()
                    .unwrap(),
            );
            (center, min, max, min[1])
        } else if let Some([x, bottom, z]) = visual_floor_origin {
            let center = [x, bottom + scale * 0.5, z];
            (center, [x, bottom, z], center, bottom)
        } else {
            // Visual/network rigs still need read-only floor support. Derive a
            // query frame from their soles without enabling collision response
            // or creating a capsule that could move the received locomotion root.
            // Rest FK follows crouching; an already acquired floor does not.
            // Re-query the BVH at that plane instead of moving the received root.
            let bottom = previous_floor.unwrap_or_else(|| soles[0][1].min(soles[1][1]));
            let center = [
                (soles[0][0] + soles[1][0]) * 0.5,
                soles[0][1].max(soles[1][1]).max(bottom) + scale * 0.5,
                (soles[0][2] + soles[1][2]) * 0.5,
            ];
            (center, [center[0], bottom, center[2]], center, bottom)
        };
        let margin = avatar.crouch_support_margin * scale;
        if !margin.is_finite() || margin <= 0.0 {
            return Err(UnsupportedRig("invalid support margin"));
        }
        for sole in soles {
            for axis in 0..3 {
                min[axis] = min[axis].min(sole[axis]);
                max[axis] = max[axis].max(sole[axis]);
            }
        }
        for axis in 0..3 {
            let padding = margin
                + if axis == 1 {
                    vertical_padding
                } else {
                    horizontal_padding
                };
            min[axis] -= padding;
            max[axis] += padding;
        }
        // Feet stand on drawn steps, not the capsule's fine rises.
        index.query_support(min, max, stack, candidates);
        // A deck's surfaces are local to its frame: query the box's bounds
        // there.
        let deck = deck.and_then(|(context, to_world)| {
            let to_deck = mat4_inverse(to_world)?;
            let mut local_min = [f32::INFINITY; 3];
            let mut local_max = [f32::NEG_INFINITY; 3];
            for corner in 0..8 {
                let p = transform_point(
                    to_deck,
                    std::array::from_fn(|axis| {
                        if corner & (1 << axis) == 0 { min[axis] } else { max[axis] }
                    }),
                );
                for axis in 0..3 {
                    local_min[axis] = local_min[axis].min(p[axis]);
                    local_max[axis] = local_max[axis].max(p[axis]);
                }
            }
            index.context_query_support(context, local_min, local_max, stack, deck_candidates);
            Some(DeckSupport {
                context,
                to_world,
                to_deck,
                candidates: deck_candidates,
            })
        });
        Ok(Self {
            world,
            index,
            candidates,
            owner: world.parent_of(id).ok_or(Pending)?,
            center,
            bottom,
            margin,
            trace,
            deck,
        })
    }

    pub fn at(&self, sole: [f32; 3]) -> Option<Support> {
        self.find(sole, None, self.margin)
    }

    pub fn retains(&self, sole: [f32; 3], support: Support) -> bool {
        self.retains_within(sole, support, self.margin)
    }

    /// Support up to `reach` above or below the body's floor (a stair's
    /// rise, for stepping), rather than the crouch margin. The query was
    /// padded vertically for it (`vertical_padding`).
    pub fn at_within(&self, sole: [f32; 3], reach: f32) -> Option<Support> {
        self.find(sole, None, reach.max(self.margin))
    }

    pub fn retains_within(&self, sole: [f32; 3], support: Support, reach: f32) -> bool {
        self.find(sole, Some(support.zone), reach.max(self.margin))
            .is_some_and(|current| (current.height - support.height).abs() < 0.001)
    }

    fn find(&self, sole: [f32; 3], zone: Option<ComponentId>, margin: f32) -> Option<Support> {
        if self.trace.is_some() {
            self.find_support::<true>(sole, zone, margin)
        } else {
            self.find_support::<false>(sole, zone, margin)
        }
    }

    fn find_support<const FACE: bool>(
        &self,
        sole: [f32; 3],
        zone: Option<ComponentId>,
        margin: f32,
    ) -> Option<Support> {
        let mut support: Option<Support> = None;
        let mut winning = None;
        for &candidate in self.candidates {
            let surface = self.index.surface(candidate);
            if zone.is_some_and(|zone| zone != surface.zone)
                || below(self.world, surface.zone, self.owner)
                || below(self.world, surface.frame_id, self.owner)
            {
                continue;
            }
            let hit = if FACE {
                surface.flat_support_hit::<true>(sole, self.center, self.bottom, margin)
            } else {
                surface
                    .flat_support(sole, self.center, self.bottom, margin)
                    .map(|height| (height, 0))
            };
            let Some((height, triangle)) = hit else {
                continue;
            };
            if support
                .is_none_or(|old| (height - self.bottom).abs() < (old.height - self.bottom).abs())
            {
                support = Some(Support {
                    zone: surface.zone,
                    height,
                    probe: [sole[0], sole[2]],
                });
                if FACE {
                    winning = Some((surface, height, triangle));
                }
            }
        }
        // The deck's surfaces, in its frame: the sole and body there, the
        // height found back in the world (exact while the deck stays upright;
        // a tilted deck measures along its own up).
        if let Some(deck) = &self.deck {
            let local_sole = transform_point(deck.to_deck, sole);
            let local_center = transform_point(deck.to_deck, self.center);
            let local_bottom = local_center[1] - (self.center[1] - self.bottom);
            for &candidate in deck.candidates {
                let surface = self.index.context_surface(deck.context, candidate);
                if zone.is_some_and(|zone| zone != surface.zone)
                    || below(self.world, surface.zone, self.owner)
                    || below(self.world, surface.frame_id, self.owner)
                {
                    continue;
                }
                let Some(local_height) =
                    surface.flat_support(local_sole, local_center, local_bottom, margin)
                else {
                    continue;
                };
                let height =
                    transform_point(deck.to_world, [local_sole[0], local_height, local_sole[2]])[1];
                if support
                    .is_none_or(|old| (height - self.bottom).abs() < (old.height - self.bottom).abs())
                {
                    support = Some(Support {
                        zone: surface.zone,
                        height,
                        probe: [sole[0], sole[2]],
                    });
                    // A deck hit has no world-space face for the trace.
                    winning = None;
                }
            }
        }
        if FACE
            && let Some((surface, height, triangle)) = winning
            && let Some(hit) = surface.support_surface([sole[0], height, sole[2]], triangle)
            && let Some(trace) = self.trace
        {
            trace.borrow_mut().push(hit);
        }
        support
    }
}
