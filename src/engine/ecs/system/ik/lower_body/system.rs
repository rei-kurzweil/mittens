//! The only lower-body scheduler and pose writer. Per-avatar state lives here.
use super::leg::solve_leg;
use super::rig::*;
use super::support::{Support, VisualFloorAnchor};
use super::walking_debug::{WalkingFrame, WalkingOverlay};
use super::{FootGoal, FootPhase, FootState, LowerBodyStatus, crouch, support::SupportQuery};
use super::tracked::{AvatarLegs, LegTracking};
use super::{WalkingDiagnostics, tracked, walking::WalkingState};
use crate::engine::ecs::component::{
    AvatarControlComponent, CollisionResponse, InputComponent, InputXRComponent, WalkingIkComponent,
};
use crate::engine::ecs::system::collidable_bvh::{CollidableBvh, SupportSurface};
use crate::engine::ecs::system::ik::body::KNEE_RADIUS;
use crate::engine::ecs::system::static_contact_system::StaticContactSystem;
use crate::engine::ecs::system::{AttachmentSystem, HumanoidBoneMapSystem};
use crate::engine::ecs::{ComponentId, SignalEmitter, World};
use crate::engine::graphics::VisualWorld;
use crate::engine::transform::TransformMatrix;
use crate::utils::math::{
    mat4_inverse, mat4_mul, mat4_mul_vec4, quat_rotate_vec3, vec3_len, vec3_sub,
};
use std::cell::RefCell;
use std::collections::HashMap;

/// Rest soles moving across the ground slower than this (m/s) count as
/// standing still, for the contact gap.
const STANDING_SPEED: f32 = 0.15;

#[derive(Debug, Default)]
pub struct LowerBodyIkSystem {
    pub(super) avatars: HashMap<ComponentId, LowerBodyInstance>,
    traversal: Vec<usize>,
    candidates: Vec<usize>,
    /// A carried avatar's deck surfaces near its feet (see `deck_candidates`
    /// in `SupportQuery::new`).
    deck_candidates: Vec<usize>,
    /// This frame's carried avatars and their decks' CollisionContexts.
    decks: Vec<(ComponentId, ComponentId)>,
    support_target: Option<ComponentId>,
    support_hits: RefCell<Vec<SupportSurface>>,
    walking_target: Option<ComponentId>,
    walking_frame: Option<WalkingFrame>,
    walking_overlay: WalkingOverlay,
    /// The XR-tracked avatar's contact gap this frame (see `xr_contact_gap`).
    xr_gap: (Option<ComponentId>, Option<f32>),
}
#[derive(Debug, Default)]
pub(super) struct LowerBodyInstance {
    pub(super) rig: Option<LowerBodyRig>,
    binding_key: Option<(ComponentId, u64)>,
    bind_error: Option<&'static str>,
    status: LowerBodyStatus,
    feet: Option<[FootState; 2]>,
    posture_floor: Option<Support>,
    visual_floor_anchor: VisualFloorAnchor,
    support_frame: Option<(ComponentId, f32)>,
    /// The deck the avatar was carried on last frame: its CollisionContext
    /// and that context's frame's world matrix then.
    deck: Option<(ComponentId, TransformMatrix)>,
    walking: WalkingState,
    airborne: super::airborne::AirborneState,
    sole_offsets: Option<[[f32; 3]; 2]>,
    /// Set from the body solver: kneel instead of standing/crouching, on the
    /// body solver's last known floor when this system has lost its own.
    kneeling: bool,
    kneel_floor: Option<f32>,
    kneel_gait: super::kneel::KneelGait,
    /// Where the rest soles were last frame (their mean X/Z), to tell
    /// standing still from moving for the contact gap.
    last_stance: Option<[f32; 2]>,
    /// Webcam leg goals from a `MediaPipeTracking.legs(true)` AVC child.
    leg_tracking: LegTracking,
    /// Last status reported for requested-but-blocked webcam legs.
    leg_blocked: Option<LowerBodyStatus>,
}
impl LowerBodyIkSystem {
    pub fn register(&mut self, id: ComponentId) {
        self.avatars.entry(id).or_default();
    }
    pub fn remove(&mut self, id: ComponentId) {
        self.avatars.remove(&id);
    }
    pub fn status(&self, id: ComponentId) -> LowerBodyStatus {
        self.avatars.get(&id).map(|a| a.status).unwrap_or_default()
    }
    pub fn feet(&self, id: ComponentId) -> Option<&[FootState; 2]> {
        self.avatars.get(&id)?.feet.as_ref()
    }
    /// The CollisionContext (a carried avatar's deck) its feet searched
    /// last frame, if any.
    pub fn deck(&self, id: ComponentId) -> Option<ComponentId> {
        self.avatars.get(&id)?.deck.map(|(context, _)| context)
    }
    pub(crate) fn set_debug_targets(
        &mut self,
        support: Option<ComponentId>,
        walking: Option<ComponentId>,
    ) {
        if self.support_target != support {
            self.support_hits.get_mut().clear();
        }
        self.support_target = support;
        self.walking_target = walking;
    }

