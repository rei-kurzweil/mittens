import { anime_surface } from "../materials/anime_surface.mms"
import { room_box } from "../room_graph.mms"
import { subway_vent_grate } from "./subway_vent_grate.mms"

let WIDTH = 0.8
let HEIGHT = 0.7
let SKIN = 0.1
let METAL = [0.46, 0.48, 0.50]
let FLOOR = [0.30, 0.31, 0.33]

// The silo's wall has one flat face where the vent meets it, centred at
// FACE_THETA round the axis (from +X toward +Z) and FACE_HALF_ANGLE either
// side: a chord of its inner circle, ending where the round wall's panels
// do (subway_loop_silo turns its wall in SEGMENTS = 40 panels).
let FACE_THETA = 0.62831853
let FACE_HALF_ANGLE = 0.15707963

// Leave the silo square out of its flat face, elbow round east onto
// vent_z, skirt the security duct on its west and north, then turn into
// the boiler's north wall, between the tanks. With layout.silo.vent_theta
// (the face's angle, a multiple of 9 degrees) it's much shorter: straight
// out at that angle to vent_z, then east into the boiler's west wall there
// (the plan then has boiler_west_opening instead of boiler_opening).
export fn subway_silo_vent_plan(layout) {
    let silo = layout.silo
    let boiler = layout.boiler.room
    // The face, the stub out of it along its normal n to where its centre
    // line reaches vent_z (g), and the mitre (e either side of g) where
    // the stub elbows into the run east.
    let direct = silo["vent_theta"] != null
    let theta = FACE_THETA
    if direct { theta = silo.vent_theta }
    let n = [Math.cos(theta), Math.sin(theta)]
    let t = [-n[1], n[0]]
    let apothem = silo.radius * Math.cos(FACE_HALF_ANGLE)
    let stub = (silo.vent_z - silo.z) / n[1] - apothem
    let f = [silo.x + apothem * n[0], silo.z + apothem * n[1]]
    let g = [silo.x + (apothem + stub) * n[0], silo.vent_z]
    let e = WIDTH / 2.0 * Math.tan(theta / 2.0)
    let yaw = -theta
    fn along(distance, side, y, length, width, height) {
        return { position = [f[0] + n[0] * distance + t[0] * side, y, f[1] + n[1] * distance + t[1] * side]
            size = [length, height, width] yaw = yaw }
    }
    let side = WIDTH / 2.0 + SKIN / 2.0
    let elbow = [
        // The outer wall (the bend's +t side) runs on past g to the mitre,
        // the inner one stops short of it.
        along((stub + e) / 2.0, side, HEIGHT / 2.0, stub + e, SKIN, HEIGHT),
        along((stub - e) / 2.0, -side, HEIGHT / 2.0, stub - e, SKIN, HEIGHT),
    ]
    let elbow_floor = along((stub + e) / 2.0, 0.0, 0.009, stub + e, WIDTH, 0.02)
    let elbow_roof = along((stub + e) / 2.0, 0.0, HEIGHT + SKIN / 2.0, stub + e, WIDTH + 2.0 * SKIN, SKIN)
    let elbow_base = along((stub + e) / 2.0, 0.0, -0.25, stub + e, WIDTH, 0.5)
    let stub_middle = [f[0] + n[0] * stub / 2.0, f[1] + n[1] * stub / 2.0]
    let start_x = g[0] - e
    let a = silo.vent_z - WIDTH / 2.0
    let b = a + WIDTH
    let silo_face = { theta = theta half_angle = FACE_HALF_ANGLE apothem = apothem width = WIDTH top = HEIGHT }
    // On the face, facing into the silo (-n).
    let silo_grate = [f[0] - n[0] * 0.025, HEIGHT / 2.0, f[1] - n[1] * 0.025]
    let silo_grate_yaw = Math.atan2(-n[0], -n[1])
    if direct {
        let end = boiler.min_x - 0.3
        return { runs = [[start_x, end, a, b]]
            walls = [[g[0] + e, end, a - SKIN, a], [start_x, end, b, b + SKIN]] volumes = []
            elbow = elbow elbow_floor = elbow_floor elbow_roof = elbow_roof elbow_base = elbow_base
            // Turned, as the duct is: its bounds would take in the rooms beside it.
            stub_zone = { at = stub_middle half = [stub / 2.0, WIDTH / 2.0] yaw = yaw }
            // Its floor on through the boiler room's wall.
            sill = [end, boiler.min_x, a, b]
            lamps = [stub_middle, [g[0], silo.vent_z]]
            silo_face = silo_face silo_grate = silo_grate silo_grate_yaw = silo_grate_yaw
            boiler_west_opening = { z0 = a z1 = b top = HEIGHT }
            boiler_grate = [boiler.min_x + 0.025, HEIGHT / 2.0, silo.vent_z] boiler_grate_yaw = Math.pi / 2.0 }
    }
    let x0 = silo.x + silo.radius + 0.2
    let x1 = x0 + WIDTH
    let end_z = boiler.max_z
    let z0 = end_z + 0.6
    let z1 = z0 + WIDTH
    let end_x = (boiler.min_x + boiler.max_x) / 2.0
    let c = end_x - WIDTH / 2.0
    let d = c + WIDTH
    let runs = [[start_x, x0, a, b], [x0, x1, a, z1], [x1, c, z0, z1], [c, d, end_z, z1]]
    let walls = [
        [g[0] + e, x1 + SKIN, a - SKIN, a],
        [start_x, x0, b, b + SKIN],
        [x0 - SKIN, x0, b, z1 + SKIN],
        [x1, x1 + SKIN, a, z0],
        [x0, d + SKIN, z1, z1 + SKIN],
        [x1, c, z0 - SKIN, z0],
        [c - SKIN, c, end_z, z0],
        [d, d + SKIN, end_z, z1],
    ]
    // The stub's room region and building volume: its bounds.
    let reach = WIDTH / 2.0 + SKIN
    let stub_rect = [Math.min(f[0], g[0]) - reach, Math.max(f[0], g[0]) + reach,
        Math.min(f[1], g[1]) - reach, Math.max(f[1], g[1]) + reach]
    let volumes = []
    for run in runs {
        volumes.push([run[0] - 0.16, run[1] + 0.16, 0.0, HEIGHT + 0.22, run[2] - 0.16, run[3] + 0.16])
    }
    volumes.push([stub_rect[0], stub_rect[1], 0.0, HEIGHT + 0.22, stub_rect[2], stub_rect[3]])
    return { runs = runs walls = walls volumes = volumes
        elbow = elbow elbow_floor = elbow_floor elbow_roof = elbow_roof elbow_base = elbow_base stub_rect = stub_rect
        lamps = [[(x0 + x1) / 2.0, (a + z1) / 2.0], [(x1 + c) / 2.0, (z0 + z1) / 2.0]]
        silo_face = silo_face
        boiler_opening = { x0 = c x1 = d top = HEIGHT }
        silo_grate = silo_grate silo_grate_yaw = silo_grate_yaw
        boiler_grate = [end_x, HEIGHT / 2.0, end_z - 0.025] boiler_grate_yaw = Math.pi }
}

