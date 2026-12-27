import { anime_surface } from "../materials/anime_surface.mms"
import { ground_surface } from "../materials/ground_surfaces.mms"
import { matcap_metal } from "../materials/matcap_metal.mms"
import { fluorescent_light } from "../fluorescent_light.mms"
import { pipe_bundle } from "../pipe_bundle.mms"
import { room_box } from "../room_graph.mms"
import { destroyable_boxes } from "../destroyable_boxes.mms"

// The Subway Station's boiler room (subway_loop_layout's boiler): off the
// security corridor's south side halfway along, a short hall turns west to
// a doorway high in the room's east wall. The doorway opens on a small
// railed platform with a ladder down (like the pool slide's) to the floor,
// at the lower station's level. The room is dark and tall (2.5 stations),
// a big tank in each corner. Four pipes come in together through a gap
// high in the north wall (dark behind it), run across under the ceiling,
// then split, one to the top of each tank; more pipes run along the
// ceiling.
//
// Returns { root (attach it; collision stays with it), rooms ({ boiler_hall,
// boiler }: native Rooms), view (the room's drawing, for set_rendered) and
// links ([[room, room]]) for the scene's
// RoomGraph (the hall's link to the security corridor is the scene's) }.
let WALL = [0.40, 0.40, 0.41]
let CEILING = [0.16, 0.17, 0.18]
let TANK = [0.30, 0.32, 0.34]
let PIPE = [0.55, 0.57, 0.60]
let RAIL = [0.50, 0.51, 0.53]
let CHROME = "assets/textures/pool/chrome-matcap.png"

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
// A vertical chrome bar from its base up (as the pool's), climbable.
fn ladder_rail(position, height, chrome) {
    return T.position(position[0], position[1], position[2]) {
        Climbable {}
        R.cylinder(0.025, height, 16) {
            chrome
            Texture.with_uri(CHROME)
            TextureFiltering.linear()
        }
        T.position(0.0, height / 2.0, 0.0) {
            Zone.capsule_y(0.025, height / 2.0 - 0.025) { Collidable.static().friction(0.5) {} }
        }
    }
}

