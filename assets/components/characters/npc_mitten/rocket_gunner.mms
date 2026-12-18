import { sta_rocket_launcher } from "../../sta-rocket-launcher.mms"
import { rocket_cart } from "../../vehicles/rocket_cart.mms"
import { rotate } from "./util.mms"

let RELOAD_INTERVAL = 5.0
let RELOAD_TIME = 1.70
let PHASE_SECONDS = [0.0, 0.26, 0.34, 0.40, 0.44, 0.26]
let OPEN_ANGLE = 1.24
let SAFE_DISTANCE = 5.0
let CART_ROUNDS = 9

fn point(transform) { return transform.world_trs().translation }

// A dedicated gunner starts next to a stocked cart with the launcher resting
// on it. Both of the existing hand IK targets remain in their normal rig.
export fn npc_rocket_gunner(c, can_attack) {
    let npc = c.npc
    let label = c.options.prefix + "_rocket_gunner"
    let equipment = c.options.rocket_gunner
    let cart = rocket_cart(label + "_cart", CART_ROUNDS)
    let tool = sta_rocket_launcher({ name = label + "_sta" shared_impacts = equipment["impacts"]
        on_explosion = equipment["on_explosion"] can_fire = fn(user) { return c.health.alive() && !c.state.seated } })
    let holder = T.position(0.0, 0.51, -0.29) { tool.root tool.model }
    cart.root.attach(holder)
    let parking = T.position(-0.60, 0.0, 0.36) { cart.root }
    c.events.attach(parking)
    let mount = T.position(0.0, 0.0, -0.075) { name = label + "_right_grip" }
    if c.wrist_basis {
        let q = c.wrist_basis
        mount.set_rotation_quat([-q[0], -q[1], -q[2], q[3]], "local")
    }
    npc.right.attach(mount)
    let rest_hand = npc.left.trs()
    let state = { picked = false phase = 0 elapsed = 0.0 hand_from = null round = null
        cooldown = 0.0 aim_time = 0.0 retry = 0.0 active = true }

    fn left_at(at) {
        npc.left_driver.set_pose_valid(true)
        npc.left.set_translation(at, "world")
    }
    fn retract_hand() {
        npc.left.trs(rest_hand)
        npc.left_driver.set_pose_valid(false)
    }
    fn reach(at, t) {
        let s = t * t * (3.0 - 2.0 * t)
        let from = state.hand_from
        left_at([from[0] + (at[0] - from[0]) * s, from[1] + (at[1] - from[1]) * s, from[2] + (at[2] - from[2]) * s])
    }
    fn phase(next) {
        state.phase = next
        state.elapsed = 0.0
        state.hand_from = point(npc.left)
    }
    fn stop_reload() {
        let round = state.round
        if round && round.is_alive() && !tool.has_ammo() && round.cart_slot.is_alive() {
            round.cart_slot.attach(round)
            round.update_transform([0.0, 0.0, 0.0], [0.0, 0.0, 0.0], [1.0, 1.0, 1.0])
        }
        state.round = null
        state.phase = 0
        tool.hinge.set_angle(0.0)
        retract_hand()
    }
    fn stop() {
        state.active = false
        state.aim_time = 0.0
        c.set_activity("attacking_target", false)
        tool.use_end()
        stop_reload()
    }
    fn reload_step(dt) {
        let step = state.phase
        state.elapsed = state.elapsed + dt
        let t = Math.clamp(state.elapsed / PHASE_SECONDS[step], 0.0, 1.0)
        let breech = tool.hinge.query("[name='" + label + "_sta_breech_hand']")
        if !breech { stop_reload() return }
        if step == 1 { reach(point(breech), t) }
        if step == 2 {
            tool.hinge.set_angle(t * OPEN_ANGLE)
            left_at(point(breech))
        }
        if step == 3 {
            if !state.round || !state.round.is_alive() { stop_reload() return }
            reach(point(state.round), t)
        }
        if step == 4 {
            if !tool.has_ammo() { reach(point(tool.reload_port), t) }
            else { state.round = null }
        }
        if step == 5 {
            tool.hinge.set_angle((1.0 - t) * OPEN_ANGLE)
            reach(point(breech), t)
        }
        if t < 1.0 { return }
        if step == 3 {
            let round = state.round
            npc.left.attach(round)
            round.update_transform([0.0, 0.0, -0.05], [0.0, 0.0, 0.0], [1.0, 1.0, 1.0])
            round.arm()
        }
        if step == 4 {
            if !tool.has_ammo() && !tool.load_round(state.round) { stop_reload() return }
            state.round = null
        }
        if step == 5 { stop_reload() return }
        phase(step + 1)
    }
    fn follow_cart(dt) {
        let head = npc.head.world_trs()
        let d = rotate(head.rotation_quat_xyzw, [-0.31, -0.73, 0.35])
        let hand = [head.translation[0] + d[0], head.translation[1] + d[1], head.translation[2] + d[2]]
        if cart.follow(hand, dt, c.frame) { left_at(point(cart.handle)) }
        else { retract_hand() }
    }
    fn tick(dt) {
        if !state.active || !c.health.alive() || c.state.seated { return }
        if !state.picked {
            if cart.grabbed() { return }
            // On spawn the cart is in reach. Take the staged launcher once.
            mount.attach(holder)
            holder.update_transform([0.0, 0.0, 0.0], [0.0, 0.0, 0.0], [1.0, 1.0, 1.0])
            state.picked = true
        }
        let target = c.player
        let fighting = target && c.options.player_alive() && can_attack()
        c.set_activity("attacking_target", fighting || state.phase != 0)
        if fighting { state.cooldown = Math.max(0.0, state.cooldown - dt) }
        if state.phase != 0 { reload_step(dt) return }
        follow_cart(dt)
        if !fighting { state.aim_time = 0.0 return }
        state.retry = Math.max(0.0, state.retry - dt)
        if !tool.has_ammo() && state.cooldown <= RELOAD_TIME && state.retry == 0.0 && !cart.grabbed() {
            state.round = cart.next_round()
            state.retry = 1.0
            if state.round { phase(1) return }
        }
        let at = point(target)
        let muzzle = point(tool.muzzle)
        let dx = at[0] - muzzle[0]
        let dz = at[2] - muzzle[2]
        let distance = Math.sqrt(dx*dx + dz*dz)
        if distance < SAFE_DISTANCE { state.aim_time = 0.0 return }
        c.face(Math.atan2(-dx, -dz) - c.frame_yaw())
        // Aim low so a near miss against an avatar still lands on the ground.
        c.aim_hand(Math.atan2(at[1] - 0.85 - muzzle[1], distance))
        state.aim_time = state.aim_time + dt
        if state.cooldown == 0.0 && state.aim_time >= 0.25 && tool.has_ammo() {
            if tool.use_start({ user = npc.avatar() }) {
                state.cooldown = RELOAD_INTERVAL
                state.aim_time = 0.0
            }
            tool.use_end()
        }
    }
    let gun = {
        ready = fn() { return state.picked }
        // Keep the combat goal available while walking with an empty breech.
        has_ammo = fn() { return true }
        muzzle_pose = fn() { return tool.muzzle.world_trs() }
        refill = fn() {}
        dispose = fn() { stop() cart.dispose() }
    }
    return { gun = gun tick = tick reloading = fn() { return state.phase != 0 }
        start = fn() { state.active = true } stop = stop advance = fn(dt) {} }
}
