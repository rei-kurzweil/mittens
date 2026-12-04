// A bed, a stand-in for a GLB model: a wooden frame and headboard, a
// mattress, pillows along the head (pillow.mms) and a blanket over it
// (blanket.mms). Every size is a multiple of 5 cm:
//   frame 1.70 x 2.15 m (a 1.60 x 2.00 mattress; "single" 1.00 x 2.00 in a
//   1.10 x 2.15 frame), mattress top 0.55, headboard 1.10 high and 0.05
//   thick.
//
// The origin is on the floor at the frame's centre. The head is at -Z
// against a wall, the foot at +Z.
// options (optional): size ("double", the default, or "single"), pillows
// (3 on a double, 1 on a single), blanket ([r, g, b]), name.
// Returns its root T, with one collision box.
import { furniture_surface, piece, piece_solid } from "./furniture_parts.mms"
import { pillow, PILLOW_SIZE } from "./pillow.mms"
import { blanket } from "./blanket.mms"

let WOOD = [0.36, 0.25, 0.18]
let SHEET = [0.93, 0.93, 0.91]
let FRAME_TOP = 0.30
let MATTRESS_TOP = 0.55
let HEADBOARD = 1.10
let BOARD = 0.05
let LENGTH = 2.00
let RAIL = 0.05

export fn bed(name, options) {
    let width = 1.60
    let pillows = 3
    let blanket_color = null
    if options && options["size"] == "single" {
        width = 1.00
        pillows = 1
    }
    if options && options["pillows"] != null { pillows = options.pillows }
    if options && options["blanket"] != null { blanket_color = options.blanket }
    let m = furniture_surface()
    let frame_width = width + 2.0 * RAIL
    let frame_length = LENGTH + BOARD + 2.0 * RAIL
    // The mattress's head end, just in front of the headboard.
    let head_z = -frame_length / 2.0 + BOARD + RAIL
    let mattress_mid = head_z + LENGTH / 2.0
    // Pillows side by side across the head, overlapping a little when many.
    let pillow_row = []
    let step = width / pillows
    for i in range(pillows) {
        let x = -width / 2.0 + (i + 0.5) * step
        // Bound with let so it is built before it goes in the list.
        let tilted = T.position(x, MATTRESS_TOP, head_z + PILLOW_SIZE[2] / 2.0 + 0.05).rotation(-0.25, 0.0, 0.0) { pillow(name + "_pillow_" + i, null) }
        pillow_row.push(tilted)
    }
    let cover = blanket(name + "_blanket", width, LENGTH - 0.45, blanket_color, null)
    let root = T {
        name = name
        CombineMesh {
            m
            // The frame: a box under the mattress and a headboard at -Z.
            piece([0.0, FRAME_TOP / 2.0, BOARD / 2.0], [frame_width, FRAME_TOP, frame_length - BOARD], WOOD, m)
            piece([0.0, HEADBOARD / 2.0, -frame_length / 2.0 + BOARD / 2.0], [frame_width, HEADBOARD, BOARD], WOOD, m)
            piece([0.0, (FRAME_TOP + MATTRESS_TOP) / 2.0, mattress_mid], [width, MATTRESS_TOP - FRAME_TOP, LENGTH], SHEET, m)
        }
        for p in pillow_row { p }
        T.position(0.0, MATTRESS_TOP, head_z + 0.45) { cover }
        piece_solid([0.0, MATTRESS_TOP / 2.0, 0.0], [frame_width, MATTRESS_TOP, frame_length])
    }
    return root
}
