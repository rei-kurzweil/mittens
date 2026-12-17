import { anime_surface } from "../materials/anime_surface.mms"
import { room_box } from "../room_graph.mms"
import { subway_vent_grate } from "./subway_vent_grate.mms"

// A ventilation duct from the Subway Station's security room to its boiler
// room (subway_loop_layout's security.room and boiler.room), small enough
// that you have to crawl: INNER wide and HEIGHT tall. It leaves through
// the bottom of the security room's back wall (where the monitors are),
// under the desk between its legs, runs north behind the room, then east
// into the bottom of the boiler room's west wall.
//
// A grate (a frame with bars) covers each end's opening: grab it and move
// it out of the way to get through; until then it blocks the way (its own
// collision moves with it).
//
// The duct is a room of the room graph ("vent"): link it to the security
// room and the boiler room, so crawling in loads the boiler room.
//
// Returns { root (the duct, its collision and the zones; attach once),
// grates ([security end, boiler end]: world-placed, not attached; the
// scene shares them, e.g. shared_grabbable), room
// (the vent's Room, named "vent", labelled "Vent"), room_opening ({
// x, width, height }: the opening in the control room's back wall, in its
// own frame, for control_room's vent option), boiler_opening ({ z0, z1,
// top }: the opening in the boiler room's west wall, world) }.
let INNER = 0.8
let HEIGHT = 0.7
let SKIN = 0.1
let METAL = [0.46, 0.48, 0.50]
let METAL_DARK = [0.30, 0.31, 0.33]

fn box_span(x0, x1, y0, y1, z0, z1) {
    return { position = [(x0 + x1) / 2.0, (y0 + y1) / 2.0, (z0 + z1) / 2.0] size = [x1 - x0, y1 - y0, z1 - z0] }
}
fn cube(part, color) {
    return T.position(part.position[0], part.position[1], part.position[2]).scale(part.size[0], part.size[1], part.size[2]) {
        R.cube() { C.rgba(color[0], color[1], color[2], 1.0) }
    }
}
fn solid(part) {
    return T.position(part.position[0], part.position[1], part.position[2]).scale(part.size[0], part.size[1], part.size[2]) {
        Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} }
    }
}

export fn subway_security_vent(layout) {
    let spec = layout.security.room
    let boiler = layout.boiler.room
    let metal = anime_surface()
    // The opening, 1 m in from the room's left-hand corner (control_room's
    // frame: the back wall at -Z, its left end at -X), clear of the desk's
    // leg 0.4 m in. The room is turned so its back wall faces west (-X)
    // and its left-hand wall north (+Z): its local x is world -z.
    let local_x = -spec.width / 2.0 + 1.0
    let mid_z = spec.z - local_x
    let za = mid_z - INNER / 2.0
    let zb = mid_z + INNER / 2.0
    // The back wall's outer face, and the room's north wall's outer face.
    let back_x = spec.x - spec.depth / 2.0 - 0.3
    let side_z = spec.z + spec.width / 2.0 + 0.3
    // The run north (x0..x1) and the run east (z0..z1), halfway along the
    // boiler room's west wall, to that wall's outer face.
    let x0 = back_x - INNER
    let x1 = back_x
    let s2 = (boiler.min_z + boiler.max_z) / 2.0
    let z0 = s2 - INNER / 2.0
    let z1 = s2 + INNER / 2.0
    let end_x = boiler.min_x - 0.3

    let walls = [
        // The run north: its west side, its east side (from the room's
        // north wall; the room's back wall is the side before that), and
        // the cap at its south end.
        box_span(x0 - SKIN, x0, 0.0, HEIGHT, za - SKIN, z1 + SKIN),
        box_span(x1, x1 + SKIN, 0.0, HEIGHT, side_z, z0 - SKIN),
        box_span(x0 - SKIN, x1, 0.0, HEIGHT, za - SKIN, za),
        // The run east: its north and south sides.
        box_span(x0, end_x, 0.0, HEIGHT, z1, z1 + SKIN),
        box_span(x1, end_x, 0.0, HEIGHT, z0 - SKIN, z0),
    ]
    let ceilings = [
        box_span(x0 - SKIN, x1 + SKIN, HEIGHT, HEIGHT + SKIN, za - SKIN, z1 + SKIN),
        box_span(x1 + SKIN, end_x, HEIGHT, HEIGHT + SKIN, z0 - SKIN, z1 + SKIN),
    ]
    // Floor plates (the ground under the mountain is the floor you're on).
    let plates = [
        box_span(x0, x1, 0.0, 0.02, za, z1),
        box_span(x1, end_x, 0.0, 0.02, z0, z1),
    ]

    let view = T {
        name = "subway_vent_view"
        CombineMesh {
            name = "subway_vent_duct"
            metal
            for part in walls { cube(part, METAL) }
            for part in ceilings { cube(part, METAL) }
            for part in plates { cube(part, METAL_DARK) }
        }
        // A dim lamp at the corner, so it isn't pitch black.
        T.position((x0 + x1) / 2.0, HEIGHT - 0.1, (z0 + z1) / 2.0) {
            PL.color(0.85, 0.90, 1.0).intensity(0.5).distance(5.0) { name = "subway_vent_light" }
        }
    }

    // Security end: the back wall's inner face (facing +X); boiler end: the
    // west wall's inner face (facing +X too).
    let grates = [
        subway_vent_grate("subway_vent_grate_security", [back_x + 0.3 + 0.025, HEIGHT / 2.0, mid_z], Math.pi / 2.0),
        subway_vent_grate("subway_vent_grate_boiler", [boiler.min_x + 0.025, HEIGHT / 2.0, (z0 + z1) / 2.0], Math.pi / 2.0),
    ]

    let zones = T { name = "subway_vent_zones" }
    fn vent_zone(name, ax, bx, az, bz) {
        let one = room_box(name, ax, bx, -1.0, HEIGHT, az, bz)
        zones.attach(one.spot)
        return one.zone
    }
    let room_zones = [
        vent_zone("subway_vent_north_zone", x0, x1, za, z1),
        vent_zone("subway_vent_east_zone", x1, end_x, z0, z1),
    ]
    // The vent's room (a native Room): its view is its contents.
    let room = Room.region(room_zones).label("Vent") {
        name = "vent"
        view
    }
    let root = T {
        name = "subway_security_vent"
        room
        zones
        for part in walls { solid(part) }
        for part in ceilings { solid(part) }
    }
    return {
        root = root
        grates = grates
        room = room
        room_opening = { x = local_x width = INNER height = HEIGHT }
        boiler_opening = { z0 = z0 z1 = z1 top = HEIGHT }
    }
}
