//! HandPoseDriverSimulationSystem: moves untracked avatar hand targets
//! (docs/task/hand-pose-driver-simulation.md).
//!
//! Each AVC arm bound through an explicit hand target has a `HandProxy`.
//! While the proxy's source (an XRHand) is tracked, its target stays on the
//! source's tracked transform and the arm follows tracking; the system only
//! notes when the solved hand can't keep up (the controller out of the
//! arm's reach), for controller ghosts. While the source isn't tracked (a
//! desktop player, an NPC), the system owns the target: the arm keeps its
//! animated pose at rest (IK weight 0) and reaches toward what the proxy's
//! pointer holds, or toward a grabbable thing it points at nearby, easing
//! in and out.
//!
//! Holding (desktop): while the pointer holds something, the simulated hand
//! holds it out along the pointer's ray at a hold distance from the
//! shoulder, which the mouse wheel changes (eased), and the pointer is lent
//! the avatar's grip frame under the solved hand, so a `Grabbable.to_hand`
//! item goes into the hand as with a tracked controller.
//!
//! Peers: while a simulated hand reaches or holds, `HandProxy.simulated_pose()`
//! is its target as a tracked hand's pose, so scenes send it on the channels
//! tracked hands use, marked valid (peer_players.mms). The peer's copy has
//! `ease_tracking`, so its arm eases in and out as validity changes.
//!
//! Runs after the body and head are placed (shoulders are current) and
//! before arm IK reads the targets. Per frame: vector math for the arms of
//! the avatars AVC runs, on ids retained at bind; pointer hits arrive as
//! RayIntersected events.
use crate::engine::ecs::component::{
    ControllerXRComponent, GrabbableComponent, HandProxyComponent, PointerComponent,
    QueryRootMode, resolve_component_ref,
};
use crate::engine::ecs::system::{
    AvatarControlSystem, GrabbableSystem, PointerSystem, RayCastSystem, TransformSystem,
};
use crate::engine::user_input::InputState;
use crate::engine::ecs::{
    ComponentId, EventSignal, IntentValue, RxWorld, SignalEmitter, SignalKind, World,
};
use crate::engine::transform::TransformTrs;
use crate::utils::math::{
    mat_to_quat, mat4_inverse, mat4_mul, vec3_add, vec3_cross, vec3_len, vec3_normalize,
    vec3_scale, vec3_sub,
};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// How far the solved hand may sit from its tracked source before it counts
/// as separated (world metres).
const SEPARATION: f32 = 0.06;
/// A pointer's last hit counts as aimed for this long after it arrives.
const AIM_HOLD_SECONDS: f32 = 0.6;
/// Point at grabbable things within this many arm lengths of the shoulder.
const POINT_RANGE_REACHES: f32 = 2.5;
/// How much of the arm's length a reach uses (a straight arm looks locked).
const REACH_FRACTION: f32 = 0.9;
/// Easing rate toward reaching or rest (per second).
const BLEND_RATE: f32 = 8.0;
/// A held item starts this fraction of the arm's length from the shoulder;
/// the wheel moves it between the near and far fractions.
const HOLD_FRACTION: f32 = 0.7;
const HOLD_NEAR: f32 = 0.3;
const HOLD_FAR: f32 = 0.95;
/// Metres per wheel line (coarse; the distance eases toward it).
const WHEEL_STEP: f32 = 0.04;
/// Easing rate of the hold distance (per second).
const HOLD_EASE: f32 = 10.0;
/// Hand turn per pixel of mouse look while Ctrl gives the mouse to a hand
/// (the view's own rate), and its limits off the ray.
const HAND_TURN_PER_PX: f32 = 0.003;
const HAND_TURN_YAW: f32 = 1.4;
const HAND_TURN_PITCH: f32 = 1.2;
/// The AVC-made grip frame under a solved hand bone.
const GRIP_FRAME: &str = "avatar_hand_grip_attachment";

#[derive(Debug, Default)]
pub struct HandPoseDriverSimulationSystem {
    handlers_installed: bool,
    /// Hits reported since the last tick, by raycaster.
    pending_hits: Arc<Mutex<HashMap<ComponentId, ([f32; 3], ComponentId)>>>,
    /// The last hit per raycaster: point, renderable, and when (clock).
    hits: HashMap<ComponentId, ([f32; 3], ComponentId, f32)>,
    clock: f32,
}

