// A small engineer's console for a train's front car: a post up from the
// floor and a light grey panel on top, tilted toward the driver. On the
// panel, raised buttons (each on a dark grey backing, so it reads as
// outlined), a vertical throttle slider beside them, and a small wrapping
// text box at the bottom for diagnostics:
//
//   stop:     a square; once pressed (paused) it shows a play triangle, and
//             pressing again resumes.
//   next:     a skip icon (a triangle and a bar).
//   override: under those two; manual mode, the throttle drives (a lamp on
//             the button lights while it's on).
//   throttle: -1 at the bottom, neutral in the middle, 1 at the top.
//
// Frame: the post's foot on the floor at the origin; the panel faces -Z (a
// driver standing behind it faces +Z, out of the front window).
// options (all but name optional): name, on_stop(paused), on_next(),
// on_override(manual), on_throttle(value), height (post height, 1.05).
// Returns { root, set_paused(paused), set_override(manual), set_throttle(value),
// set_text(text) }.
type EngineerConsoleOptions = { name: str, on_stop?: any, on_next?: any, on_override?: any,
    on_throttle?: any, height?: f32 }

let PANEL = [0.42, 0.34, 0.02]
let PANEL_GREY = [0.80, 0.81, 0.82]
let BACKING_GREY = [0.16, 0.16, 0.17]
let BUTTON_GREY = [0.90, 0.90, 0.91]
let ICON_BLACK = [0.05, 0.05, 0.06]
let BUTTON = [0.09, 0.06, 0.02]
let BACKING = [0.106, 0.076, 0.004]
let BUTTON_Y = 0.115
let BUTTON_X = [-0.125, -0.025]
// The override button: under the two, as wide as both.
let OVERRIDE_Y = 0.045
let OVERRIDE = [0.19, 0.045, 0.02]
let OVERRIDE_BACKING = [0.206, 0.061, 0.004]
let LAMP_AMBER = [1.0, 0.62, 0.12]
// The throttle: a vertical track right of the buttons.
let THROTTLE_X = 0.13
let THROTTLE_LOW = 0.02
let THROTTLE_HIGH = 0.15
// Tilt of the panel's top away from the driver.
let TILT = 0.55
// The text box: glyph units, scaled to TEXT_SCALE metres each.
let TEXT_SCALE = 0.01
let TEXT_WIDTH = 38.0
let TEXT_HEIGHT = 11.0

fn block(position: vec3, size: vec3, color: vec3) -> any {
    return T.position(position[0], position[1], position[2]).scale(size[0], size[1], size[2]) {
        R.cube() { C.rgba(color[0], color[1], color[2], 1.0) }
    }
}

// Flat 2D icon shapes on a button's face (+Z), size metres across; bound
// before returning, since they're attached with attach().
fn flat_square(position: vec3, size: vec3) -> any {
    let shape = T.position(position[0], position[1], position[2]).scale(size[0], size[1], 1.0) {
        R.square() { C.rgba(ICON_BLACK[0], ICON_BLACK[1], ICON_BLACK[2], 1.0) }
    }
    return shape
}

// A triangle pointing along +X.
fn flat_triangle(position: vec3, size: vec3) -> any {
    let shape = T.position(position[0], position[1], position[2]).rotation(0.0, 0.0, -Math.pi / 2.0).scale(size[0], size[1], 1.0) {
        R.triangle() { C.rgba(ICON_BLACK[0], ICON_BLACK[1], ICON_BLACK[2], 1.0) }
    }
    return shape
}

// A raised button of `size` with its `backing`, centred at x, y on the
// panel's face.
fn button(name: str, x: f32, y: f32, size: vec3, backing: vec3) -> any {
    let face = PANEL[2] / 2.0
    let item = T.position(x, y, 0.0) {
        name = name
        Raycastable.enabled() { interaction_priority(40.0) }
        block([0.0, 0.0, face + backing[2] / 2.0], backing, BACKING_GREY)
        block([0.0, 0.0, face + backing[2] + size[2] / 2.0], size, BUTTON_GREY)
    }
    return item
}

fn label(text: str, position: vec3, size: f32) -> any {
    let words = T.position(position[0], position[1], position[2]).scale(size, size, size) {
        Text { text C.rgba(ICON_BLACK[0], ICON_BLACK[1], ICON_BLACK[2], 1.0) }
    }
    return words
}

