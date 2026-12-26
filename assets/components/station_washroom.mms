import { fluorescent_light } from "./fluorescent_light.mms"
import { toilet } from "./toilet.mms"
import { hand_dryer } from "./washroom_fixtures.mms"
import { sink_counter } from "./sink_counter.mms"
import { paper_towel_machine } from "./paper_towel_machine.mms"
import { stall_door } from "./stall_door.mms"
import { destroyable_boxes } from "./destroyable_boxes.mms"

// A tiled public washroom (the Subway Station's, and Line 1's at
// Bloor-Yonge): walls with a 1.4 m doorway in the middle of its +Z side, a
// row of three stalls with toilets along the back (each with a hinged door,
// synced between players), sinks with a mirror over them, a towel machine
// and a dryer along the +X wall. At least 8 m wide and 7 m deep.
//
// The origin is the middle of the room in plan, y = 0 the caller's; the
// walls stand 0.3 m outside width x depth. options: name (prefixes every
// component's name, and the stall doors' and faucets' network channels, so
// each washroom needs its own), sign (over the doorway, outside), floor_y,
// ceiling, dark (the stalls' material), tiles (a pool_tile_material).
// Returns { root, mirror (its Mirror, off until enabled), doors (stall_door
// results), faucets (off until set_active), synced (doors and faucets, to
// connect(socket, group, address) and disconnect()), set_active(on) (the
// mirror and faucets together: on only while someone's in the room) }.
type StationWashroomOptions = {
    name: str
    sign: str
    width: f32
    depth: f32
    floor_y: f32
    ceiling: f32
    dark: any
    tiles: any
}
let TILES = "assets/textures/pool/white-tiles-surface.png"
let TILE_COLOR = [0.92, 0.92, 0.90]
let CEILING = [0.22, 0.23, 0.25]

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