impl HandPoseDriverSimulationSystem {
    pub fn install_handlers(&mut self, rx: &mut RxWorld) {
        if self.handlers_installed {
            return;
        }
        let pending = self.pending_hits.clone();
        rx.add_global_handler_closure(SignalKind::RayIntersected, move |_world, _emit, env| {
            let Some(EventSignal::RayIntersected {
                raycaster,
                renderable,
                t,
                origin,
                dir,
                ..
            }) = env.event.as_ref()
            else {
                return;
            };
            if let Ok(mut pending) = pending.lock() {
                pending.insert(*raycaster, (vec3_add(*origin, vec3_scale(*dir, *t)), *renderable));
            }
        });
        self.handlers_installed = true;
    }

    pub fn tick(
        &mut self,
        world: &mut World,
        emit: &mut dyn SignalEmitter,
        avatars: &AvatarControlSystem,
        pointers: &PointerSystem,
        grabs: &GrabbableSystem,
        rays: &RayCastSystem,
        input: &InputState,
        dt_sec: f32,
    ) {
        if !dt_sec.is_finite() || dt_sec <= 0.0 {
            return;
        }
        self.clock += dt_sec;
        if let Ok(mut pending) = self.pending_hits.lock() {
            for (raycaster, (point, renderable)) in pending.drain() {
                self.hits.insert(raycaster, (point, renderable, self.clock));
            }
        }
        let proxies: Vec<ComponentId> = avatars
            .avatars()
            .filter_map(|avatar| {
                world.get_component_by_id_as::<crate::engine::ecs::component::AvatarControlComponent>(
                    avatar,
                )
            })
            .flat_map(|avatar| avatar.hand_proxy_ids)
            .flatten()
            .collect();
        let mouse = HandMouse {
            wheel: input.wheel_delta.1,
            look: input.hand_look(),
        };
        for proxy in proxies {
            self.drive(world, emit, proxy, pointers, grabs, rays, mouse, dt_sec);
        }
    }

    fn drive(
        &self,
        world: &mut World,
        emit: &mut dyn SignalEmitter,
        proxy_id: ComponentId,
        pointers: &PointerSystem,
        grabs: &GrabbableSystem,
        rays: &RayCastSystem,
        mouse: HandMouse,
        dt_sec: f32,
    ) {
        let Some(mut proxy) = world
            .get_component_by_id_as::<HandProxyComponent>(proxy_id)
            .cloned()
        else {
            return;
        };
        let Some(arm) = proxy.arm else {
            return;
        };
        let (Some(target), Some(tracked)) = (
            world.parent_of(proxy_id),
            world.parent_of(proxy_id).and_then(|target| world.parent_of(target)),
        ) else {
            return;
        };
        let tracked_valid = world
            .get_component_by_id_as::<ControllerXRComponent>(arm.controller)
            .is_some_and(|controller| controller.enabled && controller.pose_valid);

        if tracked_valid {
            // Pass-through: hand the target back to tracking.
            if proxy.simulating {
                set_local(emit, target, [0.0; 3], [0.0, 0.0, 0.0, 1.0]);
                proxy.simulating = false;
                proxy.reaching = false;
                if !proxy.ease_tracking {
                    proxy.weight = 0.0;
                }
                proxy.aim = None;
            }
            if proxy.ease_tracking {
                proxy.weight += (1.0 - proxy.weight) * (BLEND_RATE * dt_sec).min(1.0);
                if proxy.weight > 0.999 {
                    proxy.weight = 1.0;
                }
            }
            let separated = match (
                TransformSystem::world_position(world, arm.hand),
                TransformSystem::world_position(world, tracked),
            ) {
                (Some(hand), Some(source)) => vec3_len(vec3_sub(hand, source)) > SEPARATION,
                _ => false,
            };
            if separated != proxy.separated {
                proxy.separated = separated;
                let label = world.component_label(target).unwrap_or("hand_target");
                let name = if separated {
                    format!("HandProxySeparated:{label}")
                } else {
                    format!("HandProxyJoined:{label}")
                };
                emit.push_event(
                    target,
                    EventSignal::DataEvent {
                        name,
                        payload: None,
                    },
                );
            }
            store(world, proxy_id, proxy);
            return;
        }

        // Simulated: the arm reaches toward what the pointer holds or points at.
        proxy.simulating = true;
        proxy.separated = false;
        let shoulder = TransformSystem::world_position(world, arm.upper_arm);
        if let Some(pointer) = resolve_pointer(world, &mut proxy) {
            lend_grip(world, pointer, arm.hand);
            if let (Some(_), Some(shoulder)) = (grabs.held_by(pointer), shoulder) {
                // Holding: out along the pointer's ray at the hold distance.
                let near = arm.reach * HOLD_NEAR;
                let far = arm.reach * HOLD_FAR;
                if proxy.hold_target <= 0.0 {
                    proxy.hold_target = arm.reach * HOLD_FRACTION;
                    proxy.hold_distance = proxy.hold_target;
                }
                proxy.hold_target = (proxy.hold_target + mouse.wheel * WHEEL_STEP).clamp(near, far);
                let side = usize::from(proxy.hand == crate::engine::ecs::component::ControllerHand::Right);
                if let Some((hand, (dx, dy))) = mouse.look
                    && hand == side
                {
                    proxy.hold_turn[0] =
                        (proxy.hold_turn[0] - dx * HAND_TURN_PER_PX).clamp(-HAND_TURN_YAW, HAND_TURN_YAW);
                    proxy.hold_turn[1] = (proxy.hold_turn[1] - dy * HAND_TURN_PER_PX)
                        .clamp(-HAND_TURN_PITCH, HAND_TURN_PITCH);
                }
                proxy.reaching = true;
                proxy.hold_distance += (proxy.hold_target - proxy.hold_distance)
                    * (HOLD_EASE * dt_sec).min(1.0);
                proxy.weight += (1.0 - proxy.weight) * (BLEND_RATE * dt_sec).min(1.0);
                if let Some(direction) = pointer_direction(world, pointers, rays, pointer) {
                    let direction = turned(direction, proxy.hold_turn);
                    let hand = vec3_add(shoulder, vec3_scale(direction, proxy.hold_distance));
                    proxy.aim = Some(hand);
                    if let Some(local) = local_pose(world, tracked, hand, direction) {
                        set_local(emit, target, local.translation, local.rotation_quat_xyzw);
                    }
                }
                store(world, proxy_id, proxy);
                return;
            }
        }
        // The next hold starts at the default distance, along the ray.
        proxy.hold_target = 0.0;
        proxy.hold_turn = [0.0; 2];
        let aim = shoulder.and_then(|shoulder| self.aim(world, &mut proxy, arm.reach, shoulder, pointers, grabs));
        if aim.is_some() {
            proxy.aim = aim;
        }
        proxy.reaching = aim.is_some();
        let goal = if proxy.reaching { 1.0 } else { 0.0 };
        proxy.weight += (goal - proxy.weight) * (BLEND_RATE * dt_sec).min(1.0);
        if proxy.weight < 0.001 {
            proxy.weight = 0.0;
        }
        if let (Some(shoulder), Some(point), true) = (shoulder, proxy.aim, proxy.weight > 0.0) {
            let offset = vec3_sub(point, shoulder);
            let distance = vec3_len(offset);
            if distance > 1e-4 {
                let direction = vec3_scale(offset, 1.0 / distance);
                let hand = vec3_add(
                    shoulder,
                    vec3_scale(direction, distance.min(arm.reach * REACH_FRACTION)),
                );
                if let Some(local) = local_pose(world, tracked, hand, direction) {
                    set_local(emit, target, local.translation, local.rotation_quat_xyzw);
                }
            }
        }
        store(world, proxy_id, proxy);
    }

