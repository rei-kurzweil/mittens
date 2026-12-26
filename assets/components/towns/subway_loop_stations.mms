import { anime_surface_definition } from "../materials/anime_surface.mms"
import { pool_tile_material } from "../materials/pool_tiles.mms"
import { ground_surface } from "../materials/ground_surfaces.mms"
import { fluorescent_light, cluster_light } from "../fluorescent_light.mms"
import { destroyable_boxes } from "../destroyable_boxes.mms"
import { subway_upper_station, subway_upper_underside } from "./subway_upper_station.mms"

// The Subway Station map's two stations (subway_loop_layout has the plan).
//
// Lower: a hall round the line's station straight, concrete walls and a
// darker concrete ceiling, a
// side platform of white tiles north of the track with a yellow caution line
// along its edge, a row of pillars, and ceiling fluorescents. A doorway at
// the platform's back wall opens on the stairwell: a flight east, a landing,
// a flight back west, arriving on the upper platform.
//
// Upper (subway_upper_station.mms): a hall deeper in the mountain over the
// stairwell (railed round it), a tiled side platform beside a straight line
// along Z that crosses
// above the lower line and runs into a tunnel each way to a buffer stop
// (dead ends for now). A subway car stands at the platform.
//
// dark: the walls' material (subway_loop_terrain's subway_dark_surface()).
// Walls, pillars and ceilings carve readily. Floors and landings have a
// higher threshold to keep walking routes usable during a firefight.
//
// Returns { root, lower, upper, stairwell }: attach root; lower, upper and
// stairwell are the views to switch with set_rendered. Their collision
// stays active when hidden.