    pub(in crate::engine::ecs::system::ik) fn support_surface(
        &self,
        id: ComponentId,
        foot: &FootState,
    ) -> Option<SupportSurface> {
        self.traced_surface(
            id,
            foot.support?,
            foot.support_height?,
            foot.support_probe?,
        )
    }

    /// A real surface near the collision body or locomotion origin when neither knee could plant.
    pub(in crate::engine::ecs::system::ik) fn posture_floor(
        &self,
        id: ComponentId,
    ) -> Option<(f32, ComponentId, Option<SupportSurface>)> {
        let hit = self.avatars.get(&id)?.posture_floor?;
        Some((
            hit.height,
            hit.zone,
            self.traced_surface(id, hit.zone, hit.height, hit.probe),
        ))
    }

    fn traced_surface(
        &self,
        id: ComponentId,
        zone: ComponentId,
        height: f32,
        [x, z]: [f32; 2],
    ) -> Option<SupportSurface> {
        if self.support_target != Some(id) {
            return None;
        }
        self.support_hits
            .borrow()
            .iter()
            .copied()
            .rev()
            .find(|hit| {
                hit.zone == zone
                    && hit.point[0] == x
                    && hit.point[2] == z
                    && (hit.point[1] - height).abs() < 0.001
            })
    }

    pub(crate) fn draw_walking_debug(
        &mut self,
        world: &mut World,
        visuals: &VisualWorld,
        emit: &mut dyn SignalEmitter,
        dt: f32,
    ) {
        let target = self.walking_target.and_then(|id| {
            let instance = self.avatars.get(&id)?;
            Some((id, instance.status, instance.feet))
        });
        self.walking_overlay.draw(
            world,
            visuals,
            emit,
            target,
            self.walking_frame.as_ref(),
            dt,
        );
    }
    /// Copy this frame's webcam body pose to each avatar with a
    /// `MediaPipeTracking.legs(true)` child. Call before `tick`.
    pub fn sync_tracking(
        &mut self,
        world: &World,
        mediapipe: &crate::engine::ecs::system::mediapipe_tracking_system::MediaPipeTrackingSystem,
    ) {
        use crate::engine::ecs::component::MediaPipeTrackingComponent;
        for (&id, instance) in &mut self.avatars {
            instance.leg_tracking.pose = world
                .children_of(id)
                .iter()
                .find(|&&child| {
                    world
                        .get_component_by_id_as::<MediaPipeTrackingComponent>(child)
                        .is_some_and(|tracking| tracking.legs)
                })
                .and_then(|&child| mediapipe.pose(child).copied());
        }
    }
    /// Kneel each avatar the body solver has mostly blended into horizontal.
    pub fn sync_modes(&mut self, body: &crate::engine::ecs::system::ik::body::BodySolverSystem) {
        for (&id, instance) in &mut self.avatars {
            let kneeling = body.weight(id) >= 0.5;
            instance.kneel_floor = body.floor(id);
            if kneeling != instance.kneeling {
                instance.kneeling = kneeling;
                instance.walking.reset();
                instance.kneel_gait = Default::default();
            }
        }
    }
    /// Lowest solved knee joint height above its foot's support, or `None`
    /// without support. Negative means a knee is below the floor.
    pub fn knee_clearance(&self, id: ComponentId) -> Option<f32> {
        self.avatars
            .get(&id)?
            .feet
            .as_ref()?
            .iter()
            .filter_map(|f| f.support_height.map(|floor| f.knee[1] - floor))
            .min_by(f32::total_cmp)
    }
    /// Completed crawl steps per leg (left, right) since kneeling began.
    pub fn crawl_steps(&self, id: ComponentId) -> Option<[u64; 2]> {
        Some(self.avatars.get(&id)?.kneel_gait.steps)
    }
    pub fn walking(&self, id: ComponentId) -> Option<WalkingDiagnostics> {
        Some(self.avatars.get(&id)?.walking.diagnostics())
    }
    /// Capture resolved leg bindings before AVC's queued head splices invalidate
    /// the map report. Calibration still belongs to this system, never AVC.
    pub fn prepare_bindings(
        &mut self,
        world: &World,
        maps: &HumanoidBoneMapSystem,
        emit: &mut dyn SignalEmitter,
    ) {
        for (&id, instance) in &mut self.avatars {
            if let Some(avatar) = world.get_component_by_id_as::<AvatarControlComponent>(id) {
                instance.sync_binding(world, avatar, maps, emit);
            }
        }
    }
    /// The avatar driven by valid XR tracking, and how far its posture's
    /// contacts are from the support under them after the legs have
    /// reached for it this frame: the lower standing sole when upright, the
    /// lower knee when kneeling or crawling. Positive floats, negative sinks
    /// (the legs can't bend further). No gap while it isn't standing on
    /// anything near its capsule (jumping, falling, flying), rides a mount,
    /// or has no collision. For `locomotion_contact`.
    pub fn xr_contact_gap(&self) -> (Option<ComponentId>, Option<f32>) {
        self.xr_gap
    }

