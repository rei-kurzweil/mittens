import { brushed_metal } from "./ttc_materials.mms"
import { cartoon_glass, CARTOON_GLASS_MATCAP } from "../materials/cartoon_glass.mms"

// A TTC car's sliding doorway door, a part for the new car: two leaves
// meeting in the middle, each with a rounded window (a stadium 1.8 times
// taller than it is wide, glazed) and a black rubber gasket along its
// meeting edge. The engine has no MMS CSG component yet
// (docs/task/csg-system-first-slice.md), so the window's opening is built
// from horizontal strips round it, its rounded ends stepped in ARC_ROWS
// rows each (never wider than the stadium, so the pane covers the steps'
// gaps and the steps overlap its edge). set_open(t) slides the leaves
// apart: 0 closed, 1 fully open (each leaf moved its own width aside).
//
// Frame: the doorway's bottom middle at the origin, the door in the local
// XY plane (leaves slide along X, thickness along Z). Drawing only: the car
// owns collision. options: name, width (the doorway's, 1.4 m), height
// (2.1 m). Returns { root, set_open(t), width, height }.
type TtcDoorOptions = { name: str, width?: f32, height?: f32 }

let THICK = 0.04
let GASKET = 0.03
let GASKET_COLOR = [0.02, 0.02, 0.02]
let LEAF_COLOR = [0.86, 0.86, 0.88]
// The window: width as a fraction of a leaf, its height 1.8 times that,
// centred this high above the floor.
let WINDOW_WIDTH = 0.45
let WINDOW_ASPECT = 1.8
let WINDOW_CENTRE = 1.45
let ARC_ROWS = 8

let shared = { glass = null }
fn glass_material() -> any {
    if !shared.glass { shared.glass = cartoon_glass(1.0, 1.05) }
    return shared.glass
}

// A slab of the leaf from x0 to x1 and y0 to y1 (leaf frame, z centred).
fn strip(x0: f32, x1: f32, y0: f32, y1: f32) -> any {
    return T.position((x0 + x1) / 2.0, (y0 + y1) / 2.0, 0.0).scale(x1 - x0, y1 - y0, THICK) {
        R.cube() { C.rgba(LEAF_COLOR[0], LEAF_COLOR[1], LEAF_COLOR[2], 1.0) }
    }
}

// One leaf, its meeting edge at x = 0 and the rest toward `side` (-1 left,
// 1 right): the leaf with its window opening, the glass, and the gasket.
fn leaf(name: str, side: f32, leaf_width: f32, height: f32) -> any {
    let metal = brushed_metal()
    let window_width = leaf_width * WINDOW_WIDTH
    let radius = window_width / 2.0
    // R.capsule_y(radius, half_segment): height 2 * (radius + half_segment).
    let half_segment = (window_width * WINDOW_ASPECT) / 2.0 - radius
    let centre_x = side * leaf_width / 2.0
    let x_lo = Math.min(0.0, side * leaf_width)
    let x_hi = Math.max(0.0, side * leaf_width)
    let bottom = WINDOW_CENTRE - half_segment - radius
    let top = WINDOW_CENTRE + half_segment + radius
    // Strips: below and above the window, then rows beside it.
    let strips = [[x_lo, x_hi, 0.0, bottom], [x_lo, x_hi, top, height]]
    fn beside(y0: f32, y1: f32, half_width: f32) {
        strips.push([x_lo, centre_x - half_width, y0, y1])
        strips.push([centre_x + half_width, x_hi, y0, y1])
    }
    beside(WINDOW_CENTRE - half_segment, WINDOW_CENTRE + half_segment, radius)
    let row = radius / ARC_ROWS
    for k in range(ARC_ROWS) {
        // The row's half width at its edge farther from the centre (the
        // narrower one), so the opening never pokes outside the stadium.
        let out = (k + 1) * row
        let half_width = Math.sqrt(Math.max(radius * radius - out * out, 0.0))
        beside(WINDOW_CENTRE + half_segment + k * row, WINDOW_CENTRE + half_segment + out, half_width)
        beside(WINDOW_CENTRE - half_segment - out, WINDOW_CENTRE - half_segment - k * row, half_width)
    }
    return T {
        name = name
        CombineMesh {
            name = name + "_panel"
            metal.material
            Texture.with_uri(metal.uri)
            TextureFiltering.linear()
            for one in strips { strip(one[0], one[1], one[2], one[3]) }
        }
        // The pane: the stadium, flattened into the leaf.
        T.position(centre_x, WINDOW_CENTRE, 0.0).scale(1.0, 1.0, 0.01 / (2.0 * radius)) {
            Raycastable.disabled()
            R.capsule_y(radius, half_segment) {
                glass_material()
                Texture.with_uri(CARTOON_GLASS_MATCAP)
                C.rgba(0.92, 0.96, 1.0, 1.0)
                Opacity.opacity(0.42)
            }
        }
        // The gasket along the meeting edge.
        T.position(side * GASKET / 2.0, height / 2.0, 0.0).scale(GASKET, height, THICK + 0.012) {
            R.cube() { metal.material C.rgba(GASKET_COLOR[0], GASKET_COLOR[1], GASKET_COLOR[2], 1.0) }
        }
    }
}

export fn ttc_door(options: TtcDoorOptions) -> any {
    let width = 1.4
    let height = 2.1
    if options.width != null { width = options.width }
    if options.height != null { height = options.height }
    let leaf_width = width / 2.0
    let left = leaf(options.name + "_left", -1.0, leaf_width, height)
    let right = leaf(options.name + "_right", 1.0, leaf_width, height)
    let root = T { name = options.name left right }
    fn set_open(t: f32) {
        let slide = leaf_width * Math.clamp(t, 0.0, 1.0)
        left.update_transform([-slide, 0.0, 0.0])
        right.update_transform([slide, 0.0, 0.0])
    }
    return { root = root set_open = set_open width = width height = height }
}
