import { ROCKET_FUEL_EMPTY_SPEED, ROCKET_FUEL_RECOVERED, burn_rocket_fuel, rocket_fuel_bar } from "./rocket_fuel.mms"

// One loose STA rocket must be attached directly to each thigh drop zone.
// In flight the rounds burn fuel while moving and refill while hovering
// (rocket_fuel.mms); out of fuel, flight slows to a near-hover until they
// recover. With bar_parent (the local health bar) a teal fuel bar shows under
// it while flying. Nothing ticks on the ground.
export fn require_leg_rockets_for_flight(avatar_root, gamepad, bar_parent) {
    let state = { enabled = false speed_scale = 1.0 moving = false mode = null left = null right = null departures = null
        empty = false fuel = null }
    gamepad.set_flight_enabled(false)
    let bar = null
    if bar_parent {
        // Below the shield bar (2 units under the health bar).
        bar = rocket_fuel_bar(-4.0)
        bar_parent.attach(bar)
    }
    fn flight_speed() {
        if state.empty { return ROCKET_FUEL_EMPTY_SPEED }
        return state.speed_scale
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
        if left && right && gamepad.is_alive() && gamepad.flying() {
            mode = "hover"
            if state.moving { mode = "thrust" }
        }
        update_round(state.left, left, mode)
        update_round(state.right, right, mode)
        state.left = left
        state.right = right
        state.mode = mode
        // Fuel runs only in flight.
        state.fuel.bypass(mode == null)
        if mode == null && bar { bar.hide() }
    }

    fn refresh(event) {
        if !avatar_root.is_alive() || !gamepad.is_alive() {
            update_exhaust(null, null)
            state.departures.remove()
            return
        }
        let left = equipped_rocket("#equipment_left_thigh > transform")
        let right = equipped_rocket("#equipment_right_thigh > transform")
        let enabled = left != null && right != null
        let speed_scale = 1.0
        if enabled {
            if left.fast { speed_scale = speed_scale + 0.25 }
            if right.fast { speed_scale = speed_scale + 0.25 }
        }
        if enabled != state.enabled || speed_scale != state.speed_scale {
            state.speed_scale = speed_scale
            gamepad.set_flight_enabled(enabled, flight_speed())
        }
        if enabled != state.enabled {
            state.enabled = enabled
            state.departures.bypass(!enabled)
        }
        if enabled { update_exhaust(left, right) }
        else { update_exhaust(null, null) }
    }

    state.fuel = on(world, "FrameTick", fn(event) {
        if !state.left || !state.right { return }
        // Out of fuel, pushing the stick barely moves, so it refills as a hover.
        let moving = state.mode == "thrust" && !state.empty
        let left = burn_rocket_fuel([state.left, state.right], moving, event.dt_sec)
        if bar { bar.show(left) }
        let empty = state.empty
        if left <= 0.0 { empty = true }
        if state.empty && ROCKET_FUEL_RECOVERED <= left { empty = false }
        if empty != state.empty {
            state.empty = empty
            gamepad.set_flight_enabled(true, flight_speed())
        }
    })
    state.fuel.bypass(true)

    // A pickup or deletion can move a rocket out of the avatar's signal scope.
    state.departures = on_global("ParentChanged", refresh)
    state.departures.bypass(true)
    on(avatar_root, "ParentChanged", fn(event) { if !state.enabled { refresh(event) } })
    on(gamepad, "XrGamepadLocomotion", fn(event) {
        state.moving = event.active
        update_exhaust(state.left, state.right)
    })
    on(gamepad, "XrGamepadFlightChanged", fn(event) {
        update_exhaust(state.left, state.right)
    })
    refresh(null)
}