    /// Each avatar this system drives and its status, for diagnostics.
    pub fn avatar_statuses(&self) -> Vec<(ComponentId, LowerBodyStatus)> {
        self.avatars.iter().map(|(&id, instance)| (id, instance.status)).collect()
    }

    pub fn tick(
        &mut self,
        world: &World,
        emit: &mut dyn SignalEmitter,
        contacts: &mut StaticContactSystem,
        attachments: &AttachmentSystem,
        maps: &HumanoidBoneMapSystem,
        dt_sec: f32,
    ) {
        self.support_hits.get_mut().clear();
        self.walking_frame = None;
        self.xr_gap = (None, None);
        if self.avatars.is_empty() {
            return;
        }
        // Carried avatars stand on their deck's CollisionContext, which the
        // support index keeps out of its world tree.
        self.decks.clear();
        for &id in self.avatars.keys() {
            if let Some(context) = world
                .get_component_by_id_as::<AvatarControlComponent>(id)
                .and_then(|avatar| avatar.capsule_collidable_id)
                .and_then(|collider| contacts.capsule_context(world, collider))
            {
                self.decks.push((id, context));
            }
        }
        let index = contacts.support_index(world);
        for (&id, instance) in &mut self.avatars {
            instance.posture_floor = None;
            let Some(avatar) = world.get_component_by_id_as::<AvatarControlComponent>(id) else {
                continue;
            };
            instance.sync_binding(world, avatar, maps, emit);
            if instance.sole_offsets != avatar.crouch_sole_offsets {
                instance.walking.reset();
                instance.sole_offsets = avatar.crouch_sole_offsets;
            }
            // Paused legs keep their pose; steps restart from it afterwards.
            if avatar.paused {
                instance.walking.reset();
                continue;
            }
            let mut node = Some(id);
            let mounted = attachments.is_avatar_mounted(id) || avatar.seat.is_some();
            let mut tracking = None;
            let mut xr_tracked = false;
            let mut support_frame = None;
            while let Some(current) = node {
                let parent = world.parent_of(current);
                tracking = if let Some(input) =
                    world.get_component_by_id_as::<InputXRComponent>(current)
                {
                    xr_tracked = input.enabled && input.pose_valid;
                    Some(input.enabled && input.pose_valid)
                } else {
                    world
                        .get_component_by_id_as::<InputComponent>(current)
                        .map(|input| input.enabled)
                };
                if tracking.is_some() {
                    support_frame = parent
                        .and_then(|frame| matrix(world, frame).ok().map(|m| (frame, m[3][1])));
                    break;
                }
                node = parent;
            }
            let vertical_motion = match (instance.support_frame, support_frame) {
                (Some((old, before)), Some((new, after))) if old == new => Some(after - before),
                (None, None) => Some(0.),
                // Cached world-space support belongs to its frame. Switching,
                // losing or acquiring a known frame must reacquire the floor.
                _ => None,
            };
            let previous_floor = vertical_motion.and_then(|motion| {
                instance
                    .feet
                    .as_ref()
                    .and_then(|feet| {
                        feet.iter()
                            .filter_map(|foot| foot.support_height)
                            .min_by(f32::total_cmp)
                    })
                    .map(|height| height + motion)
            });
            instance.support_frame = support_frame;
            // The deck under a carried avatar this frame, and the gait moved
            // with it since last frame.
            let deck = self
                .decks
                .iter()
                .find(|&&(avatar, _)| avatar == id)
                .and_then(|&(_, context)| {
                    let frame = index.context_frame(context)?;
                    Some((context, matrix(world, frame).ok()?))
                });
            if let (Some((was, before)), Some((now, after))) = (instance.deck, deck)
                && was == now
                && let Some(inverse) = mat4_inverse(before)
            {
                instance.walking.ride(mat4_mul(after, inverse));
            }
            instance.deck = deck;
            let walking_config = walking_settings(world, avatar, id);
            let walking_enabled = walking_config.as_ref().is_ok_and(|config| config.enabled);
            let gate = if !avatar.crouch_enabled && !walking_enabled {
                Some(LowerBodyStatus::Disabled)
            } else if mounted {
                Some(LowerBodyStatus::Mounted)
            } else if !tracking.unwrap_or(true) {
                Some(LowerBodyStatus::Pending)
            } else {
                None
            };
            // Only the XR-tracked avatar with collision measures its gap.
            let want_gap = xr_tracked && avatar.collision_enabled && self.xr_gap.0.is_none();
            let mut contact_gap = None;
            let result = match (&mut instance.rig, gate, walking_config) {
                (_, _, Err(status)) => Err(status),
                (_, Some(status), _) => Err(status),
                (Some(rig), None, Ok(config)) => solve_frame(
                    rig,
                    instance.kneeling.then_some(instance.kneel_floor),
                    &mut instance.kneel_gait,
                    &mut instance.walking,
                    &mut instance.airborne,
                    &mut instance.leg_tracking,
                    previous_floor,
                    &mut instance.posture_floor,
                    &mut instance.visual_floor_anchor,
                    world,
                    avatar,
                    &config,
                    id,
                    index,
                    &mut self.traversal,
                    &mut self.candidates,
                    deck,
                    &mut self.deck_candidates,
                    (self.support_target == Some(id)).then_some(&self.support_hits),
                    (self.walking_target == Some(id)).then_some(&mut self.walking_frame),
                    want_gap.then_some(&mut contact_gap),
                    emit,
                    dt_sec,
                ),
                (None, None, _) => Err(instance
                    .bind_error
                    .map(LowerBodyStatus::UnsupportedRig)
                    .unwrap_or_default()),
            };
            // Contact is only measured standing still: mid-stride (a foot
            // swinging, or the body moving across the ground) the planted
            // foot is meant to trail a step behind, a stair down going up.
            // Still on a deck means still on the deck: the stance is taken
            // in its frame, or riding a moving car would count as walking.
            if want_gap {
                let to_deck = instance.deck.and_then(|(_, to_world)| mat4_inverse(to_world));
                let moving = match &result {
                    Ok(feet) => {
                        let mid: [f32; 3] =
                            std::array::from_fn(|i| (feet[0].base_sole[i] + feet[1].base_sole[i]) * 0.5);
                        let mid = to_deck.map_or(mid, |m| {
                            let v = mat4_mul_vec4(m, [mid[0], mid[1], mid[2], 1.0]);
                            [v[0], v[1], v[2]]
                        });
                        let stance = [mid[0], mid[2]];
                        let speed = instance.last_stance.map_or(0.0, |last| {
                            let (dx, dz) = (stance[0] - last[0], stance[1] - last[1]);
                            (dx * dx + dz * dz).sqrt() / dt_sec.max(1e-4)
                        });
                        instance.last_stance = Some(stance);
                        speed > STANDING_SPEED
                            || feet.iter().any(|foot| foot.phase == FootPhase::Swing)
                    }
                    Err(_) => {
                        instance.last_stance = None;
                        true
                    }
                };
                if moving {
                    contact_gap = None;
                }
            }
            // Named even without a gap (no collision, say), for diagnostics.
            if xr_tracked && self.xr_gap.0.is_none() {
                self.xr_gap = (Some(id), contact_gap);
            }
            instance.status = match result {
                Ok(feet) => {
                    instance.leg_blocked = None;
                    let status = if feet.iter().all(|f| f.support.is_none()) {
                        LowerBodyStatus::NoSupport
                    } else if feet
                        .iter()
                        .any(|f| f.residual > 0.01 || f.target_error > 0.01)
                    {
                        LowerBodyStatus::Limited
                    } else {
                        LowerBodyStatus::Ready
                    };
                    instance.feet = Some(feet);
                    status
                }
                Err(status) => {
                    if instance.leg_tracking.pose.is_some() && instance.leg_blocked != Some(status) {
                        instance.leg_blocked = Some(status);
                        eprintln!("[LowerBodyIK] webcam legs requested but leg IK is {status:?}");
                    }
                    if let Some(rig) = &mut instance.rig {
                        if avatar.solved_posture == super::super::BodyMode::Seated {
                            rig.sit(emit);
                        } else {
                            rig.restore(world, emit);
                        }
                    }
                    instance.walking.reset();
                    instance.airborne.reset();
                    instance.leg_tracking.reset();
                    instance.feet = None;
                    status
                }
            };
        }
    }
}
impl LowerBodyInstance {
    fn sync_binding(
        &mut self,
        world: &World,
        avatar: &AvatarControlComponent,
        maps: &HumanoidBoneMapSystem,
        emit: &mut dyn SignalEmitter,
    ) {
        let Some(root) = avatar.model_root_id else {
            return;
        };
        let Some(report) = avatar.humanoid_map_gltf.and_then(|id| maps.report(id)) else {
            return;
        };
        let key = (root, report.generation);
        if self.binding_key == Some(key) {
            return;
        }
        self.binding_key = Some(key);
        if let Some(rig) = &mut self.rig {
            if rig.root == root && rig.matches_map(report) {
                rig.generation = report.generation;
                return;
            }
            rig.restore(world, emit);
        }
        self.rig = None;
        self.feet = None;
        self.support_frame = None;
        self.walking.reset();
        self.airborne.reset();
        match LowerBodyRig::bind(world, root, report) {
            Ok(rig) => {
                self.rig = Some(rig);
                self.bind_error = None;
            }
            Err(reason) => self.bind_error = Some(reason),
        }
    }
}

