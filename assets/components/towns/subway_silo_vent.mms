import { anime_surface } from "../materials/anime_surface.mms"
import { room_box } from "../room_graph.mms"
import { subway_vent_grate } from "./subway_vent_grate.mms"

let WIDTH = 0.8
let HEIGHT = 0.7
let SKIN = 0.1
let METAL = [0.46, 0.48, 0.50]
let FLOOR = [0.30, 0.31, 0.33]

// Leave the silo on the east, skirt the security duct on its west and north,
// then turn into the boiler's north wall, between the tanks.
export fn subway_silo_vent_plan(layout) {
    let silo = layout.silo
    let boiler = layout.boiler.room
    let dz = silo.vent_z - silo.z
    let start_x = silo.x + Math.sqrt(silo.radius * silo.radius - dz * dz)
    let a = silo.vent_z - WIDTH / 2.0
    let b = a + WIDTH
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
        [start_x, x1 + SKIN, a - SKIN, a],
        [start_x, x0, b, b + SKIN],
        [x0 - SKIN, x0, b, z1 + SKIN],
        [x1, x1 + SKIN, a, z0],
        [x0, d + SKIN, z1, z1 + SKIN],
        [x1, c, z0 - SKIN, z0],
        [c - SKIN, c, end_z, z0],
        [d, d + SKIN, end_z, z1],
    ]
    let volumes = []
    for run in runs {
        volumes.push([run[0] - 0.16, run[1] + 0.16, 0.0, HEIGHT + 0.22, run[2] - 0.16, run[3] + 0.16])
    }
    return { runs = runs walls = walls volumes = volumes
        silo_opening = { z0 = a z1 = b top = HEIGHT }
        boiler_opening = { x0 = c x1 = d top = HEIGHT }
        silo_grate = [start_x - 0.025, HEIGHT / 2.0, silo.vent_z]
        boiler_grate = [end_x, HEIGHT / 2.0, end_z - 0.025] }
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

export fn subway_silo_vent(plan) {
    let zones = T { name = "subway_silo_vent_zones" }
    let room_zones = []
    for i in range(len(plan.runs)) {
        let run = plan.runs[i]
        let zone = room_box("subway_silo_vent_zone_" + i, run[0], run[1], -1.0, HEIGHT, run[2], run[3])
        zones.attach(zone.spot)
        room_zones.push(zone.zone)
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
        }
        for i in [1, 2] {
            let run = plan.runs[i]
            T.position((run[0] + run[1]) / 2.0, HEIGHT - 0.1, (run[2] + run[3]) / 2.0) {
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
    }
    return { root = root room = room grates = [
        subway_vent_grate("subway_silo_vent_grate_silo", plan.silo_grate, -Math.pi / 2.0),
        subway_vent_grate("subway_silo_vent_grate_boiler", plan.boiler_grate, Math.pi),
    ] }
}