    /// Where the hand should go: what the pointer holds, else a grabbable
    /// thing it was aimed at a moment ago within range of the shoulder.
    fn aim(
        &self,
        world: &World,
        proxy: &mut HandProxyComponent,
        reach: f32,
        shoulder: [f32; 3],
        pointers: &PointerSystem,
        grabs: &GrabbableSystem,
    ) -> Option<[f32; 3]> {
        let pointer = resolve_pointer(world, proxy)?;
        if let Some(held) = grabs.held_by(pointer) {
            return TransformSystem::world_position(world, held);
        }
        let raycaster = pointers.raycast_for_pointer(pointer)?;
        let &(point, renderable, when) = self.hits.get(&raycaster)?;
        if self.clock - when > AIM_HOLD_SECONDS
            || vec3_len(vec3_sub(point, shoulder)) > reach * POINT_RANGE_REACHES
            || !grabbable(world, renderable)
        {
            return None;
        }
        Some(point)
    }
}

/// The proxy's pointer, resolved again only when the world's queries change.
fn resolve_pointer(world: &World, proxy: &mut HandProxyComponent) -> Option<ComponentId> {
    let reference = proxy.pointer.clone()?;
    let revision = world.query_revision();
    if let Some((at, resolved)) = proxy.resolved_pointer
        && at == revision
    {
        return resolved;
    }
    let resolved = resolve_component_ref(world, &reference, None, QueryRootMode::WorldRoot);
    proxy.resolved_pointer = Some((revision, resolved));
    resolved
}

/// This frame's mouse for the hands: wheel lines, and the hand Ctrl gives
/// mouse look to (0 left, 1 right) with its delta.
#[derive(Debug, Clone, Copy)]
struct HandMouse {
    wheel: f32,
    look: Option<(usize, (f32, f32))>,
}

