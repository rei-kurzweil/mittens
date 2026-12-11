import { anime_surface_definition } from "../../materials/anime_surface.mms"
import { emissive_surface } from "../../materials/emissive_surface.mms"
import { ui_unlit_material } from "../../materials/ui_unlit.mms"
import { gaussian_glow_material, glow_point } from "../../materials/glow_splat.mms"

// The puppy room's walls, floors and ceilings, and the hallway outside its
// door: the room (light pink walls, golden wooden planks laid like bricks,
// some stained darker) and a beige hallway lit by one ceiling light that
// fades to near black both ways. Leaving the door, the hall runs left to a
// corner and turns away from the room; to the right it runs on into the
// dark, then turns away from the room too, into a long leg that lightens
// toward the pool rooms at its end (a warm light by that end; its glow is
// pool_wing.mms). Windows and door are their own modules; this leaves their
// holes.
//
// layout: see puppy_room.mms. Returns { root, room, hall, right_hall } (the
// last three: what each room draws, for the room graph; the colliders stay
// under root).

let PINK = [0.98, 0.84, 0.89]
let TRIM = [0.98, 0.95, 0.93]
let BEIGE = [0.86, 0.80, 0.68]
let CARPET = [0.66, 0.58, 0.48]
let CEILING = [0.97, 0.95, 0.94]
let PLANK_TONES = [[0.90, 0.72, 0.46], [0.85, 0.66, 0.40], [0.72, 0.52, 0.30]]
let SEAM_COLOR = [0.36, 0.25, 0.16]
let PLANK_LENGTH = 1.2
let PLANK_WIDTH = 0.14
let SEAM = 0.004
let PLANK_THICKNESS = 0.012
// The palette, for rooms built in the puppy room's style elsewhere
// (buildings/puppy_apartment_unit.mms).
export let PUPPY_COLORS = { pink = PINK trim = TRIM beige = BEIGE carpet = CARPET ceiling = CEILING
    seam = SEAM_COLOR planks = PLANK_TONES plank_thickness = PLANK_THICKNESS }

// Anime shading for the room: a gradual light ramp and a moderate rim.
// The hall passes a weaker rim, so its far ends stay dark.
export fn puppy_surface(rim_strength) {
    return Material(anime_surface_definition()).inputs({
        shade_color = [0.60, 0.50, 0.62]
        shade_strength = 0.55
        shade_threshold = 0.05
        lit_threshold = 1.3
        rim_color = [1.0, 0.88, 0.84]
        rim_strength = rim_strength
        rim_power = 3.0
    })
}

// A box between two corners, drawn; and one that only collides.
export fn box_mesh(a, b, color) {
    return T.position((a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, (a[2] + b[2]) / 2.0)
        .scale(b[0] - a[0], b[1] - a[1], b[2] - a[2]) {
        R.cube() { C.rgba(color[0], color[1], color[2], 1.0) }
    }
}
export fn box_solid(a, b) {
    return T.position((a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, (a[2] + b[2]) / 2.0)
        .scale(b[0] - a[0], b[1] - a[1], b[2] - a[2]) {
        Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} }
    }
}

// A wall along x from x0 to x1 (z0 to z1 thick, y0 to y1 tall) as boxes
// around its holes ([[x0, x1, y0, y1]], left to right).
export fn wall_boxes(x0, x1, y0, y1, z0, z1, holes) {
    let boxes = []
    let x = x0
    for h in holes {
        if h[0] > x { boxes.push([[x, y0, z0], [h[0], y1, z1]]) }
        if h[2] > y0 { boxes.push([[h[0], y0, z0], [h[1], h[2], z1]]) }
        if h[3] < y1 { boxes.push([[h[0], h[3], z0], [h[1], y1, z1]]) }
        x = h[1]
    }
    if x < x1 { boxes.push([[x, y0, z0], [x1, y1, z1]]) }
    return boxes
}

fn noise(i, j) {
    let raw = Math.sin(i * 12.9898 + j * 78.233) * 43758.5453
    return raw - Math.floor(raw)
}

