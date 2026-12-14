import { mitten_right_wrist_basis } from "../../poses/bisket/pistol_grip.mms"
import { rotate, noise } from "./util.mms"

let AIM_TURN_SECONDS = 0.6
let SHOT_HALF_WIDTH = 0.35
// A solid this close in front of the player's chest is the player's own
// body or hitbox, not cover.
export let COVER_MARGIN = 0.6
// The NPC's right hand, in head-target space: it pivots on the shoulder,
// a little short of full reach so the elbow bends down, and yaws a quarter
// turn so the palm faces left around the pistol grip.
export let SHOULDER = [0.18, -0.24, -0.05]
let HAND_REACH = 0.40
let HAND_DROP = 0.05
let HAND_YAW = Math.pi / 2.0
// Combat aiming (antagonist): an underdamped spring on yaw and pitch, so a
// quick turn overshoots or stops short before it settles, toward a target
// offset by a small error re-rolled every AIM_ERROR_SECONDS. Shots fire on
// their own schedule, so aim still in motion misses.
let AIM_FREQUENCY = 14.0
// Below 1 overshoots: about 25% at 0.4, first peak in about a quarter second.
let AIM_DAMPING = 0.4
// 20% tighter than the first 0.05 / 0.03.
let AIM_ERROR_YAW = 0.04
let AIM_ERROR_PITCH = 0.024
let AIM_ERROR_SECONDS = 0.5
// Unseen (set_presented(false)), the aim keeps running but the body and arm
// are only moved once it has turned this far (radians) from where they were
// last put, and hair and cloth rest.
let HIDDEN_STEP = 0.1

