import { anime_surface_definition } from "../materials/anime_surface.mms"
import { pool_tile_material } from "../materials/pool_tiles.mms"
import { ground_surface } from "../materials/ground_surfaces.mms"
import { railroad_track } from "../trains/railroad_track.mms"
import { subway_car } from "../trains/subway_car.mms"
import { fluorescent_light, cluster_light } from "../fluorescent_light.mms"
import { destroyable_boxes } from "../destroyable_boxes.mms"

// The Subway Station map's two stations (subway_loop_layout has the plan).
//
// Lower: a hall round the line's station straight, concrete walls and a
// darker concrete ceiling, a
// side platform of white tiles north of the track with a yellow caution line
// along its edge, a row of pillars, and ceiling fluorescents. A doorway at
// the platform's back wall opens on the stairwell: a flight east, a landing,
// a flight back west, arriving on the upper platform.
//
// Upper: a hall deeper in the mountain over the stairwell (railed round
// it), a tiled side platform beside a straight line along Z that crosses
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
let FLOOR_SLAB = [0.48, 0.48, 0.49]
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
// A slab [x0, x1] x [z0, z1] from y0 to y1 with a rectangular hole: four boxes.
fn holed_slab(x0, x1, z0, z1, y0, y1, hole) {
    return [
        box_span(x0, x1, y0, y1, z0, hole.z0),
        box_span(x0, x1, y0, y1, hole.z1, z1),
        box_span(x0, hole.x0, y0, y1, hole.z0, hole.z1),
        box_span(hole.x1, x1, y0, y1, hole.z0, hole.z1),
    ]
}