// Planks along x in rows across z, every other row offset by half a plank,
// over a dark underlay that shows in the seams. Top at y = 0. Returns
// [{ a, b, color }].
export fn plank_boxes(x0, x1, z0, z1) {
    let pieces = []
    let rows = Math.ceil((z1 - z0) / PLANK_WIDTH)
    for r in range(rows) {
        let a = z0 + r * PLANK_WIDTH
        let b = Math.min(z1, a + PLANK_WIDTH)
        let offset = 0.0
        if r % 2 == 1 { offset = PLANK_LENGTH / 2.0 }
        let count = Math.ceil((x1 - x0 + offset) / PLANK_LENGTH)
        for c in range(count) {
            let p0 = Math.max(x0, x0 - offset + c * PLANK_LENGTH)
            let p1 = Math.min(x1, x0 - offset + (c + 1) * PLANK_LENGTH)
            if p1 - p0 > 0.05 {
                let n = noise(r, c + offset)
                let tone = PLANK_TONES[0]
                if n < 0.28 { tone = PLANK_TONES[2] } else if n < 0.62 { tone = PLANK_TONES[1] }
                pieces.push({ a = [p0 + SEAM / 2.0, -PLANK_THICKNESS, a + SEAM / 2.0]
                    b = [p1 - SEAM / 2.0, 0.0, b - SEAM / 2.0] color = tone })
            }
        }
    }
    return pieces
}

