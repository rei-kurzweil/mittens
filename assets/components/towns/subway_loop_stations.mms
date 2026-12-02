import { anime_surface_definition } from "../materials/anime_surface.mms"
import { pool_tile_material } from "../materials/pool_tiles.mms"
import { ground_surface } from "../materials/ground_surfaces.mms"
import { railroad_track } from "../trains/railroad_track.mms"
import { subway_car } from "../trains/subway_car.mms"
import { fluorescent_light } from "../fluorescent_light.mms"

// The Subway Station map's two stations (subway_loop_layout has the plan).
//
// Lower: a hall across the loop at the station angle, dark walls and
// ceiling, an island platform of white tiles between the tracks with a
// yellow caution line along both edges, two rows of pillars, and ceiling
// fluorescents. From the platform's middle a stair climbs along +X through
// the ceiling.
//
// Upper: a hall over the lower one; the stair arrives on its tiled side
// platform (railed round the stairwell). Beside it a straight line runs
// along Z, under the lower line, into a tunnel each way that ends in a
// buffer stop (dead ends for now). A subway car stands at the platform.
//
// dark: the walls' material (subway_loop_terrain's subway_dark_surface()).
// Returns { root }.

let TILES = "assets/textures/pool/white-tiles-surface.png"
let CAUTION = [1.0, 0.80, 0.08]
let WALL = [0.30, 0.31, 0.33]
let TILE_COLOR = [0.92, 0.92, 0.90]
let STEP_COLOR = [0.62, 0.62, 0.62]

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
fn ring_piece(angle, radius, width, y0, y1, chord, color) {
    return T.rotation(0.0, angle, 0.0) {
        T.position(radius, (y0 + y1) / 2.0, 0.0).scale(width, y1 - y0, chord) {
            R.cube() { C.rgba(color[0], color[1], color[2], 1.0) }
        }
    }
}
fn ring_solid(angle, radius, width, y0, y1, chord) {
    return T.rotation(0.0, angle, 0.0) {
        T.position(radius, (y0 + y1) / 2.0, 0.0).scale(width, y1 - y0, chord) {
            Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} }
        }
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
    let tiles = pool_tile_material("middle", 0.0)
    let gravel = ground_surface("gravel", "middle")
    let paint = Material(anime_surface_definition("middle")).inputs({
        shade_color = [0.35, 0.32, 0.30] shade_strength = 0.7 shade_threshold = 0.15 lit_threshold = 1.0
        rim_color = [1.0, 1.0, 1.0] rim_strength = 0.0 rim_power = 4.0
    })
    let hall = layout.hall
    let platform = layout.platform
    let stairs = layout.stairs
    let upper = layout.upper
    let tunnel = layout.tunnel
    let station = layout.station_angle
    let r_mid = (platform.inner + platform.outer) / 2.0
    let t = 0.3

    // The stairwell through the slab and the upper platform.
    let stair_top_x = stairs.foot_x + stairs.run
    let hole = { x0 = stairs.foot_x x1 = stair_top_x z0 = stairs.z - stairs.width / 2.0 - 0.1 z1 = stairs.z + stairs.width / 2.0 + 0.1 }

    // ---- Lower hall: walls, the slab over it (the upper floor), platform.
    let lower_walls = [
        box_span(hall.min_x - t, hall.max_x + t, 0.0, tunnel.height, hall.max_z, hall.max_z + t),
        box_span(hall.min_x - t, hall.max_x + t, 0.0, tunnel.height, hall.min_z - t, hall.min_z),
    ]
    // The side walls close the hall either side of the tunnel's opening.
    let opening_near = -Math.sqrt(tunnel.inner * tunnel.inner - hall.max_x * hall.max_x)
    let opening_far = -Math.sqrt(tunnel.outer * tunnel.outer - hall.max_x * hall.max_x)
    for side in [-1.0, 1.0] {
        let x0 = hall.max_x
        if side < 0.0 { x0 = hall.min_x - t }
        lower_walls.push(box_span(x0, x0 + t, 0.0, tunnel.height, hall.min_z, opening_far - 0.1))
        lower_walls.push(box_span(x0, x0 + t, 0.0, tunnel.height, opening_near + 0.1, hall.max_z))
    }
    let slab = holed_slab(hall.min_x - t, hall.max_x + t, hall.min_z - t, hall.max_z + t, tunnel.height, upper.floor, hole)

    // The platform: chords round the station angle between the tracks.
    let half_angle = Math.atan2(platform.half_x, Math.sqrt(r_mid * r_mid - platform.half_x * platform.half_x))
    let count = Math.floor(2.0 * half_angle * r_mid / 1.5) + 1
    let step = 2.0 * half_angle / count
    let platform_angles = []
    for i in range(count) { platform_angles.push(station - half_angle + (i + 0.5) * step) }
    let platform_width = platform.outer - platform.inner
    let platform_chord = 2.0 * platform.outer * Math.sin(step / 2.0) + 0.04
    // Pillars in two rows, 6 m apart along the platform.
    let pillar_rows = [platform.inner + 2.0, platform.outer - 2.0]
    let pillar_angles = []
    for k in [-2.0, -1.0, 0.0, 1.0, 2.0] { pillar_angles.push(station + k * 6.0 / r_mid) }

    // ---- Stairs: 5 fine collision rises per visible step (as ship_stairs),
    // and a solid side wall either side up to a metre over each step.
    let rise = upper.platform_top - platform.top
    let step_rise = rise / stairs.steps
    let step_run = stairs.run / stairs.steps
    let fine = stairs.steps * 5

    // ---- Upper hall.
    let upper_walls = [
        box_span(hall.min_x - t, hall.min_x, upper.floor, upper.ceiling, hall.min_z - t, hall.max_z + t),
        box_span(hall.max_x, hall.max_x + t, upper.floor, upper.ceiling, hall.min_z - t, hall.max_z + t),
    ]
    for z in [hall.max_z, hall.min_z - t] {
        upper_walls.push(box_span(hall.min_x, upper.tunnel_min_x, upper.floor, upper.ceiling, z, z + t))
        upper_walls.push(box_span(upper.tunnel_max_x, hall.max_x, upper.floor, upper.ceiling, z, z + t))
    }
    let upper_ceiling = box_span(hall.min_x - t, hall.max_x + t, upper.ceiling, upper.ceiling + 1.0, hall.min_z - t, hall.max_z + t)
    let upper_platform = holed_slab(hall.min_x, upper.platform_edge, hall.min_z, hall.max_z, upper.floor, upper.platform_top, hole)
    // Railings round the stairwell on the upper platform (the stair arrives
    // at its +X end, which stays open).
    let rail_top = upper.platform_top + 1.0
    let railings = [
        box_span(hole.x0, hole.x1, upper.platform_top, rail_top, hole.z0 - 0.08, hole.z0),
        box_span(hole.x0, hole.x1, upper.platform_top, rail_top, hole.z1, hole.z1 + 0.08),
        box_span(hole.x0 - 0.08, hole.x0, upper.platform_top, rail_top, hole.z0 - 0.08, hole.z1 + 0.08),
    ]
    // The upper line's tunnel beyond the hall each way, to its dead ends.
    let tunnel_parts = []
    for range_z in [[upper.min_z, hall.min_z - t], [hall.max_z + t, upper.max_z]] {
        let z0 = range_z[0]
        let z1 = range_z[1]
        tunnel_parts.push(box_span(upper.tunnel_min_x - t, upper.tunnel_min_x, upper.floor, upper.ceiling, z0, z1))
        tunnel_parts.push(box_span(upper.tunnel_max_x, upper.tunnel_max_x + t, upper.floor, upper.ceiling, z0, z1))
        tunnel_parts.push(box_span(upper.tunnel_min_x - t, upper.tunnel_max_x + t, upper.ceiling, upper.ceiling + 1.0, z0, z1))
        tunnel_parts.push(box_span(upper.tunnel_min_x - t, upper.tunnel_max_x + t, tunnel.height, upper.floor, z0, z1))
    }
    tunnel_parts.push(box_span(upper.tunnel_min_x - t, upper.tunnel_max_x + t, upper.floor, upper.ceiling, upper.min_z - t, upper.min_z))
    tunnel_parts.push(box_span(upper.tunnel_min_x - t, upper.tunnel_max_x + t, upper.floor, upper.ceiling, upper.max_z, upper.max_z + t))
    let line_length = upper.max_z - upper.min_z
    let line_mid = (upper.max_z + upper.min_z) / 2.0
    let bumpers = [
        box_span(upper.x - 1.0, upper.x + 1.0, upper.floor + 0.3, upper.floor + 1.3, upper.min_z, upper.min_z + 0.6),
        box_span(upper.x - 1.0, upper.x + 1.0, upper.floor + 0.3, upper.floor + 1.3, upper.max_z - 0.6, upper.max_z),
    ]

    // ---- Lights: fluorescents on both ceilings, a lamp in every other one.
    let lights = T { name = "subway_station_lights" }
    let fixture_index = 0
    for row in pillar_rows {
        for i in range(6) {
            let angle = station + (i - 2.5) * 6.0 / r_mid
            let lit = fixture_index % 2 == 0
            let fixture = fluorescent_light({ name = "subway_lower_light_" + fixture_index
                light = lit intensity = 2.4 distance = 11.0 })
            fixture_index = fixture_index + 1
            let spot = T.rotation(0.0, angle, 0.0) { T.position(row, tunnel.height, 0.0) { fixture } }
            lights.attach(spot)
        }
    }
    for i in range(6) {
        let lit = i % 2 == 0
        let fixture = fluorescent_light({ name = "subway_upper_light_" + i light = lit intensity = 2.4 distance = 11.0 })
        let spot = T.position(upper.platform_edge - 3.0, upper.ceiling, hall.min_z + 2.5 + i * 5.0) { fixture }
        lights.attach(spot)
    }
    for z in [upper.min_z + 8.0, upper.max_z - 8.0] {
        let fixture = fluorescent_light({ name = "subway_upper_tunnel_light_" + z intensity = 1.2 distance = 14.0 })
        let spot = T.position(upper.x, upper.ceiling, z) { fixture }
        lights.attach(spot)
    }

    let parked = subway_car({ name = "subway_upper_parked_car" })
    let parked_spot = T.position(upper.x, upper.rail_y, line_mid + 2.0) { parked.root }
    let upper_track = T.position(upper.x, 0.0, line_mid) {
        railroad_track("subway_upper_track", line_length, layout.gauge, 0.7, upper.rail_y,
            [0.27, 0.25, 0.23], [0.55, 0.57, 0.60], dark)
    }

    let root = T {
        name = "subway_loop_stations"
        CombineMesh {
            name = "subway_station_walls"
            dark
            for part in lower_walls { cube(part, WALL) }
            for part in slab { cube(part, WALL) }
            for part in upper_walls { cube(part, WALL) }
            cube(upper_ceiling, WALL)
            for part in tunnel_parts { cube(part, WALL) }
            for row in pillar_rows {
                for angle in pillar_angles { ring_piece(angle, row, 0.5, platform.top, tunnel.height, 0.5, [0.42, 0.43, 0.45]) }
            }
            for part in railings { cube(part, [0.50, 0.51, 0.53]) }
        }
        CombineMesh {
            name = "subway_platform_tiles"
            tiles
            Texture.with_uri(TILES)
            TextureFiltering.linear()
            for angle in platform_angles {
                ring_piece(angle, r_mid, platform_width, 0.0, platform.top, platform_chord, TILE_COLOR)
            }
            for part in upper_platform { cube(part, TILE_COLOR) }
        }
        CombineMesh {
            name = "subway_caution_lines"
            paint
            for angle in platform_angles {
                ring_piece(angle, platform.inner + 0.25, 0.3, platform.top, platform.top + 0.006, platform_chord, CAUTION)
                ring_piece(angle, platform.outer - 0.25, 0.3, platform.top, platform.top + 0.006, platform_chord, CAUTION)
            }
            cube(box_span(upper.platform_edge - 0.4, upper.platform_edge - 0.1, upper.platform_top, upper.platform_top + 0.006,
                hall.min_z, hall.max_z), CAUTION)
            for part in bumpers { cube(part, CAUTION) }
        }
        CombineMesh {
            name = "subway_stairs"
            paint
            for i in range(stairs.steps) {
                let height = (i + 1) * step_rise
                let x = stairs.foot_x + (i + 0.5) * step_run
                cube(box_span(x - step_run / 2.0, x + step_run / 2.0, platform.top, platform.top + height,
                    stairs.z - stairs.width / 2.0, stairs.z + stairs.width / 2.0), STEP_COLOR)
                cube(box_span(x - step_run / 2.0, x - step_run / 2.0 + 0.04, platform.top + height, platform.top + height + 0.004,
                    stairs.z - stairs.width / 2.0, stairs.z + stairs.width / 2.0), CAUTION)
                for side in [-1.0, 1.0] {
                    let z = stairs.z + side * (stairs.width / 2.0 + 0.05)
                    cube(box_span(x - step_run / 2.0, x + step_run / 2.0, platform.top, platform.top + height + 1.0,
                        z - 0.05, z + 0.05), WALL)
                }
            }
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
        lights
        // Collision.
        for part in lower_walls { solid(part) }
        for part in slab { solid(part) }
        for part in upper_walls { solid(part) }
        for part in tunnel_parts { solid(part) }
        for part in upper_platform { solid(part) }
        for part in railings { solid(part) }
        for angle in platform_angles { ring_solid(angle, r_mid, platform_width, 0.0, platform.top, platform_chord) }
        for row in pillar_rows {
            for angle in pillar_angles { ring_solid(angle, row, 0.5, platform.top, tunnel.height, 0.5) }
        }
        for i in range(fine) {
            let height = (i + 1) * rise / fine
            solid(box_span(stairs.foot_x + i * stairs.run / fine, stairs.foot_x + (i + 1) * stairs.run / fine,
                platform.top, platform.top + height, stairs.z - stairs.width / 2.0, stairs.z + stairs.width / 2.0))
        }
        for i in range(stairs.steps) {
            for side in [-1.0, 1.0] {
                let z = stairs.z + side * (stairs.width / 2.0 + 0.05)
                let x = stairs.foot_x + (i + 0.5) * step_run
                solid(box_span(x - step_run / 2.0, x + step_run / 2.0, platform.top, platform.top + (i + 1) * step_rise + 1.0,
                    z - 0.05, z + 0.05))
            }
        }
    }
    return { root = root }
}
