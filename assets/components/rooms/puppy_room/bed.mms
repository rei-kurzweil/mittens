import { box_mesh, box_solid } from "./shell.mms"

// The princess bed: white, its headboard against the room's left wall
// (arched, with a pink tufted panel), four posts with ball finials, white
// sheets, a pink blanket over the foot two thirds with a white sheet folded
// back over it, and five pillows against the headboard (three large behind,
// two smaller in front). Rigid for now; the pillows and blanket become soft
// later (docs/task/soft-furnishing-assets.md).
//
// head_x: the wall's x; the bed runs +x from it. center_z: its middle across.
// Returns { root, top (the mattress top's height) }.

let WHITE = [0.98, 0.96, 0.95]
let SHEET = [0.97, 0.97, 0.98]
let BLANKET = [0.96, 0.66, 0.78]
let TUFT = [0.97, 0.78, 0.86]
let PILLOWS_BACK = [[0.98, 0.97, 0.97], [0.97, 0.80, 0.87], [0.98, 0.97, 0.97]]
let PILLOWS_FRONT = [[0.95, 0.62, 0.76], [0.95, 0.62, 0.76]]
let LENGTH = 2.1
let WIDTH = 1.7
let BASE_TOP = 0.42
let MATTRESS_TOP = 0.66

export fn puppy_room_bed(head_x, center_z, material) {
    let z0 = center_z - WIDTH / 2.0
    let z1 = center_z + WIDTH / 2.0
    let foot_x = head_x + LENGTH
    let blanket_x = head_x + LENGTH * 0.36
    let posts = [
        [head_x + 0.06, z0 + 0.06, 1.62], [head_x + 0.06, z1 - 0.06, 1.62],
        [foot_x - 0.04, z0 + 0.06, 0.98], [foot_x - 0.04, z1 - 0.06, 0.98],
    ]
    let root = T {
        name = "puppy_room_bed"
        CombineMesh {
            name = "puppy_room_bed_frame"
            material
            // Base, mattress (the sheet) and the boards.
            box_mesh([head_x + 0.08, 0.10, z0 + 0.02], [foot_x - 0.02, BASE_TOP, z1 - 0.02], WHITE)
            box_mesh([head_x + 0.10, BASE_TOP, z0 + 0.05], [foot_x - 0.06, MATTRESS_TOP, z1 - 0.05], SHEET)
            box_mesh([head_x + 0.02, 0.0, z0], [head_x + 0.10, 1.32, z1], WHITE)
            box_mesh([head_x + 0.10, 0.78, z0 + 0.16], [head_x + 0.115, 1.26, z1 - 0.16], TUFT)
            box_mesh([foot_x - 0.08, 0.0, z0], [foot_x, 0.82, z1], WHITE)
            // The headboard's arch: a flattened disc whose lower half hides in the board.
            T.position(head_x + 0.06, 1.32, center_z).rotation(0.0, 0.0, Math.pi / 2.0).scale(0.62, 0.08, 1.0) {
                R.cylinder(WIDTH / 2.0 - 0.06, 1.0, 32) { C.rgba(WHITE[0], WHITE[1], WHITE[2], 1.0) }
            }
            for post in posts {
                T.position(post[0], post[2] / 2.0, post[1]) {
                    R.cylinder(0.04, post[2], 16) { C.rgba(WHITE[0], WHITE[1], WHITE[2], 1.0) }
                }
                T.position(post[0], post[2] + 0.05, post[1]).scale(0.11, 0.11, 0.11) {
                    R.sphere() { C.rgba(WHITE[0], WHITE[1], WHITE[2], 1.0) }
                }
            }
            // The blanket over the foot, hanging down both sides, with the
            // sheet folded back over its head end.
            box_mesh([blanket_x, MATTRESS_TOP, z0 + 0.02], [foot_x - 0.07, MATTRESS_TOP + 0.04, z1 - 0.02], BLANKET)
            box_mesh([blanket_x, 0.30, z0], [foot_x - 0.07, MATTRESS_TOP + 0.04, z0 + 0.03], BLANKET)
            box_mesh([blanket_x, 0.30, z1 - 0.03], [foot_x - 0.07, MATTRESS_TOP + 0.04, z1], BLANKET)
            T.position(blanket_x + 0.05, MATTRESS_TOP + 0.05, center_z).rotation(Math.pi / 2.0, 0.0, 0.0).scale(0.12, WIDTH - 0.02, 0.07) {
                R.cylinder(0.5, 1.0, 20) { C.rgba(SHEET[0], SHEET[1], SHEET[2], 1.0) }
            }
            // Pillows: ellipsoids leaning back against the headboard.
            for i in range(3) {
                let z = z0 + WIDTH / 6.0 + i * WIDTH / 3.0
                let c = PILLOWS_BACK[i]
                T.position(head_x + 0.26, MATTRESS_TOP + 0.26, z).rotation(0.0, 0.0, 0.32).scale(0.20, 0.54, 0.58) {
                    R.sphere() { C.rgba(c[0], c[1], c[2], 1.0) }
                }
            }
            for i in range(2) {
                let z = center_z + (i - 0.5) * 0.52
                let c = PILLOWS_FRONT[i]
                T.position(head_x + 0.48, MATTRESS_TOP + 0.18, z).rotation(0.0, 0.0, 0.5).scale(0.16, 0.38, 0.46) {
                    R.sphere() { C.rgba(c[0], c[1], c[2], 1.0) }
                }
            }
        }
        T {
            name = "puppy_room_bed_solids"
            box_solid([head_x + 0.02, 0.0, z0], [foot_x, MATTRESS_TOP, z1])
            box_solid([head_x + 0.02, 0.0, z0], [head_x + 0.10, 1.32, z1])
        }
    }
    return { root = root top = MATTRESS_TOP }
}
