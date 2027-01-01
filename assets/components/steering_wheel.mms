import { f32, str } from "types"
import { pickup_painted_metal } from "./materials/pickup_painted_metal.mms"
import { keep_shared } from "./materials/glow_splat.mms"

// A steering wheel: a shiny black rim, a dark grey hub with two bars out to it,
// and a shaft behind. It lies in its local XY plane facing +Z (the driver), and
// its shaft runs along -Z.
//
// Grab the rim and turn it: it follows the hand round the middle. Let go and it
// turns back to straight ahead. One hand turns it at a time. Holding it doesn't
// get a rider off their seat, as gripping anything else does.
//
//   let wheel = steering_wheel({ turned = fn(steering: f32) { ... } })
//   wheel.show(steering)   // turn it to match steering from a stick or keys
//   wheel.in_hand()        // held, or still turning back
//
// Steering is -1 (left) to 1 (right). turned() hears every change made by hand,
// and the way back to 0; show() doesn't call it, and does nothing meanwhile.
// It runs a frame callback only while it's moving or held.
type SteeringWheelOptions = {
    turned: any
    name?: str
    radius?: f32      // to the middle of the rim (default 0.205 m)
    shaft?: f32       // the shaft's length (default 0.26 m)
    full_turn?: f32   // radians either way for full steering (default 2.1)
}

let RIM = 0.018
// What a hand takes, unseen: a ring of boxes this thick, as a ray from a fist
// closed round the rim starts inside it or beside it. Boxes, because rays meet
// a torus as the one box round all of it.
let GRAB_RIM = 0.07
let GRAB_BOXES = 12
let HUB = 0.034
let HUB_DEPTH = 0.040
let BAR = [0.030, 0.012]
// How far the bars drop toward the rim. The upper half stays open, to see the
// gauges through.
let BAR_DROP = 0.35
let SHAFT = 0.017
let BLACK = [0.020, 0.020, 0.023]
let GREY = [0.13, 0.13, 0.14]
// Radians a second, turning back or to show().
let RETURN_SPEED = 5.0

let shared = { plastic = null }
fn plastic() -> any {
    if !shared.plastic { shared.plastic = keep_shared(pickup_painted_metal()) }
    return shared.plastic
}

export fn steering_wheel(options: SteeringWheelOptions) -> any {
    let name = "steering_wheel"
    let radius = 0.205
    let shaft = 0.26
    let full_turn = 2.1
    if options["name"] != null { name = options.name }
    if options["radius"] != null { radius = options.radius }
    if options["shaft"] != null { shaft = options.shaft }
    if options["full_turn"] != null { full_turn = options.full_turn }
    let material = plastic()
    let box_length = 2.0 * radius * Math.sin(Math.pi / GRAB_BOXES) + 0.01
    let grab_ring = T {
        name = name + "_grab"
        for i in range(GRAB_BOXES) {
            T.rotation(0.0, 0.0, i * 2.0 * Math.pi / GRAB_BOXES) {
                T.position(radius, 0.0, 0.0).scale(GRAB_RIM, box_length, GRAB_RIM) { R.cube() {} }
            }
        }
    }
    let wheel = T {
        name = name + "_rim"
        material
        Grabbable.while_mounted(true) {}
        // Eight sides round: nearly a tube, its edges slightly bevelled.
        T.rotation(Math.pi / 2.0, 0.0, 0.0) {
            Raycastable.disabled()
            R.torus(radius, RIM, 40, 8) { C.rgba(BLACK[0], BLACK[1], BLACK[2], 1.0) }
        }
        for side in [-1.0, 1.0] {
            T.rotation(0.0, 0.0, -side * BAR_DROP) {
                T.position(side * radius / 2.0, 0.0, 0.0).scale(radius, BAR[0], BAR[1]) {
                    R.cube() { C.rgba(GREY[0], GREY[1], GREY[2], 1.0) }
                }
            }
        }
        // Not to be grabbed: this near the middle a small move is a big turn.
        T.position(0.0, 0.0, -HUB_DEPTH / 2.0).rotation(Math.pi / 2.0, 0.0, 0.0) {
            Raycastable.disabled()
            R.cylinder(HUB, HUB_DEPTH, 24) { C.rgba(GREY[0], GREY[1], GREY[2], 1.0) }
        }
        grab_ring
    }
    // Hidden things still take rays.
    grab_ring.set_rendered(false)
    let hinge = TOP.hinge([0.0, 0.0, 1.0]).limits(-full_turn, full_turn) { name = name + "_hinge" wheel }
    let root = T {
        name = name
        Selectable.off()
        hinge
        T.rotation(-Math.pi / 2.0, 0.0, 0.0) {
            Raycastable.disabled()
            material
            R.cylinder(SHAFT, shaft, 8) { C.rgba(GREY[0], GREY[1], GREY[2], 1.0) }
        }
    }

    // by_hand: what moves it is a hand, or the way back after one.
    let state = { holder = null by_hand = false angle = 0.0 target = 0.0 tick = null }
    fn steering() -> f32 { return Math.clamp(-state.angle / full_turn, -1.0, 1.0) }
    fn moved_to(angle: f32) {
        if angle == state.angle { return }
        state.angle = angle
        if state.by_hand { options.turned(steering()) }
    }
    fn advance(dt: f32) {
        if state.holder != null {
            moved_to(hinge.axis_angle().angle)
            return
        }
        let left = state.target - state.angle
        let step = RETURN_SPEED * dt
        let angle = state.target
        if Math.abs(left) > step { angle = state.angle + Math.clamp(left, -step, step) }
        hinge.set_angle(angle)
        moved_to(angle)
        if angle == state.target {
            state.tick.bypass(true)
            let back = state.by_hand
            state.by_hand = false
            // Told once more, now that a stick may steer again.
            if back { options.turned(0.0) }
        }
    }
    fn wake() {
        if state.tick == null {
            state.tick = on_global("FrameTick", fn(event) { advance(event.dt_sec) })
        }
        state.tick.bypass(false)
    }
    on(wheel, "GrabStart", fn(event) {
        if event.target != wheel { return }
        state.holder = event.pointer
        state.by_hand = true
        state.target = 0.0
        wake()
    })
    on(wheel, "GrabEnd", fn(event) {
        if event.target != wheel || event.pointer != state.holder { return }
        state.holder = null
    })
    return {
        root = root
        in_hand = fn() { return state.by_hand }
        steering = steering
        show = fn(value: f32) {
            let target = -Math.clamp(value, -1.0, 1.0) * full_turn
            if state.by_hand || target == state.target { return }
            state.target = target
            wake()
        }
    }
}
