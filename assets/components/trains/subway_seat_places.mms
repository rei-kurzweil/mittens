import { f32, str } from "types"
import { hold_rider_walking } from "../vehicles/seat_rider_walking.mms"
import { SEAT_WIDTH, SEAT_HEIGHT } from "../ttc/seat.mms"

// Somewhere to sit on each of a subway car's seats (ttc/seat.mms banks of
// two): grip a seat (in XR, look at it and press the seat button, B unless the
// input settings say A) to sit on it facing the way it does, and again to stand
// up in front of it, on the car's deck.
//
// Only a grip on the seat itself counts, not on the wall or a pole by it: the
// grip boxes are the seat's own, beside its Mountable. So the entry zones only
// say how near you must be, and may overlap. The boxes are the cushion and the
// backrest, with the space over the cushion left open, so something lying on
// the seat can still be picked up.
//
// Whatever loose thing is on the cushion lifts whoever sits down on it
// (docs/task/sit-on-whats-on-the-seat.md).
//
// Parts go in the car's reach-zoned RaycastContext, so the moving car refits
// none of them. Each seat's hips transform has a name unique in the car; a
// peer on a shared car is seated by it (network/peer_rides.mms).
//
// The hip joints rest a little above the cushion and forward of the backrest.
let HIPS_ABOVE_CUSHION = 0.08
let HIPS_FROM_MIDDLE = -0.07
let SEAT_GAP = 0.02
// The grip boxes, in the bank's frame (the backrest's face is at z -0.20).
let CUSHION_GRIP_THICK = 0.10
let BACK_GRIP_Y = 0.76
let BACK_GRIP_Z = -0.24
// The most that what's on the seat lifts a sitter.
let MOST_LIFT = 0.30
// How near a rider's eyes must be to the seat's hips.
let REACH = 1.8
// Where they stand up: eye height over the floor, and out from the seat.
let STANDING_EYE = 1.65
let STAND_OUT = 0.62

// One seat, in its bank's frame (sitters face +Z, the origin on the floor).
// Riders face -Z of the frames they're given, so the hips are turned round.
fn seat_place(name: str, x: f32) -> any {
    let hips_y = SEAT_HEIGHT + HIPS_ABOVE_CUSHION
    // Bound with let so they're built before the mountable refers to them.
    let eye = T.position(0.0, 0.67, 0.09) { name = name + "_eye" }
    let exit = T.position(0.0, STANDING_EYE - hips_y, -STAND_OUT) { name = name + "_exit" }
    let entry = Zone.sphere(REACH).role("vehicle_entry") { name = name + "_entry_zone" }
    // The hips' frame is the bank's turned round: z runs the other way.
    let grip = T {
        name = name + "_grip"
        T.position(0.0, SEAT_HEIGHT - CUSHION_GRIP_THICK / 2.0 - hips_y, HIPS_FROM_MIDDLE) {
            Zone.cube([SEAT_WIDTH / 2.0, CUSHION_GRIP_THICK / 2.0, 0.23]) { Raycastable.drag_only() }
        }
        T.position(0.0, BACK_GRIP_Y - hips_y, HIPS_FROM_MIDDLE - BACK_GRIP_Z) {
            Zone.cube([SEAT_WIDTH / 2.0, 0.26, 0.05]) { Raycastable.drag_only() }
        }
    }
    let cushion = Zone.cube([SEAT_WIDTH / 2.0 - 0.03, MOST_LIFT / 2.0, 0.19]) { name = name + "_cushion" }
    let cushion_frame = T.position(0.0, SEAT_HEIGHT + MOST_LIFT / 2.0 - hips_y, HIPS_FROM_MIDDLE) {
        name = name + "_cushion_frame"
        cushion
    }
    let hips = T.position(x, hips_y, HIPS_FROM_MIDDLE).rotation(0.0, Math.pi, 0.0) {
        name = name + "_hips"
        eye
        exit
        entry
        grip
        cushion_frame
    }
    // The car's air comes along, as for riders standing in it.
    let mountable = Mountable.entry_zone(entry).mount_anchor(eye).dismount_anchor(exit).seat(hips).cushion(cushion).air(1.0).on_grip() {
        name = name + "_mountable"
    }
    hold_rider_walking(mountable)
    hips.attach(mountable)
    return hips
}

// The two seats of a bank. name must be unique in the car.
export fn subway_seat_pair(name: str) -> any {
    let spacing = SEAT_WIDTH + SEAT_GAP
    let left = seat_place(name + "_a", -spacing / 2.0)
    let right = seat_place(name + "_b", spacing / 2.0)
    return T {
        name = name
        left
        right
    }
}
