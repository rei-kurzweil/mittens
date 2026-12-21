import { mitten_route } from "./characters/mitten_equipment.mms"

// Walking routes for NPC Mittens outside Radio Tower's station: flat ground
// only. Their required walks (spawn, the silver cabinet by the spawn, the
// pickup and the road's start) all lie on the centre and the pickup deck
// beside it, at y 0. The ring blocks and their sloped trusses are for
// players: NPCs aren't sent over them. Inside the station the march route
// (subway_mitten_raiders) has its own points, stairs included.
//
// decks: [[min_x, max_x, min_z, max_z]], one flat area at height y (the
// centre and the pickup deck). joints: [[x, y, z]] where the rectangles
// meet, to turn at.
// plan(here, goal): a straight walk when both are on the area at its height
// and the line between them stays over it, else the shortest one turning at
// a joint; else null (the NPC then doesn't go). Routes follow their points'
// height (route.follow_height).

// How far above or below the area a point still counts as on it.
let ON_DECK = 0.5
// Sample spacing along the line (m).
let STEP = 0.3

export fn radio_tower_paths(decks: any, y: f32, joints: any) -> any {
    fn on_area(p: vec3) -> bool {
        for r in decks {
            if p[0] >= r[0] && p[0] <= r[1] && p[2] >= r[2] && p[2] <= r[3] { return true }
        }
        return false
    }
    fn clear(a: vec3, b: vec3) -> bool {
        let dx = b[0] - a[0]
        let dz = b[2] - a[2]
        let count = Math.max(1, Math.floor(Math.sqrt(dx * dx + dz * dz) / STEP))
        for k in range(count + 1) {
            let t = k / count
            if !on_area([a[0] + dx * t, y, a[2] + dz * t]) { return false }
        }
        return true
    }
    fn plan(here: vec3, goal: vec3) -> any {
        if Math.abs(here[1] - y) > ON_DECK || Math.abs(goal[1] - y) > ON_DECK { return null }
        let route = null
        if clear(here, goal) { route = mitten_route(here, [goal]) }
        else {
            for joint in joints {
                if clear(here, joint) && clear(joint, goal) {
                    let turned = mitten_route(here, [joint, goal])
                    if !route || turned.length < route.length { route = turned }
                }
            }
        }
        if route { route.follow_height = true }
        return route
    }
    return { plan = plan }
}