/// `direction` turned by yaw about world up, then pitch about its right.
fn turned(direction: [f32; 3], turn: [f32; 2]) -> [f32; 3] {
    if turn == [0.0; 2] {
        return direction;
    }
    let (sy, cy) = turn[0].sin_cos();
    let yawed = vec3_normalize([
        direction[0] * cy + direction[2] * sy,
        direction[1],
        -direction[0] * sy + direction[2] * cy,
    ]);
    let right = vec3_cross(yawed, [0.0, 1.0, 0.0]);
    if vec3_len(right) < 1e-4 {
        return yawed;
    }
    let right = vec3_normalize(right);
    // Rodrigues about `right` (perpendicular to `yawed`).
    let (sp, cp) = turn[1].sin_cos();
    let up = vec3_cross(right, yawed);
    vec3_normalize(vec3_add(vec3_scale(yawed, cp), vec3_scale(up, sp)))
}

/// Lend the pointer the grip frame AVC keeps under the solved hand, so a
/// `Grabbable.to_hand` grab attaches there (written only when it changes).
fn lend_grip(world: &mut World, pointer: ComponentId, hand: ComponentId) {
    let grip = world
        .children_of(hand)
        .iter()
        .copied()
        .find(|&id| world.component_label(id) == Some(GRIP_FRAME));
    let Some(grip) = grip else {
        return;
    };
    if let Some(config) = world.get_component_by_id_as_mut::<PointerComponent>(pointer)
        && config.avatar_grab_attachment != Some(grip)
    {
        config.avatar_grab_attachment = Some(grip);
    }
}

/// The pointer's ray direction this frame, else its frame's forward (-Z).
fn pointer_direction(
    world: &World,
    pointers: &PointerSystem,
    rays: &RayCastSystem,
    pointer: ComponentId,
) -> Option<[f32; 3]> {
    if let Some(ray) = pointers
        .raycast_for_pointer(pointer)
        .and_then(|raycaster| rays.current_ray(raycaster))
    {
        return Some(vec3_normalize(ray.direction_world));
    }
    let model = TransformSystem::world_model(world, pointer)?;
    let forward = vec3_normalize([-model[2][0], -model[2][1], -model[2][2]]);
    forward.iter().all(|v| v.is_finite()).then_some(forward)
}

/// Whether a hit renderable belongs to something that can be grabbed (an
/// enabled Grabbable on it or a few levels up).
fn grabbable(world: &World, renderable: ComponentId) -> bool {
    let mut node = Some(renderable);
    for _ in 0..6 {
        let Some(id) = node else {
            return false;
        };
        if world
            .children_of(id)
            .iter()
            .any(|&child| {
                world
                    .get_component_by_id_as::<GrabbableComponent>(child)
                    .is_some_and(|grab| grab.enabled)
            })
        {
            return true;
        }
        node = world.parent_of(id);
    }
    false
}

/// The target's local pose under `parent` for a hand at `position` pointing
/// along `direction` (-Z forward, +Y toward world up), as a tracked
/// controller's pose would be.
fn local_pose(
    world: &World,
    parent: ComponentId,
    position: [f32; 3],
    direction: [f32; 3],
) -> Option<TransformTrs> {
    let back = vec3_scale(direction, -1.0);
    let mut right = vec3_cross([0.0, 1.0, 0.0], back);
    if vec3_len(right) < 1e-4 {
        right = [1.0, 0.0, 0.0];
    }
    let right = vec3_normalize(right);
    let up = vec3_normalize(vec3_cross(back, right));
    let world_pose = [
        [right[0], right[1], right[2], 0.0],
        [up[0], up[1], up[2], 0.0],
        [back[0], back[1], back[2], 0.0],
        [position[0], position[1], position[2], 1.0],
    ];
    let parent_world = TransformSystem::world_model(world, parent)?;
    let local = mat4_mul(mat4_inverse(parent_world)?, world_pose);
    let mut trs = TransformTrs::from_matrix(local).ok()?;
    // Keep the target's scale at one whatever the parent's.
    trs.rotation_quat_xyzw = mat_to_quat(local);
    trs.scale = [1.0; 3];
    Some(trs)
}

fn set_local(emit: &mut dyn SignalEmitter, target: ComponentId, translation: [f32; 3], rotation: [f32; 4]) {
    emit.push_intent_now(
        target,
        IntentValue::UpdateTransform {
            component_id: target,
            translation,
            rotation_quat_xyzw: rotation,
            scale: [1.0; 3],
        },
    );
}

fn store(world: &mut World, id: ComponentId, proxy: HandProxyComponent) {
    if let Some(component) = world.get_component_by_id_as_mut::<HandProxyComponent>(id) {
        *component = proxy;
    }
}

#[cfg(test)]
#[path = "hand_pose_driver_simulation_tests.rs"]
mod tests;