export fn station_washroom(options: StationWashroomOptions) -> any {
    let name = options.name
    let spec = options
    let floor_y = options.floor_y
    let ceiling = options.ceiling
    let dark = options.dark
    let tiles = options.tiles
    let room = { min_x = -spec.width / 2.0 max_x = spec.width / 2.0 min_z = -spec.depth / 2.0 max_z = spec.depth / 2.0 }
    let t = 0.3
    let door = [(room.min_x + room.max_x) / 2.0 - 0.7, (room.min_x + room.max_x) / 2.0 + 0.7]
    let walls = [
        box_span(room.min_x - t, room.max_x + t, floor_y, ceiling, room.min_z - t, room.min_z),
        box_span(room.min_x - t, room.min_x, floor_y, ceiling, room.min_z, room.max_z),
        box_span(room.max_x, room.max_x + t, floor_y, ceiling, room.min_z, room.max_z),
        box_span(room.min_x - t, door[0], floor_y, ceiling, room.max_z, room.max_z + t),
        box_span(door[1], room.max_x + t, floor_y, ceiling, room.max_z, room.max_z + t),
        box_span(door[0], door[1], floor_y + 2.4, ceiling, room.max_z, room.max_z + t),
    ]
    let ceiling_part = box_span(room.min_x - t, room.max_x + t, ceiling, ceiling + t, room.min_z - t, room.max_z + t)
    let floor = box_span(room.min_x, room.max_x, floor_y - 2.5, floor_y, room.min_z, room.max_z)
    // Three stalls along the back wall, 1.2 m wide, partitions between.
    let stall_parts = []
    let fixtures = T { name = name + "_washroom_fixtures" }
    let doors = []
    for i in range(3) {
        let x0 = room.min_x + 0.4 + i * 1.3
        stall_parts.push(box_span(x0, x0 + 0.04, floor_y + 0.15, floor_y + 2.0, room.min_z, room.min_z + 1.6))
        // The front: a narrow panel either side of a 0.7 m door hung from
        // the left one.
        let front_z = room.min_z + 1.6
        stall_parts.push(box_span(x0 + 0.04, x0 + 0.32, floor_y + 0.15, floor_y + 2.0, front_z - 0.03, front_z))
        stall_parts.push(box_span(x0 + 1.02, x0 + 1.3, floor_y + 0.15, floor_y + 2.0, front_z - 0.03, front_z))
        let door = stall_door({ name = name + "_stall_door_" + i width = 0.7 material = dark })
        let door_spot = T.position(x0 + 0.32, floor_y, front_z - 0.015) { door.root }
        fixtures.attach(door_spot)
        doors.push(door)
        let seat = T.position(x0 + 0.65, floor_y, room.min_z + 0.45).rotation(0.0, Math.pi, 0.0) { toilet() }
        fixtures.attach(seat)
    }
    stall_parts.push(box_span(room.min_x + 0.4 + 3.0 * 1.3, room.min_x + 0.44 + 3.0 * 1.3, floor_y + 0.15, floor_y + 2.0,
        room.min_z, room.min_z + 1.6))
    // Two basins set into a counter along the east wall, facing west (its
    // back to the wall); one box stands for it in collision.
    let counter = box_span(room.max_x - 0.6, room.max_x, floor_y, floor_y + 0.85, room.min_z + 2.0, room.min_z + 5.0)
    // Their faucets' valves sync like the stall doors and are read only
    // while the washroom is your room.
    let basins = sink_counter({ name = name + "_washroom_sinks" length = 3.0 depth = 0.6 height = 0.85 basins = 2 color = [0.62, 0.64, 0.66] })
    for tap in basins.faucets { tap.set_active(false) }
    let sinks = T.position(room.max_x - 0.3, floor_y, room.min_z + 3.5).rotation(0.0, -Math.pi / 2.0, 0.0) { basins }
    fixtures.attach(sinks)
    let dryer = T.position(room.max_x - 0.05, floor_y + 1.2, room.max_z - 1.0).rotation(0.0, -Math.pi / 2.0, 0.0) { hand_dryer() }
    fixtures.attach(dryer)
    let towels = T.position(room.max_x - 0.05, floor_y + 1.3, room.min_z + 5.6).rotation(0.0, -Math.pi / 2.0, 0.0) { paper_towel_machine({ name = name + "_paper_towels" }) }
    fixtures.attach(towels)
    // A mirror over the sinks (switched on while someone's in the room).
    let mirror = Mirror.quality(512).enabled(false) { name = name + "_washroom_mirror" }
    let mirror_spot = T.position(room.max_x - 0.02, floor_y + 1.75, room.min_z + 3.5).rotation(0.0, -Math.pi / 2.0, 0.0) {
        T.scale(2.6, 0.9, 1.0) { R.plane() { mirror Raycastable.enabled() } }
    }
    fixtures.attach(mirror_spot)
    // Dimmer than the halls: a small tiled room is easily over-lit.
    let lamp = fluorescent_light({ name = name + "_washroom_light" intensity = 1.0 distance = 7.0 haze = 0.12 })
    let lamp_spot = T.position((room.min_x + room.max_x) / 2.0, ceiling, (room.min_z + room.max_z) / 2.0) { lamp }
    let label = options.sign
    let sign = Text { label C.rgba(0.95, 0.75, 0.85, 1.0) }
    let sign_spot = T.position(door[0], floor_y + 2.5, room.max_z + t + 0.01).scale(0.12, 0.12, 0.12) { Raycastable.disabled() sign }
    let root = T {
        name = name + "_washroom"
        CombineMesh {
            name = name + "_washroom_walls"
            tiles
            Texture.with_uri(TILES)
            TextureFiltering.linear()
            for part in walls { cube(part, TILE_COLOR) }
        }
        CombineMesh {
            name = name + "_washroom_fittings"
            dark
            for part in stall_parts { cube(part, [0.70, 0.72, 0.76]) }
            cube(ceiling_part, CEILING)
        }
        destroyable_boxes(name + "_washroom_floor", [floor], TILE_COLOR, tiles, TILES, 1.0)
        for part in walls { solid(part) }
        for part in stall_parts { solid(part) }
        solid(counter)
        fixtures
        lamp_spot
        sign_spot
    }
    // Everything synced between players: the stall doors and the faucets.
    let synced = []
    for door in doors { synced.push(door) }
    for tap in basins.faucets { synced.push(tap) }
    fn set_active(on: bool) {
        mirror.set_enabled(on)
        for tap in basins.faucets { tap.set_active(on) }
    }
    return { root = root mirror = mirror doors = doors faucets = basins.faucets synced = synced set_active = set_active }
}
