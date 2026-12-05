import { anime_surface } from "./materials/anime_surface.mms"
import { ui_unlit_material } from "./materials/ui_unlit.mms"

// A generic XR controller, sketched for proxies (docs/task/
// hand-pose-driver-simulation.md, slice 0): a pill-shaped body (a capsule
// laid along the controller and flattened), a thumbstick well on its top
// face with a dot that follows the stick, two face buttons and a trigger
// that light while pressed. It reacts to XrAxisChanged / XrButtonDown /
// XrButtonUp for its hand only; nothing runs per frame.
//
// The origin is the grip; the controller points along -Z, top face +Y.
// options (optional): hand ("left" or "right", "right"), color ([r, g, b]),
// opacity (1.0; lower for a ghost), name. Solid, it's shaded in the generic
// anime light ramp; a ghost is unlit (alpha-blended).
// Returns its root T with dispose() on it (drops its event listeners).
let LENGTH_HALF = 0.045
let RADIUS = 0.024
let FLATTEN = 0.55
let STICK_Z = -0.062
let STICK_TRAVEL = 0.007
let LIT = [0.45, 0.95, 0.70]

export fn xr_controller_model(options) {
    let hand = "right"
    let color = [0.22, 0.24, 0.27]
    let opacity = 1.0
    let name = "xr_controller_model"
    if options && options["hand"] != null { hand = options.hand }
    if options && options["color"] != null { color = options.color }
    if options && options["opacity"] != null { opacity = options.opacity }
    if options && options["name"] != null { name = options.name }
    let left = hand == "left"
    let stick_control = "RightStick"
    let trigger_control = "RightTrigger"
    let face = ["ButtonA", "ButtonB"]
    if left {
        stick_control = "LeftStick"
        trigger_control = "LeftTrigger"
        face = ["ButtonX", "ButtonY"]
    }
    let top = RADIUS * FLATTEN + 0.0004
    let dim = [color[0] * 1.6, color[1] * 1.6, color[2] * 1.6]
    let material = anime_surface()
    if opacity < 1.0 { material = ui_unlit_material() }

    // Lights: a part and the colour it rests at, lit while its control is held.
    let lights = {}
    fn light(control, part, rest) { lights[control] = { part = part rest = rest } }
    let well = R.circle_2d() { material C.rgba(0.06, 0.06, 0.07, opacity) }
    let dot = R.circle_2d() { material C.rgba(dim[0], dim[1], dim[2], opacity) }
    let dot_spot = T.position(0.0, top + 0.0003, STICK_Z).rotation(-Math.pi / 2.0, 0.0, 0.0).scale(0.012, 0.012, 1.0) { dot }
    let buttons = []
    for i in range(2) {
        let button = R.circle_2d() { material C.rgba(dim[0], dim[1], dim[2], opacity) }
        // The first button nearer the hand, the second further out.
        let x = 0.0
        let z = -0.034 + i * 0.012
        let side = 0.009
        if !left { side = -0.009 }
        buttons.push(T.position(x + side * (i * 2 - 1), top, z).rotation(-Math.pi / 2.0, 0.0, 0.0).scale(0.009, 0.009, 1.0) { button })
        light(face[i], button, dim)
    }
    let trigger = R.cube() { material C.rgba(color[0] * 0.8, color[1] * 0.8, color[2] * 0.8, opacity) }
    light(trigger_control, trigger, [color[0] * 0.8, color[1] * 0.8, color[2] * 0.8])

    let root = T {
        name = name
        // The body: a capsule along Z, flattened top to bottom.
        T.position(0.0, 0.0, -0.035).rotation(Math.pi / 2.0, 0.0, 0.0).scale(1.0, 1.0, FLATTEN) {
            R.capsule_y(RADIUS, LENGTH_HALF) { material C.rgba(color[0], color[1], color[2], opacity) }
        }
        T.position(0.0, top, STICK_Z).rotation(-Math.pi / 2.0, 0.0, 0.0).scale(0.028, 0.028, 1.0) { well }
        dot_spot
        for button in buttons { button }
        T.position(0.0, -RADIUS * FLATTEN - 0.006, -0.066).rotation(0.45, 0.0, 0.0).scale(0.016, 0.020, 0.008) { trigger }
    }

    fn set_lit(control, on) {
        let entry = lights[control]
        if !entry { return }
        let c = entry.rest
        if on { c = LIT }
        entry.part.set_color([c[0], c[1], c[2], opacity])
    }
    let bindings = []
    bindings.push(on_global("XrAxisChanged", fn(event) {
        if event.control != stick_control { return }
        let v = event.value
        dot_spot.update_transform([v[0] * STICK_TRAVEL, top + 0.0003, STICK_Z - v[1] * STICK_TRAVEL],
            [-Math.pi / 2.0, 0.0, 0.0], [0.012, 0.012, 1.0])
    }))
    bindings.push(on_global("XrButtonDown", fn(event) { set_lit(event.control, true) }))
    bindings.push(on_global("XrButtonUp", fn(event) { set_lit(event.control, false) }))
    root.dispose = fn() { for binding in bindings { binding.remove() } }
    return root
}
