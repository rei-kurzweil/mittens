import { pool_tile_material } from "../materials/pool_tiles.mms"
import { ground_surface } from "../materials/ground_surfaces.mms"
import { fluorescent_light } from "../fluorescent_light.mms"
import { indoor_pool } from "../rooms/indoor-pool.mms"
import { pool_cube_water } from "../rooms/pool_cube_water.mms"
import { station_washroom } from "../station_washroom.mms"
import { room_box } from "../room_graph.mms"
import { destroyable_boxes } from "../destroyable_boxes.mms"
import { subway_pool_footprint } from "./subway_loop_layout.mms"

// The tiled wing off the Subway Station's upper platform (subway_loop_layout's
// security: link, washroom_hall, pool_hall, washroom, pool), also Line 1's
// above Bloor-Yonge: a tiled hallway with a women's washroom off it and, round
// its bend, the pool hall. The washrooms and the pool are built when the scene
// asks (build_washrooms, build_pool; once each).
//
// dark: the washrooms' fittings (subway_dark_surface). options (all optional):
// socket (the stall doors and faucets sync once connect is called),
// second_washroom ({ sign, z }: another washroom across the hallway, its
// doorway at z), sky_windows (true; false: the pool hall's windows are lit
// panels, for a hall with no sky round it), sign (over the hallway's end).
// Returns { root, view (the hallway's drawing), rooms ({ tiled_hall, washroom,
// second_washroom (or null), pool }: Rooms), holders ({ washrooms, pool }:
// what's in them, for set_rendered), links ([[room, room]]), build_washrooms(),
// build_pool(), room_changed(from, to) (from the graph's RoomChanged: a
// washroom's mirror and taps run only while it's your room), pool_cap (the
// pool hall's top, for scenes that see it from outside; null without
// sky_windows), connect(group,
// address), disconnect(), dispose() }.
type SubwayTiledWingOptions = { socket?: any, second_washroom?: { sign: str, z: f32 }, sky_windows?: bool, sign?: str }

let TILES = "assets/textures/pool/white-tiles-surface.png"
let CEILING = [0.22, 0.23, 0.25]
let TILE_COLOR = [0.92, 0.92, 0.90]
// The second washroom, inside its walls.
let SECOND_WIDTH = 8.0
let SECOND_DEPTH = 7.0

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

