import { cartoon_grass } from "./materials/cartoon_grass.mms"
import { pool_tile_material } from "./materials/pool_tiles.mms"
import { subway_pool_footprint } from "./towns/subway_loop_layout.mms"
import { subway_silo_plan } from "./towns/subway_loop_silo.mms"

let MARGIN = 0.42
let AO_WIDTH = 1.1
let TILES = "assets/textures/pool/white-tiles-surface.png"

fn bounds(x0, x1, y0, y1, z0, z1) {
    return { min = [x0, y0, z0] max = [x1, y1, z1] }
}

// Each mass follows an authored room or connector in subway coordinates.
// Overlap at the junctions leaves the doors and stairs clear.
export fn radio_tower_station_bounds(layout) {
    let hall = layout.hall
    let stairs = layout.stairwell
    let upper = layout.upper
    let wing = layout.security
    let boiler = layout.boiler.room
    let boiler_hall = layout.boiler.hall
    let desk = wing.room
    let desk_back = desk.x - desk.depth / 2.0
    let desk_door = desk.x + desk.depth / 2.0
    let vent_z = (boiler.min_z + boiler.max_z) * 0.5
    let vent_start = desk.z + desk.width / 2.0 - 1.0
    let wash = wing.washroom
    let leg = wing.washroom_hall
    let bend = wing.pool_hall
    let pool = subway_pool_footprint(layout)
    let service_top = wing.ceiling + MARGIN
    let upper_base = upper.floor - 1.0
    let lower = bounds(hall.min_x - MARGIN, hall.max_x + MARGIN, 0.0, upper.floor + 0.12,
        hall.min_z - MARGIN, hall.max_z + MARGIN)
    let tunnel = bounds(upper.tunnel_min_x - MARGIN, upper.tunnel_max_x + MARGIN, upper_base,
        upper.ceiling + 1.12, upper.min_z, upper.max_z + MARGIN)
    let pool_hall = bounds(pool.x0 - 0.08, pool.x1 + 0.08, pool.floor - 1.52, pool.top + 0.10,
        pool.z0 - 0.08, pool.z1 + 0.08)
    pool_hall.facade = true
    let track_z = layout.straight_z
    let rail_half = layout.tunnel.half_width + 0.25
    let west_end = lower.max[0] + 4.0
    let east_end = lower.min[0] - 4.0
    let west_tunnel = bounds(lower.max[0] - 0.18, west_end, 0.0, layout.tunnel.height + 0.4,
        track_z - rail_half, track_z + rail_half)
    let east_tunnel = bounds(east_end, lower.min[0] + 0.18, 0.0, layout.tunnel.height + 0.4,
        track_z - rail_half, track_z + rail_half)
    return { lower = lower tunnel = tunnel west_end = west_end east_end = east_end entrances = [west_tunnel, east_tunnel] volumes = [
        lower, west_tunnel, east_tunnel,
        bounds(stairs.min_x - MARGIN, stairs.max_x + MARGIN, 0.0, upper.floor + 0.18, stairs.min_z - MARGIN, stairs.max_z + MARGIN),
        bounds(upper.hall.min_x - MARGIN, upper.hall.max_x + MARGIN, upper_base, upper.ceiling + 1.12,
            upper.hall.min_z - MARGIN, upper.hall.max_z + MARGIN),
        tunnel,
        bounds(desk_door - 0.12, wing.stair_top_x + 0.12, 0.0, service_top, wing.min_z - MARGIN, wing.max_z + MARGIN),
        bounds(wing.stair_top_x - 0.12, upper.hall.min_x + 0.12, upper_base, service_top, wing.min_z - MARGIN, wing.max_z + MARGIN),
        bounds(desk_back - MARGIN, desk_door + MARGIN, 0.0, desk.height + MARGIN,
            desk.z - desk.width / 2.0 - MARGIN, desk.z + desk.width / 2.0 + MARGIN),
        bounds(desk_back - 1.30, desk_back + 0.05, 0.0, 0.95, vent_start - 0.55, vent_z + 0.55),
        bounds(desk_back - 1.30, boiler.min_x + 0.05, 0.0, 0.95, vent_z - 0.55, vent_z + 0.55),
        bounds(boiler.min_x - MARGIN, boiler.max_x + MARGIN, boiler.floor, boiler.ceiling + MARGIN,
            boiler.min_z - MARGIN, boiler.max_z + MARGIN),
        bounds((boiler.min_x + boiler.max_x) / 2.0 - 1.1, (boiler.min_x + boiler.max_x) / 2.0 + 1.1,
            boiler.ceiling - 2.9, boiler.ceiling + 0.12, boiler.min_z - 3.55, boiler.min_z + 0.10),
        bounds(boiler_hall.min_x - MARGIN, boiler_hall.max_x + MARGIN, upper_base, service_top,
            wing.max_z - 0.12, boiler_hall.max_z + MARGIN),
        bounds(boiler.max_x - 0.12, boiler_hall.min_x + MARGIN, upper_base, service_top,
            boiler_hall.min_z - MARGIN, boiler_hall.max_z + MARGIN),
        bounds(leg.min_x - MARGIN, leg.max_x + MARGIN, upper_base, service_top, leg.min_z - MARGIN, leg.max_z + MARGIN),
        bounds(leg.max_x - 0.12, upper.hall.min_x + 0.12, upper_base, service_top,
            wing.link.min_z - MARGIN, wing.link.max_z + MARGIN),
        bounds(wash.x - wash.depth / 2.0 - MARGIN, wash.x + wash.depth / 2.0 + MARGIN, upper.platform_top - 2.6, service_top,
            wash.z - wash.width / 2.0 - MARGIN, wash.z + wash.width / 2.0 + MARGIN),
        bounds(bend.min_x - 0.14, leg.min_x + 0.12, upper_base, service_top, bend.min_z - MARGIN, bend.max_z + MARGIN),
        pool_hall,
    ] }
}

