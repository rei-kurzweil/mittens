import { anime_surface_definition } from "../materials/anime_surface.mms"
import { pool_tile_material } from "../materials/pool_tiles.mms"
import { ground_surface } from "../materials/ground_surfaces.mms"
import { railroad_track } from "../trains/railroad_track.mms"
import { subway_car } from "../trains/subway_car.mms"
import { fluorescent_light, cluster_light } from "../fluorescent_light.mms"
import { destroyable_boxes } from "../destroyable_boxes.mms"

// The Subway Station's upper station (subway_loop_layout's upper), also Line
// 1's hall up the stairs from Bloor-Yonge: a tiled side platform beside a
// straight line along Z, a parked car on it and a tunnel each way, its -X
// wall open onto the security corridor and the tiled hallway. Stairs come up
// through a hole in its floor.
//
// options: hole ({ x0, x1, z0, z1 }: railed on three sides, the stairs
// arriving at its -X end), arrival_z (optional: rail that end too, from here
// to z1), closed (optional: wall off the tunnel's -Z end, which is otherwise
// open for the line to run on).
// Returns { view (its drawing, for set_rendered, with the carvable parts'
// collision), railings (the railings' collision) }: attach both.
type SubwayUpperStationOptions = { hole: any, arrival_z?: f32, closed?: bool }

let TILES = "assets/textures/pool/white-tiles-surface.png"
let CAUTION = [1.0, 0.80, 0.08]
let WALL = [0.62, 0.62, 0.61]
let CEILING = [0.22, 0.23, 0.25]
let FLOOR_SLAB = [0.48, 0.48, 0.49]
let TILE_COLOR = [0.92, 0.92, 0.90]
let WALL_DAMAGE = 2.0
let CEILING_DAMAGE = 3.0
let FLOOR_DAMAGE = 24.0

fn box_span(x0: f32, x1: f32, y0: f32, y1: f32, z0: f32, z1: f32) -> any {
    return { position = [(x0 + x1) / 2.0, (y0 + y1) / 2.0, (z0 + z1) / 2.0] size = [x1 - x0, y1 - y0, z1 - z0] }
}
fn cube(part: any, color: vec3) -> any {
    return T.position(part.position[0], part.position[1], part.position[2]).scale(part.size[0], part.size[1], part.size[2]) {
        R.cube() { C.rgba(color[0], color[1], color[2], 1.0) }
    }
}
fn solid(part: any) -> any {
    return T.position(part.position[0], part.position[1], part.position[2]).scale(part.size[0], part.size[1], part.size[2]) {
        Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} }
    }
}
// A slab [x0, x1] x [z0, z1] from y0 to y1 with a rectangular hole: four boxes.
fn holed_slab(x0: f32, x1: f32, z0: f32, z1: f32, y0: f32, y1: f32, hole: any) -> any {
    return [
        box_span(x0, x1, y0, y1, z0, hole.z0),
        box_span(x0, x1, y0, y1, hole.z1, z1),
        box_span(x0, hole.x0, y0, y1, hole.z0, hole.z1),
        box_span(hole.x1, x1, y0, y1, hole.z0, hole.z1),
    ]
}

// The underside of its floor slab: a layer of its own above the lower
// hall's ceiling, so neither face is duplicated.
export fn subway_upper_underside(layout: any) -> f32 {
    let ceiling = layout.tunnel.height
    return ceiling + Math.min(0.35, (layout.upper.floor - ceiling) / 2.0)
}

export fn subway_upper_station(layout: any, dark: any, options: SubwayUpperStationOptions) -> any {
    // Unlit tiles 30% darker than the default, as the lower station's.
    let tiles = pool_tile_material("middle", 0.0, 0.34)
    let concrete = ground_surface("concrete", "middle")
    let gravel = ground_surface("gravel", "middle")
    let paint = Material(anime_surface_definition("middle")).inputs({
        shade_color = [0.35, 0.32, 0.30] shade_strength = 0.7 shade_threshold = 0.15 lit_threshold = 1.0
        rim_color = [1.0, 1.0, 1.0] rim_strength = 0.0 rim_power = 4.0
    })
    let upper = layout.upper
    let upper_hall = upper.hall
    let hole = options.hole
    let t = 0.3
    let ceiling_top = subway_upper_underside(layout)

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
    // Railings round the stairwell, open where the stairs arrive (at the
    // hole's -X end, all of it or up to arrival_z).
    let rail_top = upper.platform_top + 1.0
    let railings = [
        box_span(hole.x0, hole.x1, upper.platform_top, rail_top, hole.z1, hole.z1 + 0.08),
        box_span(hole.x0, hole.x1, upper.platform_top, rail_top, hole.z0 - 0.08, hole.z0),
        box_span(hole.x1, hole.x1 + 0.08, upper.platform_top, rail_top, hole.z0 - 0.08, hole.z1 + 0.08),
    ]
    if options["arrival_z"] != null {
        railings.push(box_span(hole.x0 - 0.08, hole.x0, upper.platform_top, rail_top, options.arrival_z, hole.z1 + 0.08))
    }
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
    tunnel_walls.push(box_span(upper.tunnel_min_x - t, upper.tunnel_max_x + t, upper.floor, upper.ceiling, upper.max_z, upper.max_z + t))
    if options["closed"] == true {
        tunnel_walls.push(box_span(upper.tunnel_min_x - t, upper.tunnel_max_x + t, upper.floor, upper.ceiling, upper.min_z - t, upper.min_z))
    }
    let line_length = upper.max_z - upper.min_z
    let line_mid = (upper.max_z + upper.min_z) / 2.0
    let bumpers = [
        box_span(upper.x - 1.0, upper.x + 1.0, upper.floor + 0.3, upper.floor + 1.3, upper.max_z - 0.6, upper.max_z),
    ]

    // ---- Lights: fluorescents, one point light per pair.
    let upper_lights = T { name = "subway_upper_lights" }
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

    let view = T {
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
    let railing_solids = T {
        name = "subway_upper_railing_solids"
        for part in railings { solid(part) }
    }
    return { view = view railings = railing_solids }
}