export fn subway_loop_stations(layout, dark) {
    // Unlit tiles 30% darker than the default, so the floor is bright only
    // under the fixtures and falls away toward the track and the tunnels.
    let tiles = pool_tile_material("middle", 0.0, 0.34)
    let concrete = ground_surface("concrete", "middle")
    let gravel = ground_surface("gravel", "middle")
    let paint = Material(anime_surface_definition("middle")).inputs({
        shade_color = [0.35, 0.32, 0.30] shade_strength = 0.7 shade_threshold = 0.15 lit_threshold = 1.0
        rim_color = [1.0, 1.0, 1.0] rim_strength = 0.0 rim_power = 4.0
    })
    let hall = layout.hall
    let platform = layout.platform
    let well = layout.stairwell
    let upper = layout.upper
    let upper_hall = upper.hall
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
    // The upper floor has its own structural layer wherever it crosses the
    // lower hall, above this separate ceiling. Neither face is duplicated.
    let ceiling_top = ceiling + Math.min(0.35, (upper.floor - ceiling) / 2.0)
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

    // ---- Upper hall.
    // The west wall is open onto the security wing's corridor.
    let wing = layout.security
    // ... and onto the tiled hallway to the washroom and pool.
    let link = wing.link
    let upper_walls = [
        box_span(upper_hall.min_x - t, upper_hall.min_x, upper.floor, upper.ceiling, upper_hall.min_z - t, link.min_z),
        box_span(upper_hall.min_x - t, upper_hall.min_x, upper.floor, upper.ceiling, link.max_z, wing.min_z),
        box_span(upper_hall.min_x - t, upper_hall.min_x, wing.ceiling, upper.ceiling, link.min_z, link.max_z),
        box_span(upper_hall.min_x - t, upper_hall.min_x, upper.floor, upper.platform_top, link.min_z, link.max_z),
        box_span(upper_hall.min_x - t, upper_hall.min_x, upper.floor, upper.ceiling, wing.max_z, upper_hall.max_z + t),
        box_span(upper_hall.min_x - t, upper_hall.min_x, wing.ceiling, upper.ceiling, wing.min_z, wing.max_z),
        box_span(upper_hall.min_x - t, upper_hall.min_x, upper.floor, upper.platform_top, wing.min_z, wing.max_z),
        box_span(upper_hall.max_x, upper_hall.max_x + t, upper.floor, upper.ceiling, upper_hall.min_z - t, upper_hall.max_z + t),
    ]
    for z in [upper_hall.max_z, upper_hall.min_z - t] {
        upper_walls.push(box_span(upper_hall.min_x, upper.tunnel_min_x, upper.floor, upper.ceiling, z, z + t))
        upper_walls.push(box_span(upper.tunnel_max_x, upper_hall.max_x, upper.floor, upper.ceiling, z, z + t))
    }
    let upper_ceiling = box_span(upper_hall.min_x - t, upper_hall.max_x + t, upper.ceiling, upper.ceiling + 1.0,
        upper_hall.min_z - t, upper_hall.max_z + t)
    let upper_slab = holed_slab(upper_hall.min_x - t, upper_hall.max_x + t, upper_hall.min_z - t, upper_hall.max_z + t,
        ceiling_top, upper.floor, hole)
    let upper_platform = holed_slab(upper_hall.min_x, upper.platform_edge, upper_hall.min_z, upper_hall.max_z,
        upper.floor, upper.platform_top, hole)
    // Railings round the stairwell, open where the second flight arrives.
    let rail_top = upper.platform_top + 1.0
    let railings = [
        box_span(hole.x0, hole.x1, upper.platform_top, rail_top, hole.z1, hole.z1 + 0.08),
        box_span(hole.x0, hole.x1, upper.platform_top, rail_top, hole.z0 - 0.08, hole.z0),
        box_span(hole.x1, hole.x1 + 0.08, upper.platform_top, rail_top, hole.z0 - 0.08, hole.z1 + 0.08),
        box_span(hole.x0 - 0.08, hole.x0, upper.platform_top, rail_top, well.near_z[0], hole.z1 + 0.08),
    ]
    // The upper line's tunnel beyond the hall each way, to its dead ends.
    let tunnel_walls = []
    let tunnel_ceilings = []
    let tunnel_floors = []
    for range_z in [[upper.min_z, upper_hall.min_z - t], [upper_hall.max_z + t, upper.max_z]] {
        let z0 = range_z[0]
        let z1 = range_z[1]
        tunnel_walls.push(box_span(upper.tunnel_min_x - t, upper.tunnel_min_x, upper.floor, upper.ceiling, z0, z1))
        tunnel_walls.push(box_span(upper.tunnel_max_x, upper.tunnel_max_x + t, upper.floor, upper.ceiling, z0, z1))
        tunnel_ceilings.push(box_span(upper.tunnel_min_x - t, upper.tunnel_max_x + t, upper.ceiling, upper.ceiling + 1.0, z0, z1))
        tunnel_floors.push(box_span(upper.tunnel_min_x - t, upper.tunnel_max_x + t, ceiling_top, upper.floor, z0, z1))
    }
    // The north end is open: the line runs on out of the mountain's back
    // (subway_back_line builds the rest of the tunnel and the portal).
    tunnel_walls.push(box_span(upper.tunnel_min_x - t, upper.tunnel_max_x + t, upper.floor, upper.ceiling, upper.max_z, upper.max_z + t))
    let line_length = upper.max_z - upper.min_z
    let line_mid = (upper.max_z + upper.min_z) / 2.0
    let bumpers = [
        box_span(upper.x - 1.0, upper.x + 1.0, upper.floor + 0.3, upper.floor + 1.3, upper.max_z - 0.6, upper.max_z),
    ]

    // ---- Lights: fluorescents (turned to run along X in the lower hall).
    // One point light per cluster, not per fixture: in the lower hall each
    // cross-row of three fixtures (5 lights, was 8 in a checkerboard); in
    // the upper hall each pair (2, was 3).
    let lights = T { name = "subway_lower_lights" }
    let upper_lights = T { name = "subway_upper_lights" }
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

    for i in range(5) {
        let fixture = fluorescent_light({ name = "subway_upper_light_" + i light = false })
        let spot = T.position(upper.platform_edge - 3.0, upper.ceiling, upper_hall.min_z + 2.5 + i * 4.5) { fixture }
        upper_lights.attach(spot)
    }
    // Between fixtures 0-1 and 3-4; fixture 2 between them gets both.
    for at in [0.5, 3.5] {
        upper_lights.attach(cluster_light("subway_upper_cluster_light_" + at,
            [upper.platform_edge - 3.0, upper.ceiling, upper_hall.min_z + 2.5 + at * 4.5], 3.0, 13.0))
    }
    // A light near the south end only: toward the back the tunnel is dark
    // until the portal's daylight.
    for z in [upper.max_z - 8.0] {
        let fixture = fluorescent_light({ name = "subway_upper_tunnel_light_" + z intensity = 1.2 distance = 14.0 })
        let spot = T.position(upper.x, upper.ceiling, z) { fixture }
        upper_lights.attach(spot)
    }

    let parked = subway_car({ name = "subway_upper_parked_car" })
    let parked_spot = T.position(upper.x, upper.rail_y, (upper_hall.min_z + upper_hall.max_z) / 2.0) { parked.root }
    let upper_track = T.position(upper.x, 0.0, line_mid) {
        railroad_track("subway_upper_track", line_length, layout.gauge, 0.7, upper.rail_y,
            [0.27, 0.25, 0.23], [0.55, 0.57, 0.60], dark)
    }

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
    let upper_part = T {
        name = "subway_upper_station"
        destroyable_boxes("subway_upper_walls", upper_walls, WALL, concrete.material, concrete.uri, 2.0, WALL_DAMAGE)
        destroyable_boxes("subway_upper_ceiling", [upper_ceiling], CEILING, concrete.material, concrete.uri, 2.0, CEILING_DAMAGE)
        destroyable_boxes("subway_upper_tunnel_walls", tunnel_walls, WALL, concrete.material, concrete.uri, 2.0, WALL_DAMAGE)
        destroyable_boxes("subway_upper_tunnel_ceilings", tunnel_ceilings, CEILING, concrete.material, concrete.uri, 2.0, CEILING_DAMAGE)
        destroyable_boxes("subway_upper_tunnel_floors", tunnel_floors, FLOOR_SLAB, concrete.material, concrete.uri, 2.0, FLOOR_DAMAGE)
        CombineMesh {
            name = "subway_upper_railings"
            concrete.material
            Texture.with_uri(concrete.uri)
            TextureFiltering.linear()
            for part in railings { cube(part, [0.50, 0.51, 0.53]) }
        }
        destroyable_boxes("subway_upper_slab", upper_slab, FLOOR_SLAB, concrete.material, concrete.uri, 2.0, FLOOR_DAMAGE)
        destroyable_boxes("subway_upper_platform", upper_platform, TILE_COLOR, tiles, TILES, 2.0, FLOOR_DAMAGE)
        CombineMesh {
            name = "subway_upper_caution_lines"
            paint
            cube(box_span(upper.platform_edge - 0.4, upper.platform_edge - 0.1, upper.platform_top, upper.platform_top + 0.006,
                upper_hall.min_z, upper_hall.max_z), CAUTION)
            for part in bumpers { cube(part, CAUTION) }
        }
        CombineMesh {
            name = "subway_upper_ballast"
            gravel.material
            Texture.with_uri(gravel.uri)
            TextureFiltering.linear()
            cube(box_span(upper.x - 1.6, upper.x + 1.6, upper.floor, upper.floor + layout.ballast_top, upper.min_z, upper.max_z),
                [0.78, 0.77, 0.75])
        }
        upper_track
        parked_spot
        upper_lights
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
        upper_part
        well
        // Collision.
        for part in railings { solid(part) }
        for part in fine_steps { glide_solid(part) }
        for part in steps { tread_solid(part) }
    }
    return { root = root lower = lower upper = upper_part stairwell = well }
}
