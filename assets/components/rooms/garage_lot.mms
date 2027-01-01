import { f32, str, vec3 } from "types"
import { ground_surface, surface_box } from "../materials/ground_surfaces.mms"
import { destroyable_boxes } from "../destroyable_boxes.mms"
import { cartoon_grass } from "../materials/cartoon_grass.mms"
import { pastel_sky } from "../backgrounds/pastel_sky.mms"
import { gaussian_clouds } from "../backgrounds/gaussian_clouds.mms"
import { chain_link_fence, FENCE_PANEL } from "../fences/chain_link.mms"
import { palm_tree } from "../plants/palm_tree.mms"
import { ENTRANCE } from "./repair_garage.mms"
import { STORE } from "./garage_tunnel.mms"

// Outside repair_garage.mms's entranceway, in the garage's coordinates: the plain
// concrete building the garage is in, a parking lot in front of it (-Z), seven
// spaces a side, with a cliff along its left (-X) edge and a chain-link fence round
// the rest, a palm arching over the roof, a bright sky and five splat clouds.
//
// Its light is the outside's too: it has no shadows, so fade it as you go in
// (bright_doorway.mms's on_daylight).
//
// Returns { root, set_daylight(amount) }.

type Lot = { half: f32, end: f32, lane: f32, apron: f32, spaces: f32, space_width: f32, space_length: f32 }
// It starts at the entranceway. `half` is half its width.
export let LOT: Lot = {
    half = 10.0, end = -35.6, lane = 8.0, apron = 5.2
    spaces = 7, space_width = 2.8, space_length = 5.2
}
// The building round the garage, its outer faces.
type Facility = { half: f32, front: f32, back: f32, top: f32 }
export let FACILITY: Facility = { half = 10.0, front = ENTRANCE.z - 0.3, back = 13.6, top = 6.8 }

// High behind the building: from the lot it's over the roof, through the palm.
let SUN = [0.34, 0.74, 0.58]
let SUN_INTENSITY = 1.6
let FILL_INTENSITY = 0.65

let WALL = 0.3
let PAINT_LINE = 0.12
let JOINT = 0.02
// The joints' tops, a little lower than the slabs'.
let JOINT_TOP = -0.01
let WALLS = [0.84, 0.85, 0.86]
let ROOF = [0.66, 0.67, 0.70]
let PAVING = [0.70, 0.71, 0.72]
let LANE = [0.62, 0.63, 0.65]
let UNDER = [0.34, 0.35, 0.37]
let DIRT = [0.52, 0.42, 0.33]
// Blasts and shots cut it, in pieces this size (m).
let PAVING_CHUNK = 2.0
// How thick it all is over the dirt.
let PAVING_DEPTH = 0.3
let LINE = [0.98, 0.98, 0.97]
let ROCK = [0.70, 0.62, 0.56]
let GRASS = [0.50, 0.80, 0.36]
// Where there's a room right under the grass.
let UNDERMINED = { x1 = STORE.x1 + 0.4, z0 = STORE.z0 - 0.4, z1 = STORE.z1 + 0.4 }
// How far the grass goes.
let FAR = 150.0

fn span(x0: f32, x1: f32, y0: f32, y1: f32, z0: f32, z1: f32, color: any, surface: any, collide: bool) -> any {
    return surface_box([(x0 + x1) / 2.0, (y0 + y1) / 2.0, (z0 + z1) / 2.0], [x1 - x0, y1 - y0, z1 - z0], color, surface, collide)
}
fn noise(seed: f32) -> f32 {
    let value = Math.sin(seed * 12.9898 + 78.233) * 43758.5453
    return value - Math.floor(value)
}