fn walking_settings(
    world: &World,
    avatar: &AvatarControlComponent,
    id: ComponentId,
) -> Result<WalkingIkComponent, LowerBodyStatus> {
    let mut children = world
        .children_of(id)
        .iter()
        .filter_map(|&child| world.get_component_by_id_as::<WalkingIkComponent>(child));
    let mut config = children
        .next()
        .copied()
        .unwrap_or_else(|| WalkingIkComponent::from_avatar(avatar));
    if children.next().is_some() {
        return Err(LowerBodyStatus::UnsupportedRig(
            "multiple WalkingIK components on one AVC",
        ));
    }
    // The existing AVC opt-out remains a master switch for existing scenes.
    config.enabled &= avatar.walking_enabled;
    Ok(config)
}

fn solve_frame(
    rig: &mut LowerBodyRig,
    kneeling: Option<Option<f32>>,
    kneel_gait: &mut super::kneel::KneelGait,
    walking: &mut WalkingState,
    airborne: &mut super::airborne::AirborneState,
    leg_tracking: &mut LegTracking,
    previous_floor: Option<f32>,
    posture_floor: &mut Option<Support>,
    visual_floor_anchor: &mut VisualFloorAnchor,
    world: &World,
    avatar: &AvatarControlComponent,
    walking_config: &WalkingIkComponent,
    id: ComponentId,
    index: &CollidableBvh,
    stack: &mut Vec<usize>,
    candidates: &mut Vec<usize>,
    deck: Option<(ComponentId, TransformMatrix)>,
    deck_candidates: &mut Vec<usize>,
    support_trace: Option<&RefCell<Vec<SupportSurface>>>,
    walking_frame: Option<&mut Option<WalkingFrame>>,
    contact_gap: Option<&mut Option<f32>>,
    emit: &mut dyn SignalEmitter,
    dt_sec: f32,
) -> Result<[FootState; 2], LowerBodyStatus> {
    use LowerBodyStatus::UnsupportedRig;
    if avatar.model_root_id != Some(rig.root)
        || avatar.humanoid_map_generation != rig.generation
        || rig
            .ancestors
            .iter()
            .any(|&(node, parent)| world.parent_of(node) != parent)
    {
        return Err(UnsupportedRig("leg binding changed"));
    }
    let offsets = avatar
        .crouch_sole_offsets
        .ok_or(LowerBodyStatus::NeedsSoleCalibration)?;
    if !avatar.crouch_knee_limit.is_finite()
        || !(0.0..std::f32::consts::PI).contains(&avatar.crouch_knee_limit)
        || !avatar.crouch_support_margin.is_finite()
        || avatar.crouch_support_margin <= 0.0
        || !offsets
            .iter()
            .flatten()
            .chain(avatar.crouch_knee_pole.iter())
            .all(|v| v.is_finite())
        || vec3_len(avatar.crouch_knee_pole) < 1e-5
        || !vec3_len(avatar.crouch_knee_pole).is_finite()
    {
        return Err(UnsupportedRig("invalid crouch calibration"));
    }
    if walking_config.enabled && walking_config.validate().is_err() {
        return Err(UnsupportedRig("invalid walking configuration"));
    }
    let body = uniform(matrix(world, rig.root).map_err(UnsupportedRig)?).map_err(UnsupportedRig)?;
    let pole = quat_rotate_vec3(body.rotation_quat_xyzw, avatar.crouch_knee_pole);
    let mut bases = [[[0.0; 4]; 4]; 2];
    let mut soles = [[0.0; 3]; 2];
    let mut rotations = [[0.0, 0.0, 0.0, 1.0]; 2];
    for (i, leg) in rig.legs.iter().enumerate() {
        let upper = mat4_mul(
            matrix(world, leg.parent).map_err(UnsupportedRig)?,
            leg.rest[0]
                .to_matrix()
                .map_err(|_| UnsupportedRig("invalid leg rest"))?,
        );
        uniform(upper).map_err(UnsupportedRig)?;
        bases[i] = upper;
        let foot = mat4_mul(
            mat4_mul(upper, leg.rest[1].to_matrix().unwrap()),
            leg.rest[2].to_matrix().unwrap(),
        );
        rotations[i] = uniform(foot).map_err(UnsupportedRig)?.rotation_quat_xyzw;
        soles[i] = point(foot, offsets[i]);
        if !soles[i].into_iter().all(f32::is_finite) {
            return Err(UnsupportedRig("nonfinite sole landmark"));
        }
    }
    let padding = if walking_config.enabled {
        walking_config.stride * walking_config.step_scale * 3.0 * body.scale[0]
    } else {
        0.0
    };
    // Walking looks for footholds a stair's rise above and below.
    let vertical_padding = if walking_config.enabled {
        super::walking::STAIR_RISE * body.scale[0]
    } else {
        0.0
    };
    let flying = crate::engine::ecs::system::input_xr_flying::is_flying(world, id);
    let kneeling = kneeling.filter(|_| !flying);
    let visual_floor_origin = if kneeling.is_some() && !avatar.collision_enabled {
        visual_floor_anchor.position(world, id, avatar.movement_target.as_ref())
    } else {
        None
    };
    let ground = SupportQuery::new(
        world,
        index,
        avatar,
        id,
        soles,
        previous_floor,
        kneeling.is_some(),
        visual_floor_origin,
        body.scale[0],
        padding,
        vertical_padding,
        stack,
        candidates,
        deck,
        deck_candidates,
        support_trace,
    )?;
    let mut frame = walking_frame.map(|slot| slot.insert(WalkingFrame::new(body, soles)));
    if let Some(kneel_floor) = kneeling {
        if let Some(frame) = &mut frame {
            frame.trace.reason = "kneeling";
        }
        walking.reset();
        leg_tracking.reset();
        let independent_floor_reference = avatar.collision_enabled || visual_floor_origin.is_some();
        let feet = super::kneel::solve(
            rig,
            kneel_gait,
            bases,
            &ground,
            previous_floor.or(kneel_floor),
            independent_floor_reference,
            body.rotation_quat_xyzw,
            avatar.crouch_knee_limit,
            dt_sec,
            emit,
        );
        if independent_floor_reference
            && !feet
                .as_ref()
                .is_ok_and(|feet| feet.iter().any(|foot| foot.support.is_some()))
        {
            *posture_floor = ground.at(ground.center());
        }
        // Kneeling contacts are the knees: how far the lower one's surface
        // is above the floor under it (negative: below it).
        if let (Some(gap), Ok(feet)) = (contact_gap, &feet) {
            *gap = feet
                .iter()
                .filter_map(|foot| {
                    let floor = foot.support_height?;
                    Some(foot.knee[1] - KNEE_RADIUS * body.scale[0] - floor)
                })
                .min_by(f32::total_cmp);
        }
        return feet;
    }
    // Walking finds rest footholds a little further below the body than the
    // crouch margin: on stairs a round capsule rides above the steps.
    let rest_gap = super::walking::SLOPE_GAP * body.scale[0];
    let rest = std::array::from_fn::<_, 2, _>(|i| {
        let support = if flying {
            None
        } else if walking_config.enabled {
            ground.at_within(soles[i], rest_gap)
        } else {
            ground.at(soles[i])
        };
        crouch::evaluate(
            FootGoal {
                sole: soles[i],
                rotation: rotations[i],
            },
            support,
            avatar.crouch_enabled,
        )
    });
    let supported = rest.iter().any(|r| r.support.is_some());
    airborne.advance(ground.center(), supported, body.scale[0], dt_sec);
    // Webcam legs replace the gait while tracked (and while fading out).
    let tracked = leg_tracking.advance(
        &AvatarLegs {
            hips: bases.map(|b| [b[3][0], b[3][1], b[3][2]]),
            soles,
            rotations,
            floors: rest.map(|r| r.support.map(|s| s.height)),
        },
        dt_sec,
    );
    let gait = if walking_config.enabled && !flying && tracked.is_none() {
        walking.advance(
            rest,
            ground.center(),
            body.scale[0],
            walking_config,
            dt_sec,
            &ground,
            frame.as_mut().map(|frame| &mut frame.trace),
        )
    } else {
        if let Some(frame) = &mut frame {
            frame.trace.reason = if flying {
                "flying"
            } else if tracked.is_some() {
                "webcam tracked"
            } else {
                "walking disabled"
            };
        }
        walking.reset();
        None
    };
    let mut goals = std::array::from_fn::<_, 2, _>(|i| {
        let goal = gait.map(|g| g[i].foot).unwrap_or_else(|| {
            if walking_config.enabled && !supported {
                airborne.goal(rest[i].foot, body.scale[0])
            } else {
                rest[i].foot
            }
        });
        match tracked {
            Some((weight, legs)) => tracked::blend(goal, legs[i].goal, weight),
            None => goal,
        }
    });
    // Tracked knees bend where the webcam's do once mostly faded in.
    let mostly_tracked = tracked.filter(|&(weight, _)| weight >= 0.5);
    let poles = std::array::from_fn::<_, 2, _>(|i| {
        mostly_tracked
            .and_then(|(_, legs)| legs[i].pole)
            .unwrap_or(pole)
    });
    let mut supports = std::array::from_fn::<_, 2, _>(|i| {
        gait.map(|g| Some(g[i].support)).unwrap_or(rest[i].support)
    });
    let mut results = [None, None];
    // Validate and prepare both outputs before emitting either leg's pose.
    for i in 0..2 {
        let goal = goals[i];
        if gait.is_some() || vec3_len(vec3_sub(goal.sole, soles[i])) > 0.0001 * body.scale[0] {
            results[i] = Some(
                solve_leg(
                    &rig.legs[i],
                    bases[i],
                    offsets[i],
                    goal,
                    poles[i],
                    avatar.crouch_knee_limit,
                )
                .map_err(UnsupportedRig)?,
            );
        }
    }
    if avatar.collision_response == CollisionResponse::ReadOnly
        && let Some(gait) = gait
    {
        let max_gap = 0.015 * body.scale[0];
        let planted = (0..2).filter(|&i| gait[i].phase == FootPhase::Planted);
        let gap = |i: usize| results[i].as_ref().unwrap().sole[1] - gait[i].support.height;
        // Read-only rigs follow an externally moved root. Keep their
        // established contacts while any stance foot reaches the floor.
        if planted.clone().all(|i| gap(i) > max_gap) {
            let closest = planted
                .filter_map(|i| {
                    let sole = results[i].as_ref()?.reachable_sole?;
                    Some((i, sole))
                })
                .min_by(|&(a, p), &(b, q)| {
                    vec3_len(vec3_sub(p, goals[a].sole))
                        .total_cmp(&vec3_len(vec3_sub(q, goals[b].sole)))
                });
            if let Some((i, sole)) = closest {
                let goal = FootGoal { sole, ..goals[i] };
                if let Some(support) = walking.recover_contact(i, goal, &ground, body.scale[0]) {
                    goals[i] = goal;
                    supports[i] = Some(support);
                    results[i] = Some(
                        solve_leg(
                            &rig.legs[i],
                            bases[i],
                            offsets[i],
                            goal,
                            poles[i],
                            avatar.crouch_knee_limit,
                        )
                        .map_err(UnsupportedRig)?,
                    );
                }
            }
        }
    }
    if let Some(frame) = frame {
        walking.complete_trace(&mut frame.trace);
    }
    let states = std::array::from_fn(|i| {
        let leg = &mut rig.legs[i];
        let support = supports[i];
        let penetration = rest[i].penetration;
        let solution = results[i].take();
        let (solved_sole, flexion, knee) = if let Some(solution) = solution {
            for (joint, local) in leg.joints.into_iter().zip(solution.local) {
                emit_pose(emit, joint, local);
            }
            leg.active = true;
            (solution.sole, solution.flexion, solution.knee)
        } else {
            // Supported standing legs also own their base pose; animation
            // must not move the real soles away from the predicted rest FK.
            if leg.active || support.is_some() {
                for (joint, rest) in leg.joints.into_iter().zip(leg.rest) {
                    emit_pose(emit, joint, rest);
                }
            }
            leg.active = support.is_some();
            let knee = mat4_mul(bases[i], leg.rest[1].to_matrix().unwrap());
            (
                soles[i],
                leg.rest_flexion,
                [knee[3][0], knee[3][1], knee[3][2]],
            )
        };
        FootState {
            support: support.map(|s| s.zone),
            support_height: support.map(|s| s.height),
            support_probe: support.map(|s| s.probe),
            base_sole: soles[i],
            solved_sole,
            penetration,
            knee_flexion: flexion,
            knee,
            target_sole: goals[i].sole,
            target_rotation: goals[i].rotation,
            target_error: vec3_len(vec3_sub(goals[i].sole, solved_sole)),
            phase: mostly_tracked
                .map(|(_, legs)| {
                    if legs[i].planted {
                        FootPhase::Planted
                    } else {
                        FootPhase::Swing
                    }
                })
                .or(gait.map(|g| g[i].phase))
                .unwrap_or(if !supported && walking_config.enabled {
                    FootPhase::Airborne
                } else {
                    FootPhase::Rest
                }),
            residual: support
                .map(|s| (s.height - solved_sole[1]).max(0.0))
                .unwrap_or(0.0),
        }
    });
    // Upright contacts are the standing feet: after the legs have reached
    // for the support under them (found round the capsule's bottom), how
    // far the lower sole still floats above it, or sinks below it where the
    // knees can't bend any further. Swinging and airborne feet don't count.
    if let Some(gap) = contact_gap
        && !flying
    {
        *gap = states
            .iter()
            .filter(|foot: &&FootState| matches!(foot.phase, FootPhase::Rest | FootPhase::Planted))
            .filter_map(|foot| Some(foot.solved_sole[1] - foot.support_height?))
            .min_by(f32::total_cmp);
    }
    Ok(states)
}
