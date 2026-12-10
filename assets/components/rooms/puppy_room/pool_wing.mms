import { gaussian_glow_material, glow_point } from "../../materials/glow_splat.mms"
import { indoor_pool } from "../indoor-pool.mms"
import { pool_cube_water } from "../pool_cube_water.mms"
import { box_mesh, box_solid, puppy_surface } from "./shell.mms"

// Where the hall's right leg comes out: two pool halls, one behind the
// other, like the Subway Station's but open to the sky (no roof, no slide),
// in bright golden daylight.
//
// - The glow: seen from the dark leg, its end is a bright opening, drawn as
//   glow splats in three layers like a bloom's levels: a 16 x 16 grid of
//   small ones across the opening, then 8 x 8 a little into the leg, then
//   4 x 4 further in, each larger and fainter. Its colours are a sketch of
//   the view (golden sky at the top, white tile below, the water's cyan low
//   in the middle). All one material; the scene sets its brightness by how
//   close you are (glow_strength) and draws it only from the halls.
// - The collar: the pool's doorway is wider than the leg; boxes fill the
//   rest of it.
// - The pools: built the first time each loads (build_front, build_back),
//   so their water's reflection is baked once they're drawn. The water is the
//   fountain pond's: heaving swells, reflecting the baked cube from above.
//   Each has a golden spot light high over its open top, for the sun.
//
// layout: see puppy_room.mms. Returns { root, glow, glow_material, entrance,
// front, back (what each room draws), front_box, back_box ([x0, x1, y0, y1,
// z0, z1], the halls' insides), build_front(), build_back(), doorway
// ([x, y, z], the opening's middle on the floor) }.

// Each layer: cells across, how far into the leg (m), radius per cell size,
// alpha.
let GLOW_LAYERS = [
    { cells = 16 depth = 0.05 radius = 1.4 alpha = 0.34 },
    { cells = 8 depth = 0.5 radius = 1.5 alpha = 0.18 },
    { cells = 4 depth = 1.2 radius = 1.6 alpha = 0.09 },
]
let SKY_GOLD = [1.0, 0.86, 0.50]
let TILE_WARM = [1.0, 0.94, 0.82]
let WATER = [0.70, 0.94, 1.0]
let BEIGE = [0.86, 0.80, 0.68]
let SUN = [1.0, 0.86, 0.60]

// What the opening shows at (u, v), fractions across and up.
fn view_color(u, v) {
    if v > 0.72 {
        let t = (v - 0.72) / 0.28
        return [TILE_WARM[0] + (SKY_GOLD[0] - TILE_WARM[0]) * t, TILE_WARM[1] + (SKY_GOLD[1] - TILE_WARM[1]) * t,
            TILE_WARM[2] + (SKY_GOLD[2] - TILE_WARM[2]) * t]
    }
    if v < 0.32 && u > 0.3 && u < 0.7 { return WATER }
    return TILE_WARM
}

export fn puppy_room_pool_wing(layout) {
    let hall = layout.hall
    let pool = layout.pool
    let w = layout.wall
    let x0 = hall.right_turn_x
    let x1 = hall.x_right
    let doorway_x = (x0 + x1) / 2.0
    let end_z = hall.right_turn_z
    let opening_height = 2.4
    let front_z = end_z + 0.16
    let back_z = front_z + pool.length + 0.32
    // The pool's room is centred half a metre to its +x (indoor-pool.mms).
    let middle_x = doorway_x + 0.5
    fn inside(z) {
        return [middle_x - pool.width / 2.0, middle_x + pool.width / 2.0, -1.6, pool.hall_height, z, z + pool.length]
    }

    let splats = []
    for layer in GLOW_LAYERS {
        let cell_w = (x1 - x0) / layer.cells
        let cell_h = opening_height / layer.cells
        let radius = layer.radius * Math.max(cell_w, cell_h) / 2.0
        for i in range(layer.cells) {
            for j in range(layer.cells) {
                let u = (i + 0.5) / layer.cells
                let v = (j + 0.5) / layer.cells
                let c = view_color(u, v)
                splats.push({ position = [x0 + u * (x1 - x0), v * opening_height, end_z - layer.depth]
                    radius = radius color = [c[0], c[1], c[2], layer.alpha] })
            }
        }
    }
    let glow_material = gaussian_glow_material(1.0)
    let glow = T {
        name = "puppy_room_pool_glow"
        Raycastable.disabled()
        glow_material
        for splat in splats {
            T.position(splat.position[0], splat.position[1], splat.position[2]) { glow_point(splat.radius, splat.color) }
        }
    }

    let collar = [
        [[doorway_x - 1.25, 0.0, end_z], [x0 - w, opening_height, front_z]],
        [[x1 + w, 0.0, end_z], [doorway_x + 1.25, opening_height, front_z]],
    ]
    let entrance = T {
        name = "puppy_room_pool_entrance"
        CombineMesh {
            name = "puppy_room_pool_collar"
            puppy_surface(0.12)
            for piece in collar { box_mesh(piece[0], piece[1], BEIGE) }
        }
    }

    fn sun(z) {
        // Turning +Z a quarter about +X points it straight down.
        return T.position(middle_x, pool.hall_height + 4.0, z + pool.length / 2.0).rotation(Math.pi / 2.0, 0.0, 0.0) {
            SL.color(SUN[0], SUN[1], SUN[2]).intensity(pool.sun_intensity).distance(pool.hall_height + 16.0)
                .angle(0.85).penumbra(0.4) { name = "puppy_room_pool_sun" }
        }
    }
    let front_holder = T { name = "puppy_room_pool_front_holder" }
    let back_holder = T { name = "puppy_room_pool_back_holder" }
    let front = T { name = "puppy_room_pool_front" front_holder sun(front_z) }
    let back = T { name = "puppy_room_pool_back" back_holder sun(back_z) }
    let state = { front = false back = false }
    fn build(holder, z, back_doorway) {
        let hall_root = indoor_pool([0.0, 0.0, 0.0], pool.width, pool.length, pool.basin_width, pool.basin_length,
            true, false, { hall_height = pool.hall_height sky_windows = true roof = false slide = false
                back_doorway = back_doorway water = pool_cube_water({ size = 256 waves = true }) })
        let placed = T.position(doorway_x, 0.0, z) { hall_root }
        holder.attach(placed)
    }
    fn build_front() {
        if state.front { return }
        state.front = true
        build(front_holder, front_z, true)
        print("[puppy-room] front pool built")
    }
    fn build_back() {
        if state.back { return }
        state.back = true
        build(back_holder, back_z, false)
        print("[puppy-room] back pool built")
    }

    let root = T {
        name = "puppy_room_pool_wing"
        glow
        entrance
        T {
            name = "puppy_room_pool_collar_solids"
            for piece in collar { box_solid(piece[0], piece[1]) }
        }
        front
        back
    }
    return { root = root glow = glow glow_material = glow_material entrance = entrance front = front back = back
        front_box = inside(front_z) back_box = inside(back_z) build_front = build_front build_back = build_back
        doorway = [doorway_x, 0.0, end_z] }
}