// Turning, the right arm and aiming, on npc_mitten's shared context c:
// c.face(yaw), c.aim_hand(pitch), c.frame_yaw(), c.shoulder_world(),
// c.aim_at_player(max_step, dt), c.shot_lands(pose) and c.set_presented(on);
// c.wrist_basis is Mitten's right wrist basis (or null).
//
// set_presented(false), for an NPC nobody can see: the aim spring and its
// error carry on (it's no better a shot unseen), but the head target and
// the hand only move in HIDDEN_STEP steps, secondary motion pauses, and
// shot checks use the shoulder and the aim angles instead of the muzzle
// (which lags). set_presented(true) catches the body and arm up at once.
export fn npc_aim(c) {
    let options = c.options
    let npc = c.npc
    let state = c.state
    let look = { presented = true yaw = null pitch = null }

    // Turning: the head target carries the whole rig (body, both arms and
    // the pistol). One update_transform per aim; the Transition tweens it.
    let turn = Transition { duration_beats(AIM_TURN_SECONDS * 2.0) ease_in_out_sine() replace_same_target() }
    if !options["combat"] { npc.head.attach(turn) }
    fn face(yaw) {
        // Take the short way round from the current heading.
        if yaw - state.yaw > Math.pi { yaw = yaw - 2.0 * Math.pi }
        if state.yaw - yaw > Math.pi { yaw = yaw + 2.0 * Math.pi }
        state.yaw = yaw
        if !look.presented && look.yaw != null && Math.abs(yaw - look.yaw) < HIDDEN_STEP { return }
        look.yaw = yaw
        npc.head.update_transform(npc.head.trs().translation, [0.0, yaw, 0.0], [1.0, 1.0, 1.0])
    }
    face(options.yaw)
    // Up/down aim: the right hand swings on the shoulder by `pitch` (positive
    // is up) and tilts with it, tweened like the turn.
    let raise = Transition { duration_beats(AIM_TURN_SECONDS * 2.0) ease_in_out_sine() replace_same_target() }
    if !options["combat"] { npc.right.attach(raise) }
    let wrist_basis = null
    if options.avatar == "mitten" { wrist_basis = mitten_right_wrist_basis() }
    fn aim_hand(pitch) {
        state.pitch = pitch
        if !look.presented && look.pitch != null && Math.abs(pitch - look.pitch) < HIDDEN_STEP { return }
        look.pitch = pitch
        let translation = [
            SHOULDER[0],
            SHOULDER[1] + Math.sin(pitch) * HAND_REACH - HAND_DROP,
            SHOULDER[2] - Math.cos(pitch) * HAND_REACH,
        ]
        let sa = Math.sin(pitch / 2.0)
        let ca = Math.cos(pitch / 2.0)
        let sb = Math.sin(HAND_YAW / 2.0)
        let cb = Math.cos(HAND_YAW / 2.0)
        let rotation = [sa * cb, ca * sb, sa * sb, ca * cb]
        if wrist_basis {
            let q = wrist_basis
            rotation = [ca * q[0] + sa * q[3], ca * q[1] - sa * q[2], ca * q[2] + sa * q[1], ca * q[3] - sa * q[0]]
        }
        npc.right.trs({
            translation = translation
            rotation_quat_xyzw = rotation
            scale = [1.0, 1.0, 1.0]
        })
    }

    // Shots leave from about shoulder height under the head.
    fn shoulder_world() {
        let h = npc.head.world_trs().translation
        return [h[0], h[1] + SHOULDER[1], h[2]]
    }
    // The heading of the NPC's frame in the world (its parent's turn).
    fn frame_yaw() {
        if !state.frame { return 0.0 }
        let q = state.frame.world_trs().rotation_quat_xyzw
        return 2.0 * Math.atan2(q[1], q[3])
    }
    // A step of the aim spring toward target from current, returning the new
    // angle; rate is the field of state holding that axis's angular velocity.
    fn spring_step(current, target, rate, dt) {
        let w = AIM_FREQUENCY
        state[rate] = state[rate] + (w * w * (target - current) - 2.0 * AIM_DAMPING * w * state[rate]) * dt
        return current + state[rate] * dt
    }
    // The antagonist moves the real muzzle toward the target. The legacy
    // practice profile takes a single aim sample and lets its rig tween to it.
    // With dt the muzzle follows the aim spring (fast and imprecise);
    // otherwise max_step limits each axis's turn.
    fn aim_at_player(max_step, dt) {
        let player = c.player
        let origin = shoulder_world()
        if max_step != null && look.presented { origin = c.combat.gun.muzzle_pose().translation }
        let p = player.world_trs().translation
        let dx = p[0] - origin[0]
        let dz = p[2] - origin[2]
        state.aim_yaw = Math.atan2(-dx, -dz)
        let yaw = state.aim_yaw - frame_yaw()
        let pitch = Math.atan2(p[1] - origin[1], Math.sqrt(dx * dx + dz * dz))
        if dt != null {
            dt = Math.clamp(dt, 0.0, 0.05)
            state.error_time = state.error_time - dt
            if state.error_time <= 0.0 {
                let seed = state.error_rolls * 7.31 + options.position[0] * 3.7 + options.position[2] * 1.9
                state.error_yaw = (noise(seed) * 2.0 - 1.0) * AIM_ERROR_YAW
                state.error_pitch = (noise(seed + 17.0) * 2.0 - 1.0) * AIM_ERROR_PITCH
                state.error_rolls = state.error_rolls + 1
                state.error_time = AIM_ERROR_SECONDS
            }
            let delta = yaw + state.error_yaw - state.yaw
            delta = Math.atan2(Math.sin(delta), Math.cos(delta))
            yaw = spring_step(state.yaw, state.yaw + delta, "yaw_rate", dt)
            pitch = spring_step(state.pitch, pitch + state.error_pitch, "pitch_rate", dt)
        } else if max_step != null {
            let delta = yaw - state.yaw
            yaw = state.yaw + Math.clamp(Math.atan2(Math.sin(delta), Math.cos(delta)), -max_step, max_step)
            pitch = state.pitch + Math.clamp(pitch - state.pitch, -max_step, max_step)
        }
        face(yaw)
        aim_hand(pitch)
    }
    fn shot_lands(pose) {
        // Unseen, the muzzle lags the aim: judge by the aim itself.
        if !look.presented { pose = null }
        let player = c.player
        let s = shoulder_world()
        let cp = Math.cos(state.pitch)
        let f = [-Math.sin(state.aim_yaw) * cp, Math.sin(state.pitch), -Math.cos(state.aim_yaw) * cp]
        if pose {
            s = pose.translation
            f = rotate(pose.rotation_quat_xyzw, [0.0, 0.0, -1.0])
        }
        let p = player.world_trs().translation
        let d = [p[0] - s[0], p[1] - s[1], p[2] - s[2]]
        let along = d[0] * f[0] + d[1] * f[1] + d[2] * f[2]
        let off = [d[0] - f[0] * along, d[1] - f[1] * along, d[2] - f[2] * along]
        let miss = Math.sqrt(off[0] * off[0] + off[1] * off[1] + off[2] * off[2])
        if along <= 0.0 || miss >= SHOT_HALF_WIDTH || (pose && along > 60.0) { return false }
        // Only check solid cover on a shot that can actually reach the player.
        let distance = Math.sqrt(d[0] * d[0] + d[1] * d[1] + d[2] * d[2])
        if pose { d = f distance = along }
        let hit = Physics.raycast(s, d, distance)
        return hit == null || hit.distance > distance - COVER_MARGIN
    }
    // Whether anyone can see this NPC: off, its shots skip their effects and
    // its body only follows the aim in steps (logic, aim and hits carry on).
    fn set_presented(on) {
        if c.combat.set_effects { c.combat.set_effects(on) }
        if look.presented == on { return }
        look.presented = on
        if on {
            // Seen again: the body and arm catch up with the aim at once.
            look.yaw = null
            look.pitch = null
            face(state.yaw)
            if c.player { aim_hand(state.pitch) }
        }
        // Hair and cloth rest while unseen (a cover check, when there is
        // one, takes over again once seen).
        if c.motion_visibility { c.motion_visibility.hold(!on) }
        else { rest_motion() }
    }
    fn rest_motion() {
        for motion in npc.model.query_all("secondary_motion") { motion.set_paused(!look.presented) }
    }
    // A raider is often hidden as it spawns, before its model has loaded:
    // pause the springs it brings once it's in, and again a moment later
    // for any added after (the cover check refreshes its own).
    on(npc.model, "GLTFInitialized", fn(event) {
        if look.presented || c.motion_visibility { return }
        rest_motion()
        emit_data(c.events, "RestMotion")
    })
    on(c.events, "DataEvent", fn(event) {
        if event == "RestMotion" && !look.presented && !c.motion_visibility { rest_motion() }
    })
    c.wrist_basis = wrist_basis
    c.face = face
    c.aim_hand = aim_hand
    c.shoulder_world = shoulder_world
    c.frame_yaw = frame_yaw
    c.aim_at_player = aim_at_player
    c.shot_lands = shot_lands
    c.set_presented = set_presented
}
