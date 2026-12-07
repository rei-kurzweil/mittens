import { ui_unlit_material } from "../materials/ui_unlit.mms"

// Drive controls shown in a drone's view (remote_headset attaches it to the
// unit camera's eye, where your head is): a virtual analog stick low on the
// right and a fire button low on the left, both floating in front of you
// where your controllers show. Reach a hand to the stick's knob and hold
// grip to grab it; drag it up for forward, down for reverse, sideways to
// steer; let go and it springs back. Touch the fire button with either
// hand to shoot while it's held there.
//
// Positions are in the view's frame (-Z forward, metres from the head).
// The headset feeds it each frame: update(left, right) with each hand's
// position in that frame (or null), and grip(hand, down) with "left" or
// "right" as grip goes down or up.
// options (optional): name; on_fire(on) as the fire button is pressed and
// released.
// Returns { root, update(left, right), grip(hand, down), stick() ([x, y],
// each -1 to 1), held(), reset() }.
let STICK_BASE = [0.17, -0.2, -0.36]
let FIRE_SPOT = [-0.17, -0.2, -0.36]
// How far the knob travels at full deflection, how near a hand must be to
// grab it, and how near to press the fire button.
let TRAVEL = 0.06
let GRAB_RADIUS = 0.07
let PRESS_RADIUS = 0.06
let KNOB = [0.85, 0.88, 0.92]
let KNOB_READY = [0.45, 0.95, 0.70]
let FIRE = [0.75, 0.18, 0.16]
let FIRE_LIT = [1.0, 0.45, 0.30]
let TEXT = [0.95, 0.93, 0.85]

export fn drone_hud(options) {
    if !options { options = {} }
    let name = "drone_hud"
    if options["name"] != null { name = options.name }
    let material = ui_unlit_material()
    let state = { holder = null grab_from = [0.0, 0.0, 0.0] value = [0.0, 0.0] hands = { left = null right = null } firing = false ready = false }

    let well = R.circle_2d() { material C.rgba(0.06, 0.06, 0.07, 0.55) }
    let knob = R.circle_2d() { material C.rgba(KNOB[0], KNOB[1], KNOB[2], 0.9) }
    let knob_spot = T.scale(0.022, 0.022, 1.0) { knob }
    let button = R.circle_2d() { material C.rgba(FIRE[0], FIRE[1], FIRE[2], 0.9) }
    fn label(text, y) {
        return T.position(-0.02, y, 0.002).scale(0.008, 0.008, 0.008) {
            Text { text C.rgba(TEXT[0], TEXT[1], TEXT[2], 1.0) EM.on() }
        }
    }
    let root = T {
        name = name
        Raycastable.disabled()
        Selectable.off()
        T.position(STICK_BASE[0], STICK_BASE[1], STICK_BASE[2]) {
            T.scale(TRAVEL + 0.02, TRAVEL + 0.02, 1.0) { well }
            T.position(0.0, 0.0, 0.002) { knob_spot }
            label("DRIVE", -TRAVEL - 0.035)
        }
        T.position(FIRE_SPOT[0], FIRE_SPOT[1], FIRE_SPOT[2]) {
            T.scale(0.04, 0.04, 1.0) { button }
            label("FIRE", -0.06)
        }
    }

    fn distance(a, b) {
        let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
        return Math.sqrt(d[0] * d[0] + d[1] * d[1] + d[2] * d[2])
    }
    fn knob_point() {
        return [STICK_BASE[0] + state.value[0] * TRAVEL, STICK_BASE[1] + state.value[1] * TRAVEL, STICK_BASE[2]]
    }
    fn place_knob() {
        knob_spot.update_transform([state.value[0] * TRAVEL, state.value[1] * TRAVEL, 0.0], [0.0, 0.0, 0.0], [0.022, 0.022, 1.0])
    }
    fn near_knob(point) { return point != null && distance(point, knob_point()) < GRAB_RADIUS }
    fn set_ready(on) {
        if on == state.ready { return }
        state.ready = on
        let c = KNOB
        if on { c = KNOB_READY }
        knob.set_color([c[0], c[1], c[2], 0.9])
    }
    fn set_firing(on) {
        if on == state.firing { return }
        state.firing = on
        let c = FIRE
        if on { c = FIRE_LIT }
        button.set_color([c[0], c[1], c[2], 0.9])
        if options["on_fire"] { options.on_fire(on) }
    }
    fn release() {
        state.holder = null
        state.value = [0.0, 0.0]
        place_knob()
    }

    fn update(left, right) {
        state.hands.left = left
        state.hands.right = right
        if state.holder {
            let hand = state.hands[state.holder]
            if hand {
                // The knob follows the hand from where it was grabbed, held
                // inside the well's circle.
                let x = (hand[0] - state.grab_from[0]) / TRAVEL
                let y = (hand[1] - state.grab_from[1]) / TRAVEL
                let length = Math.sqrt(x * x + y * y)
                if length > 1.0 {
                    x = x / length
                    y = y / length
                }
                state.value = [x, y]
                place_knob()
            }
        }
        set_ready(state.holder != null || near_knob(left) || near_knob(right))
        let pressed = left != null && distance(left, FIRE_SPOT) < PRESS_RADIUS
        if right != null && distance(right, FIRE_SPOT) < PRESS_RADIUS { pressed = true }
        set_firing(pressed)
    }
    fn grip(hand, down) {
        if down && state.holder == null && near_knob(state.hands[hand]) {
            let point = state.hands[hand]
            state.holder = hand
            // Where the hand would be with the knob centred: no jump on grab.
            state.grab_from = [point[0] - state.value[0] * TRAVEL, point[1] - state.value[1] * TRAVEL, point[2]]
            return
        }
        if !down && state.holder == hand { release() }
    }
    fn reset() {
        release()
        state.hands.left = null
        state.hands.right = null
        set_ready(false)
        set_firing(false)
    }
    return {
        root = root update = update grip = grip reset = reset
        stick = fn() { return state.value }
        held = fn() { return state.holder != null }
    }
}