// options (optional): west_vent ({ z0, z1, top }: an opening at the floor
// in the west wall; or west_vents, several by rising z) and north_vent ({ x0, x1, top }: the silo duct opening).
export fn subway_loop_boiler_room(layout, options) {
    let concrete = ground_surface("concrete", "middle")
    let metal = anime_surface()
    let chrome = matcap_metal()
    let wing = layout.security
    let upper = layout.upper
    let hall = layout.boiler.hall
    let room = layout.boiler.room
    let t = 0.3
    let top = upper.platform_top
    let ceiling = wing.ceiling
    // On the lower station's ceiling slab.
    let base = upper.floor
    let corridor_z = wing.max_z

    // ---- The hall: south from the corridor, then west to the doorway.
    let hall_floors = [
        box_span(hall.min_x, hall.max_x, base, top, corridor_z, hall.max_z),
        box_span(room.max_x + t, hall.min_x, base, top, hall.min_z, hall.max_z),
    ]
    let hall_walls = [
        box_span(hall.max_x, hall.max_x + t, base, ceiling, corridor_z, hall.max_z + t),
        box_span(hall.min_x - t, hall.min_x, base, ceiling, corridor_z, hall.min_z),
        box_span(room.max_x + t, hall.max_x + t, base, ceiling, hall.max_z, hall.max_z + t),
        box_span(room.max_x + t, hall.min_x - t, base, ceiling, hall.min_z - t, hall.min_z),
    ]
    let hall_ceilings = [
        box_span(hall.min_x - t, hall.max_x + t, ceiling, ceiling + t, corridor_z, hall.max_z + t),
        box_span(room.max_x + t, hall.min_x - t, ceiling, ceiling + t, hall.min_z - t, hall.max_z + t),
    ]

    // ---- The room's walls: the doorway in the east one, the pipes' gap
    // high in the north one.
    let floor_y = room.floor
    let height = room.ceiling
    let gap = { x0 = (room.min_x + room.max_x) / 2.0 - 0.6 x1 = (room.min_x + room.max_x) / 2.0 + 0.6 y0 = height - 2.0 y1 = height - 0.8 }
    let door_top = top + 2.4
    let walls = [
        box_span(room.max_x, room.max_x + t, floor_y, height, room.min_z - t, hall.min_z),
        box_span(room.max_x, room.max_x + t, floor_y, height, hall.max_z, room.max_z + t),
        box_span(room.max_x, room.max_x + t, floor_y, top, hall.min_z, hall.max_z),
        box_span(room.max_x, room.max_x + t, door_top, height, hall.min_z, hall.max_z),
        box_span(room.min_x, gap.x0, floor_y, height, room.min_z - t, room.min_z),
        box_span(gap.x1, room.max_x, floor_y, height, room.min_z - t, room.min_z),
        box_span(gap.x0, gap.x1, floor_y, gap.y0, room.min_z - t, room.min_z),
        box_span(gap.x0, gap.x1, gap.y1, height, room.min_z - t, room.min_z),
    ]
    // The west wall, round any vents' openings.
    let vents = []
    if options && options["west_vent"] { vents = [options.west_vent] }
    if options && options["west_vents"] { vents = options.west_vents }
    let west_from = room.min_z - t
    for vent in vents {
        walls.push(box_span(room.min_x - t, room.min_x, floor_y, height, west_from, vent.z0))
        walls.push(box_span(room.min_x - t, room.min_x, floor_y + vent.top, height, vent.z0, vent.z1))
        west_from = vent.z1
    }
    walls.push(box_span(room.min_x - t, room.min_x, floor_y, height, west_from, room.max_z + t))
    let north_vent = null
    if options { north_vent = options["north_vent"] }
    if north_vent {
        walls.push(box_span(room.min_x, north_vent.x0, floor_y, height, room.max_z, room.max_z + t))
        walls.push(box_span(north_vent.x1, room.max_x, floor_y, height, room.max_z, room.max_z + t))
        walls.push(box_span(north_vent.x0, north_vent.x1, floor_y + north_vent.top, height, room.max_z, room.max_z + t))
    } else {
        walls.push(box_span(room.min_x, room.max_x, floor_y, height, room.max_z, room.max_z + t))
    }
    let room_ceiling = box_span(room.min_x - t, room.max_x + t, height, height + t, room.min_z - t, room.max_z + t)
    // The dark behind the gap: a lightless pocket in the rock.
    let pocket = [
        box_span(gap.x0 - 0.8, gap.x1 + 0.8, gap.y0 - 0.6, gap.y1 + 0.6, room.min_z - t - 3.2, room.min_z - t - 3.0),
        box_span(gap.x0 - 1.0, gap.x0 - 0.8, gap.y0 - 0.6, gap.y1 + 0.6, room.min_z - t - 3.2, room.min_z - t),
        box_span(gap.x1 + 0.8, gap.x1 + 1.0, gap.y0 - 0.6, gap.y1 + 0.6, room.min_z - t - 3.2, room.min_z - t),
        box_span(gap.x0 - 1.0, gap.x1 + 1.0, gap.y0 - 0.8, gap.y0 - 0.6, room.min_z - t - 3.2, room.min_z - t),
        box_span(gap.x0 - 1.0, gap.x1 + 1.0, gap.y1 + 0.6, gap.y1 + 0.8, room.min_z - t - 3.2, room.min_z - t),
    ]
    let floor = box_span(room.min_x, room.max_x, floor_y, floor_y + 0.02, room.min_z, room.max_z)

    // ---- The platform inside the doorway, its railings (open at the
    // ladder on its west edge) and the ladder down.
    let deck = { x0 = room.max_x - 3.2 x1 = room.max_x z0 = hall.min_z - 0.25 z1 = hall.max_z + 0.25 }
    let ladder_z = (hall.min_z + hall.max_z) / 2.0
    let rail_top = top + 1.0
    let platform = box_span(deck.x0, deck.x1, top - 0.12, top, deck.z0, deck.z1)
    let railings = [
        box_span(deck.x0, deck.x1, top, rail_top, deck.z0, deck.z0 + 0.05),
        box_span(deck.x0, deck.x1, top, rail_top, deck.z1 - 0.05, deck.z1),
        box_span(deck.x0, deck.x0 + 0.05, top, rail_top, deck.z0, ladder_z - 0.32),
        box_span(deck.x0, deck.x0 + 0.05, top, rail_top, ladder_z + 0.32, deck.z1),
    ]
    let ladder_x = deck.x0 - 0.12
    let ladder = T { name = "subway_boiler_ladder" }
    for side in [-1.0, 1.0] {
        let rail = ladder_rail([ladder_x, floor_y, ladder_z + side * 0.28], top + 0.9 - floor_y, chrome)
        ladder.attach(rail)
    }
    let rungs = Math.floor((top - floor_y) / 0.25)
    for i in range(rungs) {
        let rung = T.position(ladder_x, floor_y + 0.2 + i * 0.25, ladder_z - 0.28).rotation(Math.pi / 2.0, 0.0, 0.0) {
            Climbable {}
            R.cylinder(0.022, 0.56, 12) {
                chrome
                Texture.with_uri(CHROME)
                TextureFiltering.linear()
            }
        }
        ladder.attach(rung)
    }

    // ---- Tanks in the corners, and the pipes.
    let tank_radius = 1.4
    let tank_height = 7.0
    let inset = 2.0
    let tanks = [
        [room.min_x + inset, room.min_z + inset], [room.min_x + inset, room.max_z - inset],
        [room.max_x - inset, room.min_z + inset], [room.max_x - inset, room.max_z - inset],
    ]
    let tank_parts = T { name = "subway_boiler_tanks" }
    for spot in tanks {
        let tank = T.position(spot[0], floor_y, spot[1]) {
            R.cylinder(tank_radius, tank_height, 40) { metal C.rgba(TANK[0], TANK[1], TANK[2], 1.0) }
            // A band near the top and a short neck where the pipe goes in.
            T.position(0.0, tank_height - 0.6, 0.0) {
                R.cylinder(tank_radius + 0.04, 0.18, 40) { metal C.rgba(0.22, 0.23, 0.25, 1.0) }
            }
            T.position(0.0, tank_height, 0.0) {
                R.cylinder(0.2, 0.25, 16) { metal C.rgba(0.22, 0.23, 0.25, 1.0) }
            }
            T.position(0.0, tank_height / 2.0, 0.0) {
                Zone.capsule_y(tank_radius, tank_height / 2.0 - tank_radius) { Collidable.static().friction(0.7) {} }
            }
        }
        tank_parts.attach(tank)
    }
    let pipe_y = height - 1.4
    let gap_x = (gap.x0 + gap.x1) / 2.0
    let spacing = 0.2
    let split_z = room.min_z + 3.5
    // In through the gap from the dark, together, to the split.
    let bundle = pipe_bundle([[gap_x, pipe_y, room.min_z - t - 2.8], [gap_x, pipe_y, split_z]],
        { name = "subway_boiler_feed" count = 4 radius = 0.07 spacing = spacing bend = 0.4 color = PIPE material = metal })
    let pipes = T { name = "subway_boiler_pipes" bundle }
    // Heading +Z the pipes lie side by side along +X (pipe 0 westmost):
    // the outer two turn off first toward the north tanks, the inner two
    // further on toward the south ones, so none cross.
    let tank_top = floor_y + tank_height + 0.25
    let turns = [split_z + 1.0, split_z + 2.6, split_z + 2.6, split_z + 1.0]
    let targets = [tanks[0], tanks[1], tanks[3], tanks[2]]
    for i in range(4) {
        let x = gap_x + (i - 1.5) * spacing
        let target = targets[i]
        let one = pipe_bundle([
            [x, pipe_y, split_z], [x, pipe_y, turns[i]], [target[0], pipe_y, turns[i]],
            [target[0], pipe_y, target[1]], [target[0], tank_top, target[1]],
        ], { name = "subway_boiler_pipe_" + i count = 1 radius = 0.07 bend = 0.4 color = PIPE material = metal })
        pipes.attach(one)
    }
    // More along the ceiling: a run of three down each long wall.
    for z in [room.min_z + 0.6, room.max_z - 0.6] {
        let run = pipe_bundle([[room.min_x + 0.3, height - 0.5, z], [room.max_x - 0.3, height - 0.5, z]],
            { name = "subway_boiler_ceiling_pipes_" + z count = 3 radius = 0.06 spacing = 0.18 color = [0.42, 0.44, 0.46] material = metal })
        pipes.attach(run)
    }

    // ---- Light: dim and warm low down by the tanks, a fixture over the
    // platform, and the hall's.
    let lights = T { name = "subway_boiler_lights" }
    let glow_spot = T.position((room.min_x + room.max_x) / 2.0, floor_y + 2.5, (room.min_z + room.max_z) / 2.0) {
        PL.color(1.0, 0.55, 0.30).intensity(1.0).distance(14.0) { name = "subway_boiler_glow" }
    }
    lights.attach(glow_spot)
    let deck_light = fluorescent_light({ name = "subway_boiler_deck_light" intensity = 0.9 distance = 8.0 haze = 0.025 })
    let deck_light_spot = T.position((deck.x0 + deck.x1) / 2.0, door_top + 0.8, ladder_z).rotation(0.0, Math.pi / 2.0, 0.0) { deck_light }
    lights.attach(deck_light_spot)
    let hall_lights = T { name = "subway_boiler_hall_lights" }
    let hall_light = fluorescent_light({ name = "subway_boiler_hall_light" intensity = 1.2 distance = 7.0 })
    let hall_light_spot = T.position((hall.min_x + hall.max_x) / 2.0, ceiling, (corridor_z + hall.max_z) / 2.0) { hall_light }
    hall_lights.attach(hall_light_spot)
    let sign = Text { "Boiler room" C.rgba(0.95, 0.9, 0.7, 1.0) }
    let sign_spot = T.position(hall.min_x + 0.2, top + 2.6, corridor_z + 0.02).scale(0.14, 0.14, 0.14) {
        Raycastable.disabled()
        sign
    }
    hall_lights.attach(sign_spot)

    let hall_view = T {
        name = "subway_boiler_hall_view"
        CombineMesh {
            name = "subway_boiler_hall_walls"
            concrete.material
            Texture.with_uri(concrete.uri)
            TextureFiltering.linear()
            for part in hall_walls { cube(part, WALL) }
            for part in hall_ceilings { cube(part, CEILING) }
        }
        // Destroyable, with their own collision.
        destroyable_boxes("subway_boiler_hall_floors", hall_floors, [0.48, 0.48, 0.49], concrete.material, concrete.uri, 1.0)
        hall_lights
    }
    let room_view = T {
        name = "subway_boiler_room_view"
        CombineMesh {
            name = "subway_boiler_walls"
            concrete.material
            Texture.with_uri(concrete.uri)
            TextureFiltering.linear()
            for part in walls { cube(part, WALL) }
            cube(room_ceiling, CEILING)
            cube(floor, [0.30, 0.30, 0.31])
        }
        CombineMesh {
            name = "subway_boiler_fittings"
            metal
            for part in pocket { cube(part, [0.03, 0.03, 0.035]) }
            for part in railings { cube(part, RAIL) }
        }
        destroyable_boxes("subway_boiler_platform", [platform], RAIL, metal, null, 1.0)
        tank_parts
        pipes
        ladder
        lights
    }
    let zones = T { name = "subway_boiler_zones" }
    fn box(name, x0, x1, y0, y1, z0, z1) {
        let one = room_box(name, x0, x1, y0, y1, z0, z1)
        zones.attach(one.spot)
        return one.zone
    }
    // The hall's zone starts 0.6 m in from the corridor, so walking past
    // its opening (a capsule brushing the corridor's side) doesn't make it
    // your room and load the boiler room beyond it.
    let hall_room = Room.region([
        box("subway_boiler_hall_south_zone", hall.min_x, hall.max_x, top - 1.5, ceiling, corridor_z + 0.6, hall.max_z),
        box("subway_boiler_hall_west_zone", room.max_x + t, hall.min_x, top - 1.5, ceiling, hall.min_z, hall.max_z),
    ]) {
        name = "boiler_hall"
        hall_view
    }
    let boiler_room = Room.region(
        box("subway_boiler_room_zone", room.min_x, room.max_x, floor_y - 1.0, height, room.min_z, room.max_z)
    ) {
        name = "boiler"
        room_view
    }
    let root = T {
        name = "subway_loop_boiler_room"
        hall_room
        boiler_room
        zones
        for part in hall_walls { solid(part) }
        for part in hall_ceilings { solid(part) }
        for part in walls { solid(part) }
        solid(room_ceiling)
        for part in railings { solid(part) }
    }
    return { root = root view = room_view rooms = { boiler_hall = hall_room boiler = boiler_room } links = [[hall_room, boiler_room]] }
}
