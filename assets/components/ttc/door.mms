import { brushed_metal } from "./ttc_materials.mms"
import { cartoon_glass, CARTOON_GLASS_MATCAP } from "../materials/cartoon_glass.mms"

// A TTC car's sliding doorway door, a part for the new car: two leaves
// meeting in the middle, each with a rounded window (a stadium 1.8 times
// taller than it is wide, cut through the leaf with CSG and glazed) and a
// black rubber gasket along its meeting edge. set_open(t) slides the leaves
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

let shared = { glass = null }
fn glass_material() -> any {
    if !shared.glass { shared.glass = cartoon_glass(1.0, 1.05) }
    return shared.glass
}

// One leaf, its meeting edge at x = 0 and the rest toward `side` (-1 left,
// 1 right): the leaf with its window cut out, the glass, and the gasket.
fn leaf(name: str, side: f32, leaf_width: f32, height: f32) -> any {
    let metal = brushed_metal()
    let window_width = leaf_width * WINDOW_WIDTH
    let radius = window_width / 2.0
    // R.capsule_y(radius, half_segment): height 2 * (radius + half_segment).
    let half_segment = (window_width * WINDOW_ASPECT) / 2.0 - radius
    let centre_x = side * leaf_width / 2.0
    return T {
        name = name
        CSG {
            name = name + "_panel"
            Subtraction {
                T.position(centre_x, height / 2.0, 0.0).scale(leaf_width, height, THICK) {
                    R.cube() {
                        metal.material
                        Texture.with_uri(metal.uri)
                        TextureFiltering.linear()
                        C.rgba(LEAF_COLOR[0], LEAF_COLOR[1], LEAF_COLOR[2], 1.0)
                    }
                }
                // The capsule's round section, through the leaf.
                T.position(centre_x, WINDOW_CENTRE, 0.0) {
                    R.capsule_y(radius, half_segment) {}
                }
            }
        }
        // The pane: the same stadium, flattened into the leaf.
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