fn slab(rect, bottom, top, color) {
    return T.position((rect[0] + rect[1]) / 2.0, (bottom + top) / 2.0, (rect[2] + rect[3]) / 2.0)
        .scale(rect[1] - rect[0], top - bottom, rect[3] - rect[2]) {
        if color {
            R.cube() { C.rgba(color[0], color[1], color[2], 1.0) }
        } else {
            Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} }
        }
    }
}

// A box turned by yaw about Y ({ position, size, yaw }).
fn turned(piece, color) {
    return T.position(piece.position[0], piece.position[1], piece.position[2]).rotation(0.0, piece.yaw, 0.0)
        .scale(piece.size[0], piece.size[1], piece.size[2]) {
        if color {
            R.cube() { C.rgba(color[0], color[1], color[2], 1.0) }
        } else {
            Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} }
        }
    }
}

// on_ground: there's ground under it to crawl on;
// false gives it a floor of its own.
export fn subway_silo_vent(plan, on_ground) {
    let zones = T { name = "subway_silo_vent_zones" }
    let room_zones = []
    for i in range(len(plan.runs)) {
        let run = plan.runs[i]
        let zone = room_box("subway_silo_vent_zone_" + i, run[0], run[1], -1.0, HEIGHT, run[2], run[3])
        zones.attach(zone.spot)
        room_zones.push(zone.zone)
    }
    let turned_stub = plan["stub_zone"]
    if turned_stub {
        let zone = Zone.cube([turned_stub.half[0], (HEIGHT + 1.0) / 2.0, turned_stub.half[1]]) { name = "subway_silo_vent_zone_stub" }
        let spot = T.position(turned_stub.at[0], (HEIGHT - 1.0) / 2.0, turned_stub.at[1]).rotation(0.0, turned_stub.yaw, 0.0) { zone }
        zones.attach(spot)
        room_zones.push(zone)
    } else {
        let s = plan.stub_rect
        let stub_zone = room_box("subway_silo_vent_zone_stub", s[0], s[1], -1.0, HEIGHT, s[2], s[3])
        zones.attach(stub_zone.spot)
        room_zones.push(stub_zone.zone)
    }
    let room = Room.region(room_zones).label("Silo vent") {
        name = "silo_vent"
        CombineMesh {
            name = "subway_silo_vent_duct"
            anime_surface()
            for wall in plan.walls { slab(wall, 0.0, HEIGHT, METAL) }
            for run in plan.runs {
                slab(run, 0.0, 0.02, FLOOR)
                slab(run, HEIGHT, HEIGHT + SKIN, METAL)
            }
            if plan["sill"] { slab(plan.sill, 0.0, 0.02, FLOOR) }
            for piece in plan.elbow { turned(piece, METAL) }
            turned(plan.elbow_floor, FLOOR)
            turned(plan.elbow_roof, METAL)
        }
        for lamp in plan.lamps {
            T.position(lamp[0], HEIGHT - 0.1, lamp[1]) {
                PL.color(0.85, 0.90, 1.0).intensity(0.5).distance(5.0)
            }
        }
    }
    let root = T {
        name = "subway_silo_vent"
        zones
        room
        for wall in plan.walls { slab(wall, 0.0, HEIGHT, null) }
        for run in plan.runs { slab(run, HEIGHT, HEIGHT + SKIN, null) }
        for piece in plan.elbow { turned(piece, null) }
        turned(plan.elbow_roof, null)
        if on_ground == false {
            for run in plan.runs { slab(run, -0.5, 0.0, null) }
            if plan["sill"] { slab(plan.sill, -0.5, 0.0, null) }
            turned(plan.elbow_base, null)
        }
    }
    return { root = root room = room grates = [
        subway_vent_grate("subway_silo_vent_grate_silo", plan.silo_grate, plan.silo_grate_yaw),
        subway_vent_grate("subway_silo_vent_grate_boiler", plan.boiler_grate, plan.boiler_grate_yaw),
    ] }
}
