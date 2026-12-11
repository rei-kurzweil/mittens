// Rocket fuel for leg-rocket flight, shared by the player's worn-rocket
// controller (rocket_flight_equipment.mms) and NPC Mittens' flights
// (characters/npc_mitten/rockets.mms). Each worn round carries its own fuel (round.fuel,
// 0..1, full when first worn), so a fresh round brings a full tank. Moving
// in flight burns both rounds; hovering (or, for players, drifting at under
// half stick) burns none and refills them.
// On the ground nothing changes, and nothing runs: callers tick only while
// flying.
//
// rocket_fuel_bar() is a teal bar like the shield bar, built only while it
// shows: stack it under a health bar (health.add_stacked; same 10 x 1 units).
import { f32 } from "types"
import { ui_unlit_material } from "../materials/ui_unlit.mms"

// A full tank lasts this long moving, and refills this fast hovering
// (2026-12-10: moving time up 45% from 11.44 s; refill three times as fast
// as the 13.87 s it was).
export let ROCKET_FUEL_MOVING_SECONDS: f32 = 16.59
export let ROCKET_FUEL_REFILL_SECONDS: f32 = 4.6
// Out of fuel, flight slows to 1.25x walking pace (as a flight speed scale:
// flight moves at twice the walking speed times the scale) until the tank is
// back above RECOVERED.
export let ROCKET_FUEL_EMPTY_SPEED: f32 = 0.625
export let ROCKET_FUEL_RECOVERED: f32 = 0.25

fn round_fuel(round: any): f32 {
    if round.fuel == null { round.fuel = 1.0 }
    return round.fuel
}

// One step of flight on these rounds: moving burns, hovering refills.
// Returns the fuel left (the emptier round's).
export fn burn_rocket_fuel(rounds: any, moving: any, dt: f32): f32 {
    let left = 1.0
    for round in rounds {
        if round {
            let fuel = round_fuel(round)
            if moving { fuel = fuel - dt / ROCKET_FUEL_MOVING_SECONDS }
            else { fuel = fuel + dt / ROCKET_FUEL_REFILL_SECONDS }
            fuel = Math.clamp(fuel, 0.0, 1.0)
            round.fuel = fuel
            if fuel < left { left = fuel }
        }
    }
    return left
}

// The fuel left in these rounds without burning any.
export fn rocket_fuel_left(rounds: any): f32 {
    let left = 1.0
    for round in rounds {
        if round {
            let fuel = round_fuel(round)
            if fuel < left { left = fuel }
        }
    }
    return left
}

export fn rocket_fuel_bar(): any {
    let material = ui_unlit_material()
    let teal = [0.12, 0.92, 0.86, 1.0]
    let state = { display = null fill = null shown = -1.0 }
    let root = T {
        name = "rocket_fuel_bar"
        // Keep the shared material alive while the display is hidden.
        T { material }
    }
    fn make_display(): any {
        let fill = T { name = "rocket_fuel_fill" R.cube() { material C.rgba(teal[0], teal[1], teal[2], teal[3]) } }
        state.fill = fill
        return T {
            name = "rocket_fuel_display"
            Raycastable.disabled()
            Selectable.off()
            T.position(0.0, 0.0, -0.12).scale(10.0, 1.0, 0.08) {
                R.cube() { material C.rgba(0.55, 0.95, 0.92, 1.0) }
            }
            T.position(0.0, 0.0, -0.06).scale(9.6, 0.60, 0.08) {
                R.cube() { material C.rgba(0.02, 0.10, 0.11, 1.0) }
            }
            // As high over the bar as the health bar's title.
            T.position(-5.0, 1.32, 0.12) {
                Text.sdf(true) { name = "rocket_fuel_label" "ROCKETS" font_size(0.65) C.rgba(0.55, 0.95, 0.92, 1.0) Unlit {} }
            }
            fill
        }
    }
    // fraction 0..1; the fill only moves when it changes by a visible step.
    root.show = fn(fraction) {
        if !state.display {
            state.display = make_display()
            root.attach(state.display)
            state.shown = -1.0
            if root.restack { root.restack() }
        }
        if Math.abs(fraction - state.shown) < 0.005 { return }
        state.shown = fraction
        let width = 9.6 * Math.clamp(fraction, 0.0, 1.0)
        state.fill.update_transform([-4.8 + width / 2.0, 0.0, 0.065], [0.0, 0.0, 0.0], [width, 0.44, 0.09])
    }
    root.hide = fn() {
        if !state.display { return }
        state.display.remove_subtree()
        state.display = null
        state.fill = null
        if root.restack { root.restack() }
    }
    root.showing = fn() { return state.display != null }
    return root
}
