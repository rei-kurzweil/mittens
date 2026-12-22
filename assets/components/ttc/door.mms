import { brushed_metal } from "./ttc_materials.mms"

// A TTC car's sliding doorway door, a part for the new car: two leaves
// meeting in the middle, each with a rounded window (a stadium 1.8 times
// taller than it is wide, open) and a black rubber gasket along its
// meeting edge. The engine has no MMS CSG component yet
// (docs/task/csg-system-first-slice.md), so the opening is built round:
// strips above, below and beside it, and at each round end two corner
// pieces (a square less a quarter circle, R.polygon) on the front and back
// faces, with a ring of thin chord boxes for the opening's inside surface. set_open(t) slides the leaves
// apart: 0 closed, 1 fully open (each leaf moved its own width aside).
//
// Frame: the doorway's bottom middle at the origin, the door in the local
// XY plane (leaves slide along X, thickness along Z). Drawing only: the car
// owns collision. options: name, width (the doorway's, 1.4 m), height
// (2.1 m). Returns { root, left, right, set_open(t), width, height }.
type TtcDoorOptions = { name: str, width?: f32, height?: f32 }

// Thin enough to slide inside the car wall when open (the wall is 8 cm).
let THICK = 0.02
let GASKET = 0.03
let GASKET_COLOR = [0.02, 0.02, 0.02]
let LEAF_COLOR = [0.86, 0.86, 0.88]
// The window: width as a fraction of a leaf, its height 1.8 times that,
// centred this high above the floor.
let WINDOW_WIDTH = 0.45
let WINDOW_ASPECT = 1.8
let WINDOW_CENTRE = 1.45
// Points along each quarter of the window's round ends, and chord boxes
// round each half circle for the opening's inside surface.
let ARC_STEPS = 12
let REVEAL_STEPS = 24

// The top-left corner of a round end's bounding square less its quarter
// circle, round the circle's centre: from the straight edge's top, along
// the arc to its peak, then the square's corner.
fn corner_points(radius: f32) -> any {
    let points = [[-radius, 0.0]]
    for k in range(1, ARC_STEPS) {
        let a = Math.pi - (Math.pi / 2.0) * k / ARC_STEPS
        points.push([radius * Math.cos(a), radius * Math.sin(a)])
    }
    points.push([0.0, radius])
    points.push([-radius, radius])
    return points
}

// Turns (about Z) of the top-left corner onto a round end's two corners,
// as [front, back]: the top end's top-left and top-right, the bottom end's
// bottom-right and bottom-left. A back face uses the mirror corner's turn.
fn corner_turns(end: f32) -> any {
    if end > 0.0 { return [[0.0, -Math.pi / 2.0], [-Math.pi / 2.0, 0.0]] }
    return [[Math.pi, Math.pi / 2.0], [Math.pi / 2.0, Math.pi]]
}

fn corner_face(x: f32, y: f32, turn: f32, radius: f32, back: bool) -> any {
    // One polygon mesh per window size (every corner turns the same one).
    let key = "ttc/door/window_corner/" + Math.round(radius * 1000.0)
    let z = THICK / 2.0
    let flip = 0.0
    if back {
        z = -THICK / 2.0
        flip = Math.pi
    }
    return T.position(x, y, z).rotation(0.0, flip, 0.0) {
        T.rotation(0.0, 0.0, turn) {
            R.polygon(key, corner_points(radius)) { C.rgba(LEAF_COLOR[0], LEAF_COLOR[1], LEAF_COLOR[2], 1.0) }
        }
    }
}

// A slab of the leaf from x0 to x1 and y0 to y1 (leaf frame, z centred).
fn strip(x0: f32, x1: f32, y0: f32, y1: f32) -> any {
    return T.position((x0 + x1) / 2.0, (y0 + y1) / 2.0, 0.0).scale(x1 - x0, y1 - y0, THICK) {
        R.cube() { C.rgba(LEAF_COLOR[0], LEAF_COLOR[1], LEAF_COLOR[2], 1.0) }
    }
}

// One leaf, its meeting edge at x = 0 and the rest toward `side` (-1 left,
// 1 right): the leaf with its open window and the gasket.
fn leaf(name: str, side: f32, leaf_width: f32, height: f32) -> any {
    let metal = brushed_metal()
    let window_width = leaf_width * WINDOW_WIDTH
    let radius = window_width / 2.0
    // The stadium: straight sides 2 * half_segment long, round ends of radius.
    let half_segment = (window_width * WINDOW_ASPECT) / 2.0 - radius
    let centre_x = side * leaf_width / 2.0
    let x_lo = Math.min(0.0, side * leaf_width)
    let x_hi = Math.max(0.0, side * leaf_width)
    let bottom = WINDOW_CENTRE - half_segment - radius
    let top = WINDOW_CENTRE + half_segment + radius
    // Strips: below and above the window, and beside it for its full
    // height (the round ends' corners are polygons, below).
    let strips = [[x_lo, x_hi, 0.0, bottom], [x_lo, x_hi, top, height],
        [x_lo, centre_x - radius, bottom, top], [centre_x + radius, x_hi, bottom, top]]
    return T {
        name = name
        CombineMesh {
            name = name + "_panel"
            metal.material
            Texture.with_uri(metal.uri)
            TextureFiltering.linear()
            for one in strips { strip(one[0], one[1], one[2], one[3]) }
            // Each round end's two corners, front (+Z) and back (-Z): the
            // top-left corner turned into place; a back face is the mirror
            // corner's front turned half round Y.
            for end in [1.0, -1.0] {
                for corner in corner_turns(end) {
                    corner_face(centre_x, WINDOW_CENTRE + end * half_segment, corner[0], radius, false)
                    corner_face(centre_x, WINDOW_CENTRE + end * half_segment, corner[1], radius, true)
                }
            }
            // The opening's inside: chord boxes round each round end.
            for end in [1.0, -1.0] {
                for k in range(REVEAL_STEPS) {
                    let step = Math.pi / REVEAL_STEPS
                    let a = (k + 0.5) * step
                    if end < 0.0 { a = a + Math.pi }
                    let chord = 2.0 * radius * Math.sin(step / 2.0) + 0.002
                    T.position(centre_x + (radius + 0.0025) * Math.cos(a), WINDOW_CENTRE + end * half_segment + (radius + 0.0025) * Math.sin(a), 0.0)
                        .rotation(0.0, 0.0, a + Math.pi / 2.0).scale(chord, 0.005, THICK) {
                        R.cube() { C.rgba(LEAF_COLOR[0], LEAF_COLOR[1], LEAF_COLOR[2], 1.0) }
                    }
                }
            }
        }
        // The window is left open (a pane flattened from a capsule had
        // badly skewed normals and looked melted).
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
    return { root = root left = left right = right set_open = set_open width = width height = height }
}
