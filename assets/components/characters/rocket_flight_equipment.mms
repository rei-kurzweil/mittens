import { f32, str } from "types"

let ROCKET_FLIGHT_SPEED_BONUS = 1.3
// Keep thrusting and the rockets build up to BOOST_TOP times that speed over
// BOOST_SECONDS, easing in and out, so short hops stay slow and precise.
// Hovering sheds it BOOST_FALL times as fast; landing drops it. The stick
// still scales it all: half a push is half the speed.
export let BOOST_TOP: f32 = 3.0
export let BOOST_SECONDS: f32 = 3.0
let BOOST_FALL = 3.0
// How fast a player gets (m/s) on two silver rockets, fully built up, at full
// stick: rooftop_player's 1.875, doubled in flight by the engine, half again
// for the two silver rounds. The NPCs' flight goes by it.
export let SILVER_FLIGHT_TOP: f32 = 1.875 * 2.0 * 1.5 * ROCKET_FLIGHT_SPEED_BONUS * BOOST_TOP

// One loose STA rocket must be attached to each thigh. With both, flight has
// no limit. On the ground it needs no frame listener.
export fn require_leg_rockets_for_flight(avatar_root: any, gamepad: any) {
    let state = { equipped = false speed_scale = 1.0 moving = false mode = null left = null right = null departures = null
        boost_tick = null boost = 0.0 }
    gamepad.set_flight_enabled(false)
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
            gamepad.set_flight_enabled(state.equipped, speed)
        }
    }
    fn equipped_rocket(selector: str) -> any {
        for item in avatar_root.query_all(selector) {
            if item.claim_sta_round && item.query("#sta_rocket_ammo_zone") { return item }
        }
        return null
    }
    fn update_round(previous: any, next: any, mode: any) {
        if previous && previous.is_alive() && (previous != next || !mode) { previous.deactivate() }
        if next && next.is_alive() && mode && (previous != next || state.mode != mode) {
            next.activate(mode)
        }
    }
    fn update_exhaust(left: any, right: any) {
        let mode = null
        if left && right && gamepad.is_alive() && gamepad.flying() {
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
        state.boost_tick.bypass(mode == null)
    }
    fn refresh() {
        if !avatar_root.is_alive() || !gamepad.is_alive() {
            update_exhaust(null, null)
            state.departures.remove()
            state.boost_tick.remove()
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
        if changed { state.departures.bypass(!equipped) }
        if changed || speed_changed { update_permission() }
        if equipped { update_exhaust(left, right) } else { update_exhaust(null, null) }
    }
    state.boost_tick = on(world, "FrameTick", fn(event) {
        if !avatar_root.is_alive() || !gamepad.is_alive() { state.boost_tick.remove() return }
        if state.mode != null { build_boost(state.mode == "thrust", event.dt_sec) }
    })
    state.boost_tick.bypass(true)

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