fn facility(name: str, concrete: any) -> any {
    let half = FACILITY.half
    let front = FACILITY.front
    let inner = FACILITY.front + WALL
    let back = FACILITY.back
    let top = FACILITY.top
    let roof = top - 0.5
    let low = ENTRANCE.x - ENTRANCE.width / 2.0
    let high = ENTRANCE.x + ENTRANCE.width / 2.0
    return T {
        name = name
        span(-half, low, 0.0, top, front, inner, WALLS, concrete, true)
        span(high, half, 0.0, top, front, inner, WALLS, concrete, true)
        span(low, high, ENTRANCE.height, top, front, inner, WALLS, concrete, true)
        span(-half, -half + WALL, 0.0, top, inner, back, WALLS, concrete, true)
        span(half - WALL, half, 0.0, top, inner, back, WALLS, concrete, true)
        span(-half + WALL, half - WALL, 0.0, top, back - WALL, back, WALLS, concrete, true)
        span(-half + WALL, half - WALL, roof - 0.3, roof, inner, back - WALL, ROOF, concrete, true)
    }
}

// Concrete slabs, the white lines and the dark joints between them, side by side:
// one layer that can be blown up, as thick as it goes down to the dirt. No two of its
// boxes overlap, or their cut faces would flicker where they coincide.
fn paving(name: str) -> any {
    let concrete = ground_surface("concrete", "middle")
    let paint = ground_surface("road", "middle")
    let start = ENTRANCE.z
    let first = start - LOT.apron
    let last = first - LOT.spaces * LOT.space_width
    let lane = LOT.lane / 2.0
    let outer = lane + LOT.space_length
    let bottom = -PAVING_DEPTH
    let slabs = []
    let lanes = []
    let lines = []
    let joints = []
    // Adds to one of those the box between x0 and x1 (in either order), up to `top`.
    fn add(boxes: any, x0: f32, x1: f32, top: f32, z0: f32, z1: f32) {
        boxes.push({
            position = [(x0 + x1) / 2.0, (bottom + top) / 2.0, (z0 + z1) / 2.0]
            size = [Math.abs(x1 - x0), top - bottom, z1 - z0]
        })
    }
    for k in range(5) {
        let x = -LOT.half + k * LOT.half * 0.4
        let wide = LOT.half * 0.4 - JOINT
        add(slabs, x, x + wide, 0.0, first + PAINT_LINE / 2.0, start)
        add(slabs, x, x + wide, 0.0, LOT.end, last - PAINT_LINE / 2.0)
        add(joints, x + wide, x + wide + JOINT, JOINT_TOP, first + PAINT_LINE / 2.0, start)
        add(joints, x + wide, x + wide + JOINT, JOINT_TOP, LOT.end, last - PAINT_LINE / 2.0)
    }
    for i in range(LOT.spaces) {
        let z1 = first - i * LOT.space_width - PAINT_LINE / 2.0
        let z0 = z1 - LOT.space_width + PAINT_LINE
        // Where no lines are, the slabs close up over their width.
        let high = z1
        if i == 0 { high = z1 + PAINT_LINE - JOINT }
        let low = z0 - PAINT_LINE + JOINT
        add(lanes, -lane, lane, 0.0, low, high)
        for side in [-1.0, 1.0] {
            add(slabs, side * (lane + JOINT), side * outer, 0.0, z0, z1)
            add(lanes, side * (outer + JOINT), side * LOT.half, 0.0, low, high)
        }
    }
    for i in range(LOT.spaces + 1) {
        let z = first - i * LOT.space_width
        for side in [-1.0, 1.0] {
            add(lines, side * (lane + JOINT), side * outer, 0.002, z - PAINT_LINE / 2.0, z + PAINT_LINE / 2.0)
        }
    }
    // Along the lane and the verges, then across them between their slabs.
    for side in [-1.0, 1.0] {
        for x in [lane, outer] {
            add(joints, side * x, side * (x + JOINT), JOINT_TOP, last - PAINT_LINE / 2.0, first + PAINT_LINE / 2.0)
        }
    }
    for i in range(LOT.spaces + 1) {
        let z = first + PAINT_LINE / 2.0 - JOINT
        if i > 0 { z = first - i * LOT.space_width - PAINT_LINE / 2.0 }
        add(joints, -lane, lane, JOINT_TOP, z, z + JOINT)
        for side in [-1.0, 1.0] { add(joints, side * (outer + JOINT), side * LOT.half, JOINT_TOP, z, z + JOINT) }
    }
    return T {
        name = name
        destroyable_boxes(name + "_slabs", slabs, PAVING, concrete.material, concrete.uri, PAVING_CHUNK, null)
        destroyable_boxes(name + "_lanes", lanes, LANE, concrete.material, concrete.uri, PAVING_CHUNK, null)
        destroyable_boxes(name + "_lines", lines, LINE, paint.material, paint.uri, PAVING_CHUNK, null)
        destroyable_boxes(name + "_joints", joints, UNDER, paint.material, paint.uri, PAVING_CHUNK, null)
        span(-LOT.half, LOT.half, -PAVING_DEPTH - 0.6, -PAVING_DEPTH, LOT.end, start, DIRT, ground_surface("dirt", "middle"), true)
    }
}

