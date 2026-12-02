import { AMMO_PICKUP_MARKER } from "../weapons/bullet_magazine.mms"
import { mitten_route } from "./mitten_equipment.mms"

// Loose ammo for NPC Mittens: the magazines and plasma cells a scene placed
// (ammo_magazine marks each with an AMMO_PICKUP_MARKER child). Scenes place
// each under its own positioned transform, so ammo still at its parent's
// origin is where the scene left it; one a player has picked up, worn on a
// thigh or dropped elsewhere has moved off it and is skipped. Searching is
// one query_all, and NPCs search only while their weapon is under half full.

// Further than this from its parent's origin, a pickup has been moved.
let MOVED = 0.03
// Pickups higher or lower than this from the NPC's feet are out of reach.
let REACH_HEIGHT = 1.6
// The NPC takes a pickup within this ground distance.
let AMMO_REACH = 0.8

fn ground_distance(a, b) {
    let dx = a[0] - b[0]
    let dz = a[2] - b[2]
    return Math.sqrt(dx * dx + dz * dz)
}

// A pickup still lying where the scene placed it.
export fn ammo_available(pickup) {
    if !pickup.is_alive() || pickup.claimed() { return false }
    let p = pickup.trs().translation
    return p[0] * p[0] + p[1] * p[1] + p[2] * p[2] < MOVED * MOVED
}

// The nearest available pickup of kind ("bullet" or "plasma") within reach
// height of here, with a route to it: { pickup route }, or null. plan(here,
// goal) is the NPC's path finder (null: a straight line). Only the nearest
// on the ground is planned; one with no route is skipped from then on.
export fn nearest_ammo(here, kind, plan) {
    let best = null
    let best_distance = 0.0
    for marker in query_all("#" + AMMO_PICKUP_MARKER) {
        let pickup = marker.pickup
        if pickup && pickup.ammo_kind == kind && !pickup.npc_unreachable && ammo_available(pickup) {
            let p = pickup.world_trs().translation
            let distance = ground_distance(here, p)
            if Math.abs(p[1] - here[1]) < REACH_HEIGHT && (!best || distance < best_distance) {
                best = pickup
                best_distance = distance
            }
        }
    }
    if !best { return null }
    let p = best.world_trs().translation
    let goal = [p[0], here[1], p[2]]
    let route = null
    if plan { route = plan(here, goal) } else { route = mitten_route(here, [goal]) }
    if !route {
        best.npc_unreachable = true
        return null
    }
    return { pickup = best route = route }
}

// Close enough to take it.
export fn ammo_in_reach(here, pickup) {
    return ground_distance(here, pickup.world_trs().translation) < AMMO_REACH
}

// Takes the pickup (it disappears) and returns its rounds, or 0 if someone
// else claimed it first.
export fn take_ammo(pickup) {
    if !pickup.claim_magazine() { return 0 }
    let rounds = pickup.rounds
    pickup.remove_subtree()
    return rounds
}
