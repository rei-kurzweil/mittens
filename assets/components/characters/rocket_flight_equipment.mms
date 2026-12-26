import { rocket_heat, rocket_heat_bar } from "./rocket_heat.mms"

let ROCKET_FLIGHT_SPEED_BONUS = 1.3
// Keep thrusting and the rockets build up to BOOST_TOP times that speed over
// BOOST_SECONDS, easing in and out, so short hops stay slow and precise.
// Hovering sheds it BOOST_FALL times as fast; landing or overheating drops
// it. The stick still scales it all: half a push is half the speed.
let BOOST_TOP = 3.0
let BOOST_SECONDS = 3.0
let BOOST_FALL = 3.0

// One loose STA rocket must be attached to each thigh. Thrust builds heat;
// hovering and rail recharge zones cool it. A full bar shuts off flight until
// the cooldown ends. Cold equipment on the ground needs no frame listener.
export fn require_leg_rockets_for_flight(avatar_root, gamepad, bar_parent, recharge_at) {
    let state = { equipped = false speed_scale = 1.0 moving = false mode = null left = null right = null departures = null
        heat_tick = null boost = 0.0 }
    let heat = rocket_heat()
    gamepad.set_flight_enabled(false)
    let bar = null
    if bar_parent {
        bar = rocket_heat_bar()
        bar_parent.add_stacked(bar)
    }
    // boost runs 0 to 1 over the build-up; this is its speed factor.
    fn boosted() -> f32 {
        let t = state.boost
        return 1.0 + (BOOST_TOP - 1.0) * t * t * (3.0 - 2.0 * t)
    }
    fn build_boost(thrusting: bool, dt: f32) {
        let rate = -BOOST_FALL
        if thrusting { rate = 1.0 }
        let next = Math.clamp(state.boost + rate * dt / BOOST_SECONDS, 0.0, 1.0)
        if next == state.boost { return }
        state.boost = next
        update_permission()
    }
    fn update_permission() {
        if gamepad.is_alive() {
            let speed = 1.0
            if state.equipped { speed = state.speed_scale * ROCKET_FLIGHT_SPEED_BONUS * boosted() }
            gamepad.set_flight_enabled(state.equipped && heat.cooldown == 0.0, speed)
        }
    }
    fn show_heat() {
        if !bar { return }
        if state.equipped { bar.show(heat.level, heat.cooldown) }
        else { bar.hide() }
    }
    fn equipped_rocket(selector) {
        for item in avatar_root.query_all(selector) {
            if item.claim_sta_round && item.query("#sta_rocket_ammo_zone") { return item }
        }
        return null
    }
    fn update_round(previous, next, mode) {
        if previous && previous.is_alive() && (previous != next || !mode) { previous.deactivate() }
        if next && next.is_alive() && mode && (previous != next || state.mode != mode) {
            next.activate(mode)
        }
    }
    fn update_exhaust(left, right) {
        let mode = null
        if left && right && heat.cooldown == 0.0 && gamepad.is_alive() && gamepad.flying() {
            mode = "hover"
            if state.moving { mode = "thrust" }
        }
        update_round(state.left, left, mode)
        update_round(state.right, right, mode)
        state.left = left
        state.right = right
        state.mode = mode
        if mode == null && state.boost > 0.0 {
            state.boost = 0.0
            update_permission()
        }
        state.heat_tick.bypass(mode == null && heat.level == 0.0 && heat.cooldown == 0.0)
    }
    fn refresh() {
        if !avatar_root.is_alive() || !gamepad.is_alive() {
            update_exhaust(null, null)
            state.departures.remove()
            state.heat_tick.remove()
            return
        }
        let left = equipped_rocket("#equipment_left_thigh > transform")
        let right = equipped_rocket("#equipment_right_thigh > transform")
        let equipped = left != null && right != null
        let speed_scale = 1.0
        if equipped {
            if left.fast { speed_scale = speed_scale + 0.25 }
            if right.fast { speed_scale = speed_scale + 0.25 }
        }
        let changed = equipped != state.equipped
        let speed_changed = speed_scale != state.speed_scale
        state.equipped = equipped
        state.speed_scale = speed_scale
        if changed {
            state.departures.bypass(!equipped)
            show_heat()
        }
        if changed || speed_changed { update_permission() }
        if equipped { update_exhaust(left, right) } else { update_exhaust(null, null) }
    }
    state.heat_tick = on(world, "FrameTick", fn(event) {
        if !avatar_root.is_alive() || !gamepad.is_alive() { state.heat_tick.remove() return }
        let moving = state.mode == "thrust"
        if state.mode != null { build_boost(moving, event.dt_sec) }
        if moving && recharge_at && recharge_at(avatar_root.world_trs().translation) { moving = false }
        let locked = heat.cooldown > 0.0
        heat.step(moving, event.dt_sec)
        if locked != (heat.cooldown > 0.0) {
            update_permission()
            update_exhaust(state.left, state.right)
        }
        show_heat()
        if state.mode == null && heat.level == 0.0 { state.heat_tick.bypass(true) }
    })
    state.heat_tick.bypass(true)

    // A pickup or deletion can move a rocket out of the avatar's signal scope.
    state.departures = on_global("ParentChanged", fn(event) { refresh() })
    state.departures.bypass(true)
    on(avatar_root, "ParentChanged", fn(event) { if !state.equipped { refresh() } })
    on(gamepad, "XrGamepadLocomotion", fn(event) {
        state.moving = event.active
        update_exhaust(state.left, state.right)
    })
    on(gamepad, "XrGamepadFlightChanged", fn(event) {
        update_exhaust(state.left, state.right)
    })
    refresh()
}