// Jagged rock in two steps with grass on top, its foot along the lot's edge.
fn cliff(name: str) -> any {
    let rock = ground_surface("rock", "far")
    let edge = -LOT.half
    let south = FACILITY.back + 10.0
    let north = LOT.end - 24.0
    let step = 3.4
    let count = Math.floor((south - north) / step)
    let root = T {
        name = name
        // The mass behind, and a flat solid face along the lot.
        span(edge - 40.0, edge - 5.0, 0.0, 9.0, north, south, ROCK, rock, true)
        T.position(edge - 2.5, 4.0, (north + south) / 2.0) {
            Zone.cube([2.5, 4.0, (south - north) / 2.0]) { Collidable.static().friction(0.85) {} }
        }
    }
    // Turned boxes, none reaching past the edge: the rock texture is laid by
    // world position, so they read as one broken face.
    fn slab(x: f32, z: f32, height: f32, depth: f32, seed: f32) {
        let yaw = (noise(seed) - 0.5) * 0.5
        let lean = (noise(seed + 1.0) - 0.5) * 0.12
        let wide = step * (1.25 + 0.35 * noise(seed + 2.0))
        let reach = (depth * Math.cos(yaw) + wide * Math.abs(Math.sin(yaw))) / 2.0 + 0.06 * height
        let piece = T.position(x - reach, height / 2.0 - 0.4, z).rotation(0.0, yaw, lean) {
            surface_box([0.0, 0.0, 0.0], [depth, height + 0.8, wide], ROCK, rock, false)
        }
        root.attach(piece)
    }
    for i in range(count) {
        let z = south - (i + 0.5) * step
        let seed = i * 7.3
        slab(edge - 0.1 - 0.5 * noise(seed + 3.0), z, 3.6 + 2.6 * noise(seed + 4.0), 2.6, seed)
        slab(edge - 1.9 - 0.8 * noise(seed + 5.0), z + step * 0.4, 7.4 + 2.8 * noise(seed + 6.0), 4.2, seed + 40.0)
    }
    return root
}

// Grass all round, and on the cliff; none under the building.
fn meadow(name: str) -> any {
    let grass = cartoon_grass("far", {
        albedo = GRASS, shade_color = [0.40, 0.55, 0.42], lit_threshold = 1.2, fade_near = 12.0, fade_far = 20.0
    })
    let half = FACILITY.half
    fn patch(x0: f32, x1: f32, top: f32, thick: f32, z0: f32, z1: f32) -> any {
        return T.position((x0 + x1) / 2.0, top - thick / 2.0, (z0 + z1) / 2.0).scale(x1 - x0, thick, z1 - z0) {
            R.cube() { grass Texture.with_uri("assets/textures/grass/cartoon-grass-tufts.png") TextureFiltering.linear() }
            Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} }
        }
    }
    return T {
        name = name
        patch(-FAR, -half, 0.0, 1.0, -FAR, FAR)
        // Thin over the room underground (garage_tunnel.mms).
        patch(half, UNDERMINED.x1, 0.0, 1.0, -FAR, UNDERMINED.z0)
        patch(half, UNDERMINED.x1, 0.0, 0.18, UNDERMINED.z0, UNDERMINED.z1)
        patch(half, UNDERMINED.x1, 0.0, 1.0, UNDERMINED.z1, FAR)
        patch(UNDERMINED.x1, FAR, 0.0, 1.0, -FAR, FAR)
        patch(-half, half, 0.0, 1.0, -FAR, LOT.end)
        patch(-half, half, 0.0, 1.0, FACILITY.back, FAR)
        patch(-half - 40.4, -half - 4.6, 9.25, 0.5, LOT.end - 24.4, FACILITY.back + 10.4)
    }
}