// The rocket silo's masses (its shaft, the hall from the security room and
// the vent to the boiler) added to a fit, and its mouth: an opening in the
// shaft's top for the shell (the silo's collar covers it to an octagon).
export fn radio_tower_station_add_silo(fit, layout) {
    let plan = subway_silo_plan(layout)
    for v in plan.volumes { fit.volumes.push(bounds(v[0], v[1], v[2], v[3], v[4], v[5])) }
    let m = plan.mouth.rect
    fit.openings = [{ axis = 1 plane = plan.mouth.y rect = [m[2], m[3], m[0], m[1]] }]
    return fit
}

export fn radio_tower_station_shell(fit, layout) {
    let tile = pool_tile_material("middle", 0.4, 0.45, 0.0, 0.55)
    let grass = cartoon_grass("middle", {
        albedo = [0.54, 0.72, 0.43] shade_color = [0.38, 0.45, 0.53] vertex_ao = 0.55
    })
    let root = T { name = "radio_tower_station_shell" tile grass }
    let walls = "radio_tower_station_pool_tiles"
    let roofs = "radio_tower_station_grass_roofs"
    let pool = "radio_tower_pool_facade"
    let boxes = []
    for part in fit.volumes {
        let faces = [walls, walls, walls, roofs, walls, walls]
        let backs = [walls, walls, walls, walls, walls, walls]
        if part["facade"] {
            faces = [pool, pool, walls, roofs, pool, pool]
            backs = [null, null, walls, walls, null, null]
        }
        boxes.push({ min = part.min max = part.max faces = faces backs = backs })
    }
    let half = layout.tunnel.half_width
    let z = layout.straight_z
    let west = fit["west_end"]
    let east = fit["east_end"]
    if west == null { west = fit.lower.max[0] }
    if east == null { east = fit.lower.min[0] }
    let openings = [
        { axis = 0 plane = east rect = [0.0, layout.tunnel.height, z - half, z + half] },
        { axis = 0 plane = west rect = [0.0, layout.tunnel.height, z - half, z + half] },
        { axis = 2 plane = fit.tunnel.min[2] rect = [layout.upper.tunnel_min_x, layout.upper.tunnel_max_x,
            layout.upper.floor, layout.upper.ceiling] },
    ]
    if fit["openings"] { for opening in fit.openings { openings.push(opening) } }
    let tint = [0.78, 0.85, 0.90, 1.0]
    let surfaces = {}
    surfaces[walls] = { material = tile texture = TILES color = tint uv_x = true }
    surfaces[roofs] = { material = grass texture = "assets/textures/grass/cartoon-grass-tufts.png" uv_x = true }
    surfaces[pool] = { material = tile texture = TILES color = tint uv_x = true collision = false }
    let state = { pool_visible = true }
    fn set_pool_visible(visible) {
        state.pool_visible = visible
        let facade = root.query("#radio_tower_pool_facade")
        if facade { facade.set_rendered(visible) }
    }
    on(root, "DataEvent", fn(event) {
        if event == "BoxShellReady" {
            set_pool_visible(state.pool_visible)
            Geometry.bake_vertex_ao(root, { width = AO_WIDTH channel = "uv_x" })
        }
    })
    Geometry.box_shell(root, { boxes = boxes openings = openings surfaces = surfaces })
    return { root = root set_pool_visible = set_pool_visible }
}