let TILES = "assets/textures/pool/white-tiles-surface.png"
let CAUTION = [1.0, 0.80, 0.08]
// Concrete (subway_loop_terrain's concrete surface), lighter walls than
// ceilings so the two read apart; slab edges between.
let WALL = [0.62, 0.62, 0.61]
let CEILING = [0.22, 0.23, 0.25]
let TILE_COLOR = [0.92, 0.92, 0.90]
let STEP_COLOR = [0.62, 0.62, 0.62]
let WALL_DAMAGE = 2.0
let CEILING_DAMAGE = 3.0
let FLOOR_DAMAGE = 24.0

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
// A stair's two collisions: fine rises the capsule glides up, which feet
// ignore, and the drawn steps, which only feet stand on.
fn glide_solid(part) {
    return T.position(part.position[0], part.position[1], part.position[2]).scale(part.size[0], part.size[1], part.size[2]) {
        Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85).movement_only() {} }
    }
}
fn tread_solid(part) {
    return T.position(part.position[0], part.position[1], part.position[2]).scale(part.size[0], part.size[1], part.size[2]) {
        Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().support_only() {} }
    }
}
export fn subway_loop_stations(layout, dark) {
    // Unlit tiles 30% darker than the default, so the floor is bright only
    // under the fixtures and falls away toward the track and the tunnels.
    let tiles = pool_tile_material("middle", 0.0, 0.34)
    let concrete = ground_surface("concrete", "middle")
    let paint = Material(anime_surface_definition("middle")).inputs({
        shade_color = [0.35, 0.32, 0.30] shade_strength = 0.7 shade_threshold = 0.15 lit_threshold = 1.0
        rim_color = [1.0, 1.0, 1.0] rim_strength = 0.0 rim_power = 4.0
    })
    let hall = layout.hall
    let platform = layout.platform
    let well = layout.stairwell
    let upper = layout.upper
    let tunnel = layout.tunnel
    let track_z = layout.straight_z
    let w = tunnel.half_width
    let t = 0.3
    let ceiling = tunnel.height

    // ---- Lower hall: walls (the ends open for the track), its ceiling
    // slab, the platform and its pillars.
    let lower_walls = [
        box_span(hall.min_x - t, hall.max_x + t, 0.0, ceiling, hall.max_z, hall.max_z + t),
        // The back wall, open at the stairwell's door.
        box_span(hall.min_x - t, well.min_x, 0.0, ceiling, hall.min_z - t, hall.min_z),
        box_span(well.foot_x, hall.max_x + t, 0.0, ceiling, hall.min_z - t, hall.min_z),
        box_span(well.min_x, well.foot_x, platform.top + 2.6, ceiling, hall.min_z - t, hall.min_z),
    ]
    for x0 in [hall.min_x - t, hall.max_x] {
        lower_walls.push(box_span(x0, x0 + t, 0.0, ceiling, hall.min_z, track_z - w))
        lower_walls.push(box_span(x0, x0 + t, 0.0, ceiling, track_z + w, hall.max_z))
    }
    // The upper floor has its own structural layer above this separate
    // ceiling. Neither face is duplicated.
    let ceiling_top = subway_upper_underside(layout)
    let lower_ceiling = box_span(hall.min_x - t, hall.max_x + t, ceiling, ceiling_top, hall.min_z - t, hall.max_z + t)
    let platform_box = box_span(platform.min_x, platform.max_x, 0.0, platform.top, platform.min_z, platform.edge_z)
    let pillar_z = (platform.min_z + platform.edge_z) / 2.0 + 0.5
    let pillars = []
    for i in range(7) {
        let x = -18.0 + i * 6.0
        pillars.push(box_span(x - 0.25, x + 0.25, platform.top, ceiling, pillar_z - 0.25, pillar_z + 0.25))
    }

    // ---- The stairwell: walls round it up to the upper floor, its floor at
    // the platform's height, two flights and the landing. Each flight has
    // five fine collision rises per visible step (as ship_stairs) and walls
    // either side a metre over its steps.
    let flight_rise = (upper.platform_top - platform.top) / 2.0
    let landing_top = platform.top + flight_rise
    // They stop under the upper hall's slab (which covers them), so none
    // shares a face with the edge of the slab's hole.
    let well_walls = [
        box_span(well.min_x - t, well.min_x, 0.0, tunnel.height, well.min_z - t, well.max_z),
        box_span(well.max_x, well.max_x + t, 0.0, tunnel.height, well.min_z - t, well.max_z),
        box_span(well.min_x - t, well.max_x + t, 0.0, tunnel.height, well.min_z - t, well.min_z),
    ]
    let well_floor = box_span(well.min_x, well.max_x, 0.0, platform.top, well.min_z, well.max_z)
    let landing = box_span(well.landing_x, well.max_x, platform.top, landing_top, well.min_z, well.max_z)
    // Flight 1 climbs +X from foot_x; flight 2 climbs -X from landing_x.
    let flights = [
        { z = well.near_z start_x = well.foot_x direction = 1.0 base = platform.top },
        { z = well.far_z start_x = well.landing_x direction = -1.0 base = landing_top },
    ]
    let steps = []
    let step_walls = []
    let fine_steps = []
    for flight in flights {
        for i in range(well.steps) {
            let x0 = flight.start_x + flight.direction * i * well.step_run
            let x1 = x0 + flight.direction * well.step_run
            let lo = x0
            let hi = x1
            if x1 < x0 {
                lo = x1
                hi = x0
            }
            let height = flight.base + (i + 1) * well.step_rise
            steps.push(box_span(lo, hi, platform.top, height, flight.z[0], flight.z[1]))
            // Walls either side (the first flight's north side is the
            // hall's back wall).
            step_walls.push(box_span(lo, hi, platform.top, height + 1.0, flight.z[0] - 0.1, flight.z[0]))
            if flight.direction < 0.0 {
                step_walls.push(box_span(lo, hi, platform.top, height + 1.0, flight.z[1], flight.z[1] + 0.1))
            }
            for k in range(5) {
                let f0 = flight.start_x + flight.direction * (i + k / 5.0) * well.step_run
                let f1 = f0 + flight.direction * well.step_run / 5.0
                let flo = f0
                let fhi = f1
                if f1 < f0 {
                    flo = f1
                    fhi = f0
                }
                fine_steps.push(box_span(flo, fhi, platform.top, flight.base + (i + (k + 1) / 5.0) * well.step_rise,
                    flight.z[0], flight.z[1]))
            }
        }
    }
    // The hole over the flights and landing, in the upper floor. Its south
    // edge is the back of the second flight's outer wall, which rises
    // through it, so the two never share a face.
    let hole = { x0 = well.foot_x x1 = well.max_x z0 = well.far_z[0] - 0.1 z1 = well.max_z }

    // ---- Lights: fluorescents (turned to run along X in the lower hall).
    // One point light per cluster, not per fixture: in the lower hall each
    // cross-row of three fixtures (5 lights, was 8 in a checkerboard).
    let lights = T { name = "subway_lower_lights" }
    let fixture_index = 0
    let rows_z = [track_z - 1.5, pillar_z - 2.5, pillar_z + 2.5]
    for z in rows_z {
        for i in range(5) {
            let fixture = fluorescent_light({ name = "subway_lower_light_" + fixture_index light = false })
            fixture_index = fixture_index + 1
            let spot = T.position(-20.0 + i * 10.0, ceiling, z).rotation(0.0, Math.pi / 2.0, 0.0) { fixture }
            lights.attach(spot)
        }
    }
    let rows_mid_z = (rows_z[0] + rows_z[1] + rows_z[2]) / 3.0
    for i in range(5) {
        lights.attach(cluster_light("subway_lower_cluster_light_" + i, [-20.0 + i * 10.0, ceiling, rows_mid_z], 3.4, 13.0))
    }
    let well_light = fluorescent_light({ name = "subway_stairwell_light" intensity = 2.0 distance = 9.0 })
    let well_light_spot = T.position((well.min_x + well.foot_x) / 2.0, upper.floor, (well.min_z + well.max_z) / 2.0) { well_light }

    // The upper hall, railed round the hole open where the second flight
    // arrives. Its line runs on north out of the mountain's back
    // (subway_back_line builds the rest of the tunnel and the portal).
    let upper_station = subway_upper_station(layout, dark, { hole = hole arrival_z = well.near_z[0] })

    // Drawn in three parts so each floor can be drawn or not
    // (T.set_rendered): the lower hall, the upper hall with its line, and
    // the stairwell between them. Collision stays with the root.
    let lower = T {
        name = "subway_lower_station"
        destroyable_boxes("subway_lower_walls", lower_walls, WALL, concrete.material, concrete.uri, 2.0, WALL_DAMAGE)
        destroyable_boxes("subway_lower_ceiling_slab", [lower_ceiling], CEILING, concrete.material, concrete.uri, 2.0, CEILING_DAMAGE)
        destroyable_boxes("subway_lower_pillars", pillars, [0.42, 0.43, 0.45], concrete.material, concrete.uri, 1.0, WALL_DAMAGE)
        destroyable_boxes("subway_lower_platform", [platform_box], TILE_COLOR, tiles, TILES, 2.0, FLOOR_DAMAGE)
        CombineMesh {
            name = "subway_lower_caution_line"
            paint
            cube(box_span(platform.min_x, platform.max_x, platform.top, platform.top + 0.006,
                platform.edge_z - 0.4, platform.edge_z - 0.1), CAUTION)
        }
        lights
    }
    // The stairwell's drawing, a view of its own (its collision stays with
    // the root).
    let well = T {
        name = "subway_stairwell"
        destroyable_boxes("subway_stairwell_walls", well_walls, WALL, concrete.material, concrete.uri, 2.0, WALL_DAMAGE)
        destroyable_boxes("subway_stairwell_step_walls", step_walls, WALL, concrete.material, concrete.uri, 1.0, WALL_DAMAGE)
        destroyable_boxes("subway_stairwell_floor", [well_floor], TILE_COLOR, tiles, TILES, 2.0, FLOOR_DAMAGE)
        destroyable_boxes("subway_stairwell_landing", [landing], STEP_COLOR, paint, null, 2.0, FLOOR_DAMAGE)
        CombineMesh {
            name = "subway_stairs"
            paint
            for part in steps { cube(part, STEP_COLOR) }
        }
        well_light_spot
    }
    let root = T {
        name = "subway_loop_stations"
        lower
        upper_station.view
        upper_station.railings
        well
        // Collision.
        for part in fine_steps { glide_solid(part) }
        for part in steps { tread_solid(part) }
    }
    return { root = root lower = lower upper = upper_station.view stairwell = well }
}