// The fence up the right side and across the end: half of each is real wires,
// half a texture, to compare (chain_link.mms). The wires are nearest the building.
fn fences(name: str) -> any {
    let x = LOT.half - 0.05
    let side = Math.floor((FACILITY.front - LOT.end) / FENCE_PANEL + 0.5)
    let across = Math.floor(2.0 * LOT.half / FENCE_PANEL + 0.5)
    fn kinds(count: f32, mesh_first: bool) -> any {
        let list = []
        for i in range(count) {
            if (i < count / 2.0) == mesh_first { list.push("mesh") } else { list.push("texture") }
        }
        return list
    }
    return T {
        name = name
        chain_link_fence(name + "_side", [x, 0.0, LOT.end + side * FENCE_PANEL], Math.pi / 2.0, kinds(side, true))
        chain_link_fence(name + "_end", [x, 0.0, LOT.end], Math.pi, kinds(across, false))
    }
}

fn palm(name: str) -> any {
    // By the building's right front corner, leaning in over the roof.
    let degrees = Math.pi / 180.0
    return palm_tree({
        name = name, base = [11.3, 0.0, -5.0], crown = [8.4, 9.4, -5.0], glare = 0.3
        fronds = [
            { yaw = 176.0 * degrees, length = 8.0, tilt = 0.06 },
            { yaw = 143.0 * degrees, length = 7.2, tilt = -0.04 },
            { yaw = 210.0 * degrees, length = 7.6, tilt = 0.10 },
            { yaw = 104.0 * degrees, length = 6.4, tilt = -0.10 },
            { yaw = 252.0 * degrees, length = 6.8, tilt = 0.02 },
            { yaw = 52.0 * degrees, length = 5.8, tilt = -0.06 },
            { yaw = 318.0 * degrees, length = 6.0, tilt = 0.05 },
        ]
    })
}

export fn garage_lot(name: str) -> any {
    let concrete = ground_surface("concrete", "middle")
    let sun = DL.color(1.0, 0.98, 0.92).intensity(SUN_INTENSITY) { name = name + "_sun" }
    // The sky's light, on the faces turned away from the sun.
    let fill = DL.color(0.76, 0.84, 1.0).intensity(FILL_INTENSITY) { name = name + "_skylight" }
    let root = T {
        name = name
        pastel_sky(name + "_sky", SUN, [0.42, 0.58, 0.40])
        // [x, y, z, width]
        gaussian_clouds([
            [-44.0, 27.0, -84.0, 32.0],
            [26.0, 35.0, -98.0, 38.0],
            [78.0, 27.0, -28.0, 30.0],
            [-34.0, 40.0, 72.0, 34.0],
            [52.0, 31.0, 78.0, 30.0],
        ], { light_direction = SUN, ambient = 0.74, ambient_color = [0.86, 0.93, 1.0], light_color = [1.0, 0.98, 0.94]
            splats_per_bank = 36.0, opacity = 0.55, horizontal_scale = 1.5 })
        T.position(SUN[0], SUN[1], SUN[2]) { sun }
        T.position(-0.35, 0.55, -0.76) { fill }
        facility(name + "_building", concrete)
        paving(name + "_paving")
        meadow(name + "_grass")
        cliff(name + "_cliff")
        fences(name + "_fence")
        palm(name + "_palm")
    }
    fn set_daylight(amount: f32) {
        sun.set_intensity(SUN_INTENSITY * amount)
        fill.set_intensity(FILL_INTENSITY * amount)
    }
    return { root = root, set_daylight = set_daylight }
}
