// Black leather sofas built of boxes, stand-ins for GLB models: a loveseat,
// a three-seat sofa and an L-shaped sectional. Every size is a multiple of
// 5 cm, so models can be made to the same numbers:
//   loveseat 1.80 x 0.90 m, three-seat 2.50 x 0.90 m, sectional 2.50 x 1.60 m
//   (the chaise on its right end); seats 0.70 wide, arms 0.20, seat top
//   0.50, arms 0.60 and back 0.85 high.
// Each is one combined mesh, with one collision box (two for the sectional).
//
// The origin is on the floor at the centre of the 0.90 m deep main part. It
// faces +Z: the back at -Z, the seats' front at +Z.
// Returns its root T.
import { furniture_surface, piece, piece_solid } from "./furniture_parts.mms"

let LEATHER = [0.06, 0.06, 0.07]
let SEAM = [0.03, 0.03, 0.035]
let SEAT_WIDTH = 0.70
let ARM = 0.20
let DEPTH = 0.90
let CHAISE_DEPTH = 1.60
let BASE_TOP = 0.40
let CUSHION = 0.10
let BACK_TOP = 0.85
let BACK = 0.20
let ARM_TOP = 0.60
// Cushions are this much smaller than their seat, so seams show.
let GAP = 0.02

// seats: seat count; chaise: a chaise in place of the right arm.
fn build_sofa(name, seats, chaise) {
    let m = furniture_surface()
    let width = seats * SEAT_WIDTH + 2.0 * ARM
    let left = -width / 2.0
    let parts = []
    // The base under the seats (on a dark plinth), and the back along -Z.
    parts.push(piece([0.0, 0.05 + (BASE_TOP - 0.05) / 2.0, 0.0], [width, BASE_TOP - 0.05, DEPTH], LEATHER, m))
    parts.push(piece([0.0, 0.025, 0.0], [width - 0.10, 0.05, DEPTH - 0.10], SEAM, m))
    parts.push(piece([0.0, (BASE_TOP + BACK_TOP) / 2.0, -DEPTH / 2.0 + BACK / 2.0], [width, BACK_TOP - BASE_TOP, BACK], LEATHER, m))
    // Arms: always the left; the right unless the chaise is there.
    parts.push(piece([left + ARM / 2.0, ARM_TOP / 2.0, 0.0], [ARM, ARM_TOP, DEPTH], LEATHER, m))
    if !chaise { parts.push(piece([-left - ARM / 2.0, ARM_TOP / 2.0, 0.0], [ARM, ARM_TOP, DEPTH], LEATHER, m)) }
    // Seat and back cushions, a seat wide each.
    for i in range(seats) {
        let x = left + ARM + (i + 0.5) * SEAT_WIDTH
        parts.push(piece([x, BASE_TOP + CUSHION / 2.0, BACK / 2.0], [SEAT_WIDTH - GAP, CUSHION, DEPTH - BACK - GAP], LEATHER, m))
        parts.push(piece([x, BASE_TOP + CUSHION + 0.175, -DEPTH / 2.0 + BACK + 0.075], [SEAT_WIDTH - GAP, 0.35, 0.15], LEATHER, m))
    }
    let solids = [piece_solid([0.0, BACK_TOP / 2.0, 0.0], [width, BACK_TOP, DEPTH])]
    if chaise {
        // The chaise carries the last seat 0.70 further forward, with an arm
        // the full 1.60 m along its outer side.
        let extra = CHAISE_DEPTH - DEPTH
        let x = -left - ARM - SEAT_WIDTH / 2.0
        let z = DEPTH / 2.0 + extra / 2.0
        parts.push(piece([x, 0.05 + (BASE_TOP - 0.05) / 2.0, z], [SEAT_WIDTH, BASE_TOP - 0.05, extra], LEATHER, m))
        parts.push(piece([x, BASE_TOP + CUSHION / 2.0, z], [SEAT_WIDTH - GAP, CUSHION, extra - GAP], LEATHER, m))
        parts.push(piece([-left - ARM / 2.0, ARM_TOP / 2.0, extra / 2.0], [ARM, ARM_TOP, CHAISE_DEPTH], LEATHER, m))
        solids.push(piece_solid([x + ARM / 2.0, BASE_TOP / 2.0, z], [SEAT_WIDTH + ARM, BASE_TOP, extra]))
    }
    let root = T {
        name = name
        CombineMesh {
            m
            for part in parts { part }
        }
        for solid in solids { solid }
    }
    return root
}

export fn loveseat(name) { return build_sofa(name, 2, false) }
export fn three_seat_sofa(name) { return build_sofa(name, 3, false) }
export fn sectional(name) { return build_sofa(name, 3, true) }