export fn puppy_room_shell(layout) {
    let room_material = puppy_surface(0.35)
    let hall_material = puppy_surface(0.12)
    let glow = gaussian_glow_material(1.4)
    // Unlit where the renderer has no emissive base (layout.mobile).
    let lamp = null
    if layout["mobile"] == true { lamp = ui_unlit_material() } else { lamp = emissive_surface() }
    let r = layout.room
    let h = layout.height
    let w = layout.wall
    let hall = layout.hall
    let door = layout.door
    let far_z = r[2] - w
    let front_z = r[3]
    let hall_side = front_z + w
    let window_holes = []
    for x in layout.windows {
        window_holes.push([x - layout.window_width / 2.0, x + layout.window_width / 2.0, layout.sill, layout.window_top])
    }
    let door_hole = [[door.x0, door.x1, 0.0, door.height]]
    let room_walls = [
        [[r[0] - w, 0.0, r[2]], [r[0], h, r[3]]],
        [[r[1], 0.0, r[2]], [r[1] + w, h, r[3]]],
    ]
    for piece in wall_boxes(r[0] - w, r[1] + w, 0.0, h, far_z, r[2], window_holes) { room_walls.push(piece) }
    // The door wall: pink on the room side, beige on the hall side.
    for piece in wall_boxes(r[0], r[1], 0.0, h, front_z, front_z + w / 2.0, door_hole) { room_walls.push(piece) }
    let hall_walls = []
    for piece in wall_boxes(r[0], r[1], 0.0, h, front_z + w / 2.0, hall_side, door_hole) { hall_walls.push(piece) }
    // Beyond the room the door wall is the hall's alone.
    hall_walls.push([[hall.x_left, 0.0, front_z], [r[0], h, hall_side]])
    hall_walls.push([[r[1], 0.0, front_z], [hall.x_right, h, hall_side]])
    // Across the hall, its two dark ends and the leg that turns away.
    hall_walls.push([[hall.turn_x, 0.0, hall.z1], [hall.right_turn_x, h, hall.z1 + w]])
    hall_walls.push([[hall.x_left - w, 0.0, front_z], [hall.x_left, h, hall.turn_z]])
    hall_walls.push([[hall.turn_x, 0.0, hall.z1], [hall.turn_x + w, h, hall.turn_z]])
    hall_walls.push([[hall.x_left, 0.0, hall.turn_z], [hall.turn_x, h, hall.turn_z + w]])
    // The right end, and the leg turning away there, open at its far end.
    let right_walls = [
        [[hall.x_right, 0.0, hall_side], [hall.x_right + w, h, hall.right_turn_z]],
        [[hall.right_turn_x - w, 0.0, hall.z1], [hall.right_turn_x, h, hall.right_turn_z]],
    ]
    // Without the pool rooms (layout.pools false) the leg ends in a wall.
    if layout["pools"] == false {
        right_walls.push([[hall.right_turn_x - w, 0.0, hall.right_turn_z], [hall.x_right + w, h, hall.right_turn_z + w]])
    }
    let right_floor = [[hall.right_turn_x, -0.1, hall.z1], [hall.x_right, 0.0, hall.right_turn_z]]
    let right_ceiling = [[hall.right_turn_x - w, h, hall.z1 + w], [hall.x_right + w, h + 0.1, hall.right_turn_z]]
    let hall_floors = [
        [[hall.x_left, -0.1, hall_side], [hall.x_right, 0.0, hall.z1]],
        [[hall.x_left, -0.1, hall.z1], [hall.turn_x, 0.0, hall.turn_z]],
    ]
    let ceilings = [
        [[r[0] - w, h, far_z], [r[1] + w, h + 0.1, front_z]],
    ]
    let hall_ceilings = [
        [[hall.x_left - w, h, front_z], [hall.x_right + w, h + 0.1, hall.z1 + w]],
        [[hall.x_left - w, h, hall.z1], [hall.turn_x + w, h + 0.1, hall.turn_z + w]],
    ]
    // Baseboards around the room, broken by the door.
    let baseboards = [
        [[r[0], 0.0, r[2]], [r[0] + 0.02, 0.12, r[3]]],
        [[r[1] - 0.02, 0.0, r[2]], [r[1], 0.12, r[3]]],
        [[r[0], 0.0, r[2]], [r[1], 0.12, r[2] + 0.02]],
        [[r[0], 0.0, r[3] - 0.02], [door.x0, 0.12, r[3]]],
        [[door.x1, 0.0, r[3] - 0.02], [r[1], 0.12, r[3]]],
    ]
    let planks = plank_boxes(r[0], r[1], r[2], r[3])
    let solids = []
    for piece in room_walls { solids.push(piece) }
    for piece in hall_walls { solids.push(piece) }
    for piece in hall_floors { solids.push(piece) }
    for piece in right_walls { solids.push(piece) }
    solids.push(right_floor)
    solids.push([[r[0], -0.1, r[2]], [r[1], 0.0, r[3]]])
    solids.push([[door.x0, -0.1, front_z], [door.x1, 0.0, hall_side]])
    let light = layout.hall_light
    let leg_x = (hall.right_turn_x + hall.x_right) / 2.0
    let room_view = T {
        name = "puppy_room_room_view"
        CombineMesh {
            name = "puppy_room_surfaces"
            room_material
            for piece in room_walls { box_mesh(piece[0], piece[1], PINK) }
            for piece in ceilings { box_mesh(piece[0], piece[1], CEILING) }
            for piece in baseboards { box_mesh(piece[0], piece[1], TRIM) }
            box_mesh([r[0], -0.04, r[2]], [r[1], -PLANK_THICKNESS, r[3]], SEAM_COLOR)
            for p in planks { box_mesh(p.a, p.b, p.color) }
            // The threshold under the door.
            box_mesh([door.x0, -0.04, front_z], [door.x1, 0.0, hall_side], PLANK_TONES[1])
        }
        T.position((r[0] + r[1]) / 2.0, h - 0.35, (r[2] + r[3]) / 2.0) {
            PL.color(1.0, 0.92, 0.88).intensity(1.8).distance(5.0) { name = "puppy_room_fill" }
        }
    }
    let hall_view = T {
        name = "puppy_room_hall_view"
        CombineMesh {
            name = "puppy_room_hall_surfaces"
            hall_material
            for piece in hall_walls { box_mesh(piece[0], piece[1], BEIGE) }
            for piece in hall_floors { box_mesh(piece[0], piece[1], CARPET) }
            for piece in hall_ceilings { box_mesh(piece[0], piece[1], CEILING) }
        }
        // The hall's ceiling light.
        T.position(light[0], h - 0.03, light[2]) {
            name = "puppy_room_hall_light"
            T.scale(0.34, 0.06, 0.34) { lamp R.sphere() { C.rgba(1.0, 0.93, 0.80, 1.0) } }
            T.position(0.0, -0.06, 0.0) { Raycastable.disabled() glow glow_point(0.35, [1.0, 0.88, 0.66, 0.6]) }
            T.position(0.0, -0.3, 0.0) {
                PL.color(1.0, 0.90, 0.74).intensity(2.4).distance(layout.hall_light_reach) { name = "puppy_room_hall_lamp" }
            }
        }
    }
    let right_hall = T {
        name = "puppy_room_right_hall_view"
        CombineMesh {
            name = "puppy_room_right_hall_surfaces"
            hall_material
            for piece in right_walls { box_mesh(piece[0], piece[1], BEIGE) }
            box_mesh(right_floor[0], right_floor[1], CARPET)
            box_mesh(right_ceiling[0], right_ceiling[1], CEILING)
        }
        // Daylight from the pool rooms, fading back up the leg.
        T.position(leg_x, h - 0.6, hall.right_turn_z - 0.8) {
            PL.color(1.0, 0.88, 0.62).intensity(layout.leg_light_intensity).distance(layout.leg_light_reach) {
                name = "puppy_room_right_hall_daylight"
            }
        }
    }
    let root = T {
        name = "puppy_room_shell"
        room_view
        hall_view
        right_hall
        T {
            name = "puppy_room_solids"
            for piece in solids { box_solid(piece[0], piece[1]) }
        }
    }
    return { root = root room = room_view hall = hall_view right_hall = right_hall }
}
