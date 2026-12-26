import { anime_surface } from "../materials/anime_surface.mms"
import { subway_vent_grate } from "../towns/subway_vent_grate.mms"
import { span } from "./hall_parts.mms"

// The crawl-through duct from Line 1's security room to its boiler room, a
// way round the blast door: out of the bottom of the security room's
// left-hand wall, in the open between two desks, 6 m straight on, one corner,
// then into the boiler room's west wall between its tanks. A grate covers each end:
// pull it off to get through.
//
// layout: line_security_layout()'s (security.vent: local_z, the opening's
// middle along the security room's wall in control_room's frame, and boiler_z,
// the other one's along the boiler room's).
// Returns { root, room (its Room), room_opening ({ z, width, height }:
// control_room's left_vent), boiler_opening ({ z0, z1, top }: for the boiler
// room's west_vents), grates ([security end, boiler end]: not attached; the
// scene shares them) }.
let INNER = 0.8
let HEIGHT = 0.7
let SKIN = 0.1
let WALL = 0.3
let METAL = [0.46, 0.48, 0.50]
let METAL_DARK = [0.30, 0.31, 0.33]

fn drawn(box: any, color: vec3) -> any {
    return T.position(box.at[0], box.at[1], box.at[2]).scale(box.size[0], box.size[1], box.size[2]) {
        R.cube() { C.rgba(color[0], color[1], color[2], 1.0) }
    }
}
fn solid(box: any) -> any {
    return T.position(box.at[0], box.at[1], box.at[2]).scale(box.size[0], box.size[1], box.size[2]) {
        Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} }
    }
}

export fn security_vent(name: str, layout: any) -> any {
    let place = layout.security.room
    let boiler = layout.boiler.room
    let spec = layout.security.vent
    let half = INNER / 2.0
    // The room is turned a quarter: its left-hand wall faces +Z, its local z
    // runs along X.
    let x = place.x + spec.local_z
    let z = spec.boiler_z
    let wall_z = place.z + place.width / 2.0
    let start = wall_z + WALL
    let end = boiler.min_x - WALL
    let walls = [
        span(x - half - SKIN, x - half, 0.0, HEIGHT, start, z + half + SKIN),
        span(x + half, x + half + SKIN, 0.0, HEIGHT, start, z - half - SKIN),
        span(x - half, end, 0.0, HEIGHT, z + half, z + half + SKIN),
        span(x + half, end, 0.0, HEIGHT, z - half - SKIN, z - half)
    ]
    let roofs = [
        span(x - half - SKIN, x + half + SKIN, HEIGHT, HEIGHT + SKIN, start, z + half + SKIN),
        span(x + half + SKIN, end, HEIGHT, HEIGHT + SKIN, z - half - SKIN, z + half + SKIN)
    ]
    // On through both rooms' walls.
    let plates = [
        span(x - half, x + half, 0.0, 0.02, wall_z, z + half),
        span(x + half, boiler.min_x, 0.0, 0.02, z - half, z + half)
    ]
    let floors = [
        span(x - half, x + half, -0.5, 0.0, start, z + half),
        span(x + half, boiler.min_x, -0.5, 0.0, z - half, z + half)
    ]
    let zones = []
    let zone_spots = T { name = name + "_zones" }
    for box in [span(x - half, x + half, -1.0, HEIGHT, start, z + half), span(x + half, end, -1.0, HEIGHT, z - half, z + half)] {
        let zone = Zone.cube([box.size[0] / 2.0, box.size[1] / 2.0, box.size[2] / 2.0]) { name = name + "_zone_" + len(zones) }
        let spot = T.position(box.at[0], box.at[1], box.at[2]) { zone }
        zone_spots.attach(spot)
        zones.push(zone)
    }
    let room = Room.region(zones).label("Vent") {
        name = name + "_room"
        CombineMesh {
            name = name + "_duct"
            anime_surface()
            for box in walls { drawn(box, METAL) }
            for box in roofs { drawn(box, METAL) }
            for box in plates { drawn(box, METAL_DARK) }
        }
        // At the corner, so it isn't pitch black from either end.
        T.position(x, HEIGHT - 0.1, z) { PL.color(0.85, 0.90, 1.0).intensity(0.5).distance(6.0) }
    }
    let root = T {
        name = name
        zone_spots
        room
        for box in walls { solid(box) }
        for box in roofs { solid(box) }
        for box in floors { solid(box) }
    }
    return { root = root room = room
        room_opening = { z = spec.local_z width = INNER height = HEIGHT }
        boiler_opening = { z0 = z - half z1 = z + half top = HEIGHT }
        grates = [
            subway_vent_grate(name + "_grate_security", [x, HEIGHT / 2.0, wall_z - 0.025], 0.0),
            subway_vent_grate(name + "_grate_boiler", [boiler.min_x + 0.025, HEIGHT / 2.0, z], Math.pi / 2.0)
        ] }
}