export fn engineer_console(options: EngineerConsoleOptions) -> any {
    let name = options.name
    // Not `height`: a local of that name would shadow Style's height().
    let post_height = 1.05
    if options["height"] != null { post_height = options.height }
    let state = { paused = false manual = false }
    let icon_z = PANEL[2] / 2.0 + BACKING[2] + BUTTON[2] + 0.001

    let stop = button(name + "_stop", BUTTON_X[0], BUTTON_Y, BUTTON, BACKING)
    let stop_square = flat_square([0.0, 0.0, icon_z], [0.026, 0.026, 1.0])
    // Play: a triangle pointing right.
    let play = flat_triangle([0.002, 0.0, icon_z], [0.026, 0.03, 1.0])
    stop.attach(stop_square)
    stop.attach(play)
    play.set_rendered(false)

    let next = button(name + "_next", BUTTON_X[1], BUTTON_Y, BUTTON, BACKING)
    let skip_triangle = flat_triangle([-0.006, 0.0, icon_z], [0.024, 0.028, 1.0])
    let skip_bar = flat_square([0.012, 0.0, icon_z], [0.006, 0.026, 1.0])
    next.attach(skip_triangle)
    next.attach(skip_bar)

    let override_button = button(name + "_override", (BUTTON_X[0] + BUTTON_X[1]) / 2.0, OVERRIDE_Y, OVERRIDE, OVERRIDE_BACKING)
    let override_z = PANEL[2] / 2.0 + OVERRIDE_BACKING[2] + OVERRIDE[2] + 0.001
    let lamp = T.position(-OVERRIDE[0] / 2.0 + 0.018, 0.0, override_z).scale(0.016, 0.016, 1.0) {
        R.square() { C.rgba(LAMP_AMBER[0], LAMP_AMBER[1], LAMP_AMBER[2], 1.0) Emissive.on() }
    }
    let override_label = label("OVERRIDE", [-OVERRIDE[0] / 2.0 + 0.036, 0.008, override_z], 0.012)
    override_button.attach(lamp)
    override_button.attach(override_label)
    lamp.set_rendered(false)

    // The throttle slider runs along its local X; turned a quarter round it
    // runs up the panel, with a white neutral mark beside the centre.
    let throttle_length = THROTTLE_HIGH - THROTTLE_LOW
    let neutral_y = (THROTTLE_LOW + THROTTLE_HIGH) / 2.0
    let throttle_track = T.scale(throttle_length, 0.012, 0.01) {
        R.cube() { C.rgba(BACKING_GREY[0], BACKING_GREY[1], BACKING_GREY[2], 1.0) Raycastable.enabled() { interaction_priority(40.0) } }
    }
    let throttle_thumb = T.scale(0.02, 0.04, 0.03) {
        R.cube() { C.rgba(BUTTON_GREY[0], BUTTON_GREY[1], BUTTON_GREY[2], 1.0) Raycastable.enabled() { interaction_priority(41.0) } }
    }
    let throttle = Slider.range(-1.0, 1.0).step(0.05).value(0.0).width(throttle_length)
        .track(throttle_track).thumb(throttle_thumb) { name = name + "_throttle" }
    let throttle_spot = T.position(THROTTLE_X, neutral_y, PANEL[2] / 2.0 + 0.008).rotation(0.0, 0.0, Math.pi / 2.0) {
        throttle
    }
    let neutral_mark = T.position(THROTTLE_X + 0.043, neutral_y, PANEL[2] / 2.0 + 0.002).scale(0.028, 0.007, 1.0) {
        name = name + "_throttle_neutral"
        Raycastable.disabled()
        R.square() { C.rgba(1.0, 1.0, 1.0, 1.0) Emissive.on() }
    }
    let throttle_label = label("THR", [THROTTLE_X - 0.016, THROTTLE_HIGH + 0.03, PANEL[2] / 2.0 + 0.002], 0.012)

    let text = Text { "console ready" C.rgba(0.08, 0.09, 0.10, 1.0) }
    let text_box = T.position(-TEXT_WIDTH * TEXT_SCALE / 2.0, -0.002, PANEL[2] / 2.0 + 0.002).scale(TEXT_SCALE, TEXT_SCALE, TEXT_SCALE) {
        name = name + "_text_box"
        Raycastable.disabled()
        LayoutRoot {
            available_width(TEXT_WIDTH)
            available_height(TEXT_HEIGHT)
            unit_scale(1.0)
            T {
                Style {
                    display("block") width(TEXT_WIDTH) height(TEXT_HEIGHT) font_size(1.5)
                    word_wrap("break-word") color([0.08, 0.09, 0.10, 1.0])
                    background_color([0.70, 0.72, 0.74, 1.0]) background_z(-0.01) padding(0.6)
                }
                T.position(0.0, 0.0, 0.02) {
                    Style { display("block") width(100%) }
                    text
                }
            }
        }
    }

    // The panel faces -Z: built facing +Z, turned half round, tilted back.
    let root = T {
        name = name
        // A cylinder rises from its origin.
        R.cylinder(0.03, post_height, 16) { C.rgba(0.35, 0.36, 0.38, 1.0) }
        T.position(0.0, post_height + PANEL[1] / 2.0, 0.0).rotation(0.0, Math.pi, 0.0) {
            T.rotation(-TILT, 0.0, 0.0) {
                block([0.0, 0.0, 0.0], PANEL, PANEL_GREY)
                stop
                next
                override_button
                throttle_spot
                neutral_mark
                throttle_label
                text_box
            }
        }
    }

    fn set_paused(paused: bool) {
        state.paused = paused
        stop_square.set_rendered(!paused)
        play.set_rendered(paused)
    }
    on(stop, "Click", fn(event) {
        set_paused(!state.paused)
        if options["on_stop"] { options.on_stop(state.paused) }
    })
    on(next, "Click", fn(event) {
        if options["on_next"] { options.on_next() }
    })
    fn set_override(manual: bool) {
        state.manual = manual
        lamp.set_rendered(manual)
    }
    on(override_button, "Click", fn(event) {
        set_override(!state.manual)
        if options["on_override"] { options.on_override(state.manual) }
    })
    on(throttle, "SliderChanged", fn(event) {
        if options["on_throttle"] { options.on_throttle(event.value) }
    })
    return {
        root = root
        set_paused = set_paused
        set_override = set_override
        set_throttle = fn(value: f32) { throttle.sync_value(value) }
        set_text = fn(value) { text.set_text(value) }
    }
}