export fn subway_tiled_wing(layout: any, dark: any, options: SubwayTiledWingOptions) -> any {
    let wing = layout.security
    let upper = layout.upper
    // As the stations' tiles: unlit ones 30% darker than the default.
    let tiles = pool_tile_material("middle", 0.0, 0.34)
    let concrete = ground_surface("concrete", "middle")
    let t = 0.3
    let top = upper.platform_top
    let ceiling = wing.ceiling
    let branch = wing.washroom_hall
    let bend = wing.pool_hall
    let link = wing.link
    // The upper hall's outer face.
    let east_x = upper.hall.min_x - t
    let sky_windows = options["sky_windows"] != false
    let sign = "Washroom, pool"
    if options["sign"] != null { sign = options.sign }
    let tiled_ceilings = [
        box_span(branch.min_x - t, branch.max_x + t, ceiling, ceiling + t, branch.min_z - t, branch.max_z + t),
        box_span(branch.max_x + t, east_x, ceiling, ceiling + t, link.min_z - t, link.max_z + t),
        box_span(bend.min_x, branch.min_x, ceiling, ceiling + t, bend.min_z - t, bend.max_z + t),
    ]
    // The tiled hallway: west from the upper station (the link) across its
    // north-south leg to the washroom's door (on the leg's west side); the
    // leg runs north to the bend, then west to the pool hall's entrance.
    let washroom_door = [wing.washroom.z - 0.7, wing.washroom.z + 0.7]
    let base = upper.floor - 1.0
    // Its floors (destroyable), then its walls.
    let tiled_floors = [
        box_span(branch.min_x, branch.max_x, base, top, branch.min_z, branch.max_z),
        box_span(bend.min_x, branch.min_x, base, top, bend.min_z, bend.max_z),
        box_span(branch.max_x, east_x, base, top, link.min_z, link.max_z),
    ]
    let tiled = [
        // The leg's north end, the link's north wall and one south wall
        // along both.
        box_span(bend.min_x, branch.max_x + t, base, ceiling, branch.min_z - t, branch.min_z),
        box_span(branch.max_x + t, east_x, base, ceiling, link.min_z - t, link.min_z),
        box_span(branch.min_x - t, east_x, base, ceiling, link.max_z, link.max_z + t),
        // The leg's west wall round the washroom's door.
        box_span(branch.min_x - t, branch.min_x, base, ceiling, bend.max_z, washroom_door[0]),
        box_span(branch.min_x - t, branch.min_x, base, ceiling, washroom_door[1], link.max_z),
        box_span(branch.min_x - t, branch.min_x, top + 2.4, ceiling, washroom_door[0], washroom_door[1]),
        box_span(bend.min_x, branch.min_x - t, base, ceiling, bend.max_z, bend.max_z + t),
    ]
    // The leg's east wall, open onto the link; whole, or in two round the
    // second washroom, whose own front wall fills the gap.
    let second = options["second_washroom"]
    if second {
        let reach = SECOND_WIDTH / 2.0 + t
        tiled.push(box_span(branch.max_x, branch.max_x + t, base, ceiling, branch.min_z - t, second.z - reach))
        tiled.push(box_span(branch.max_x, branch.max_x + t, base, ceiling, second.z + reach, link.min_z))
        tiled.push(box_span(branch.max_x, branch.max_x + t, base, top, second.z - reach, second.z + reach))
    } else {
        tiled.push(box_span(branch.max_x, branch.max_x + t, base, ceiling, branch.min_z - t, link.min_z))
    }

    let tiled_lights = T { name = "subway_tiled_hall_lights" }
    // The tiled hallway: a light along each part, and a sign over its
    // doorway in the upper station.
    let branch_light = fluorescent_light({ name = "subway_washroom_branch_light" intensity = 1.4 distance = 8.0 })
    let branch_light_spot = T.position((branch.min_x + branch.max_x) / 2.0, ceiling, (branch.min_z + branch.max_z) / 2.0) { branch_light }
    let link_light = fluorescent_light({ name = "subway_tiled_link_light" light = false })
    let link_light_spot = T.position((branch.max_x + east_x) / 2.0, ceiling, (link.min_z + link.max_z) / 2.0).rotation(0.0, Math.pi / 2.0, 0.0) { link_light }
    let bend_light = fluorescent_light({ name = "subway_pool_hall_light" intensity = 1.4 distance = 8.0 })
    let bend_light_spot = T.position((bend.min_x + branch.min_x) / 2.0, ceiling, (bend.min_z + bend.max_z) / 2.0).rotation(0.0, Math.pi / 2.0, 0.0) { bend_light }
    tiled_lights.attach(bend_light_spot)
    tiled_lights.attach(branch_light_spot)
    tiled_lights.attach(link_light_spot)
    let branch_sign = Text { sign C.rgba(0.95, 0.9, 0.7, 1.0) }
    let branch_sign_spot = T.position(upper.hall.min_x + 0.02, top + 2.6, link.max_z - 0.2).rotation(0.0, Math.pi / 2.0, 0.0).scale(0.14, 0.14, 0.14) {
        Raycastable.disabled()
        branch_sign
    }
    tiled_lights.attach(branch_sign_spot)
    let washroom_holder = T { name = "subway_washroom_holder" }
    let second_holder = T { name = "subway_second_washroom_holder" }
    let pool_holder = T { name = "subway_pool_holder" }
    let pool_spec = wing.pool
    let washroom_spec = wing.washroom

    let tiled_view = T {
        name = "subway_tiled_hall_view"
        CombineMesh {
            name = "subway_tiled_hallway"
            tiles
            Texture.with_uri(TILES)
            TextureFiltering.linear()
            for part in tiled { cube(part, TILE_COLOR) }
        }
        destroyable_boxes("subway_tiled_hall_floors", tiled_floors, TILE_COLOR, tiles, TILES, 2.0)
        CombineMesh {
            name = "subway_tiled_hall_ceilings"
            concrete.material
            Texture.with_uri(concrete.uri)
            TextureFiltering.linear()
            for part in tiled_ceilings { cube(part, CEILING) }
        }
        tiled_lights
    }
    let root = T {
        name = "subway_tiled_wing"
        tiled_view
        for part in tiled_ceilings { solid(part) }
        for part in tiled { solid(part) }
    }

    let pool_out = subway_pool_footprint(layout)
    let corridor_y = [top - 1.5, ceiling]
    let zones = T { name = "subway_tiled_wing_zones" }
    fn box(name: str, x0: f32, x1: f32, y0: f32, y1: f32, z0: f32, z1: f32) -> any {
        let one = room_box(name, x0, x1, y0, y1, z0, z1)
        zones.attach(one.spot)
        return one.zone
    }
    let pool_box = box("subway_pool_room_zone", pool_out.x0, pool_out.x1, corridor_y[0], top + 8.0, pool_out.z0, pool_out.z1)
    let tiled_room = Room.region([
        box("subway_tiled_link_room_zone", branch.max_x, east_x, corridor_y[0], corridor_y[1], link.min_z, link.max_z),
        box("subway_tiled_leg_room_zone", branch.min_x, branch.max_x, corridor_y[0], corridor_y[1], branch.min_z, branch.max_z),
        box("subway_tiled_bend_room_zone", bend.min_x, branch.min_x, corridor_y[0], corridor_y[1], bend.min_z, bend.max_z),
    ]) {
        name = "tiled_hall"
        tiled_view
    }
    let washroom_room = Room.region(
        box("subway_washroom_room_zone", washroom_spec.x - washroom_spec.depth / 2.0, washroom_spec.x + washroom_spec.depth / 2.0,
            corridor_y[0], corridor_y[1], washroom_spec.z - washroom_spec.width / 2.0, washroom_spec.z + washroom_spec.width / 2.0)
    ) {
        name = "washroom"
        washroom_holder
    }
    let pool_room = Room.region(pool_box) {
        name = "pool"
        pool_holder
    }
    let links = [[tiled_room, washroom_room], [tiled_room, pool_room]]
    let second_room = null
    if second {
        let front = branch.max_x + t
        second_room = Room.region(
            box("subway_second_washroom_room_zone", front, front + SECOND_DEPTH, corridor_y[0], corridor_y[1],
                second.z - SECOND_WIDTH / 2.0, second.z + SECOND_WIDTH / 2.0)
        ) {
            name = "second_washroom"
            second_holder
        }
        links.push([tiled_room, second_room])
    }

    let state = { built = false stop_water = null washrooms = null group = null address = null }
    // The pool hall's top above the mountain, drawn while the hall isn't:
    // the mountain's top is cut round it. The scene attaches it where it
    // draws from outside too (pool_cap).
    let pool_cap = null
    if sky_windows {
        pool_cap = T {
            name = "subway_pool_roof_cap"
            CombineMesh {
                tiles
                Texture.with_uri(TILES)
                TextureFiltering.linear()
                cube(box_span(pool_out.x0 - 0.02, pool_out.x1 + 0.02, layout.mountain.top + 6.0, pool_out.top + 0.02,
                    pool_out.z0 - 0.02, pool_out.z1 + 0.02), [0.86, 0.88, 0.90])
            }
        }
    }
    fn connect_washrooms() {
        for entry in state.washrooms {
            for part in entry.washroom.synced { part.connect(options.socket, state.group, state.address) }
        }
    }
    fn build_washrooms() {
        if state.washrooms { return }
        let women = station_washroom({ name = "subway" sign = "Women" width = washroom_spec.width depth = washroom_spec.depth
            floor_y = top ceiling = ceiling dark = dark tiles = tiles })
        // Turned so its doorway faces east, onto the hallway.
        let women_root = T.position(washroom_spec.x, 0.0, washroom_spec.z).rotation(0.0, Math.pi / 2.0, 0.0) { women.root }
        washroom_holder.attach(women_root)
        state.washrooms = [{ room = washroom_room washroom = women }]
        if second {
            let other = station_washroom({ name = "subway_second" sign = second.sign width = SECOND_WIDTH depth = SECOND_DEPTH
                floor_y = top ceiling = ceiling dark = dark tiles = tiles })
            // Across the leg, its doorway facing west.
            let other_root = T.position(branch.max_x + t + SECOND_DEPTH / 2.0, 0.0, second.z).rotation(0.0, -Math.pi / 2.0, 0.0) { other.root }
            second_holder.attach(other_root)
            state.washrooms.push({ room = second_room washroom = other })
        }
        if state.group && options["socket"] { connect_washrooms() }
        print("[subway-station] washrooms built")
    }
    fn build_pool() {
        if state.built { return }
        state.built = true
        // Tall: with sky_windows, its open top windows (glow splats in
        // them) are above the mountain's top, showing the sky. Its water reflects a cube baked
        // once instead of a planar view of the hall per eye every frame.
        let pool = indoor_pool([0.0, 0.0, 0.0], pool_spec.width, pool_spec.length, pool_spec.basin_width, pool_spec.basin_length,
            true, true, { hall_height = pool_spec.hall_height sky_windows = sky_windows destructible_floors = true
                water = pool_cube_water({ size = 256 }) })
        state.stop_water = pool.stop_water
        // Its entrance at the hallway's end, its length running west.
        let placed = T.position(pool_spec.x, top, pool_spec.z).rotation(0.0, -Math.pi / 2.0, 0.0) { pool }
        pool_holder.attach(placed)
        print("[subway-station] pool hall built")
    }
    fn room_changed(from: any, to: any) {
        if !state.washrooms { return }
        for entry in state.washrooms {
            if to == entry.room { entry.washroom.set_active(true) }
            else if from == entry.room { entry.washroom.set_active(false) }
        }
    }
    // Two players: the stall doors' hinges and the faucets' valves (once the
    // washrooms are built).
    fn connect(group: any, address: any) {
        state.group = group
        state.address = address
        if state.washrooms && options["socket"] { connect_washrooms() }
    }
    fn disconnect() {
        state.group = null
        state.address = null
        if !state.washrooms { return }
        for entry in state.washrooms { for part in entry.washroom.synced { part.disconnect() } }
    }
    fn dispose() { if state.stop_water { state.stop_water() } }
    for room in [tiled_room, washroom_room, pool_room] { root.attach(room) }
    if second_room { root.attach(second_room) }
    root.attach(zones)
    return { root = root view = tiled_view links = links pool_cap = pool_cap
        rooms = { tiled_hall = tiled_room washroom = washroom_room second_washroom = second_room pool = pool_room }
        holders = { washrooms = [washroom_holder, second_holder] pool = pool_holder }
        build_washrooms = build_washrooms build_pool = build_pool room_changed = room_changed
        connect = connect disconnect = disconnect dispose = dispose }
}
