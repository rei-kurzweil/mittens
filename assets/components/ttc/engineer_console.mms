// A small engineer's console for a train's front car: a post up from the
// floor and a light grey panel on top, tilted toward the driver, with two
// raised buttons (each on a dark grey backing, so it reads as outlined) and a
// small wrapping text box below them for diagnostics.
//
//   stop: a square; once pressed (paused) it shows a play triangle, and
//         pressing again resumes.
//   next: a skip icon (a triangle and a bar).
//
// Frame: the post's foot on the floor at the origin; the panel faces -Z (a
// driver standing behind it faces +Z, out of the front window).
// options: name, on_stop(paused) (called with the new paused state),
// on_next() (both optional), height (post height, default 1.05).
// Returns { root, set_paused(paused), set_text(text) }.
type EngineerConsoleOptions = { name: str, on_stop?: any, on_next?: any, height?: f32 }

let PANEL = [0.34, 0.26, 0.02]
let PANEL_GREY = [0.80, 0.81, 0.82]
let BACKING_GREY = [0.16, 0.16, 0.17]
let BUTTON_GREY = [0.90, 0.90, 0.91]
let ICON_BLACK = [0.05, 0.05, 0.06]
let BUTTON = [0.09, 0.06, 0.02]
let BACKING = [0.106, 0.076, 0.004]
let BUTTON_Y = 0.06
let BUTTON_X = 0.075
// Tilt of the panel's top away from the driver.
let TILT = 0.55
// The text box: glyph units, scaled to TEXT_SCALE metres each.
let TEXT_SCALE = 0.01
let TEXT_WIDTH = 30.0
let TEXT_HEIGHT = 9.0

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

// A raised button with its backing, centred at x on the panel's face.
fn button(name: str, x: f32) -> any {
    let face = PANEL[2] / 2.0
    let item = T.position(x, BUTTON_Y, 0.0) {
        name = name
        Raycastable.enabled() { interaction_priority(40.0) }
        block([0.0, 0.0, face + BACKING[2] / 2.0], BACKING, BACKING_GREY)
        block([0.0, 0.0, face + BACKING[2] + BUTTON[2] / 2.0], BUTTON, BUTTON_GREY)
    }
    return item
}

export fn engineer_console(options: EngineerConsoleOptions) -> any {
    let name = options.name
    let height = 1.05
    if options["height"] != null { height = options.height }
    let state = { paused = false }
    let icon_z = PANEL[2] / 2.0 + BACKING[2] + BUTTON[2] + 0.001

    let stop = button(name + "_stop", -BUTTON_X)
    let stop_square = flat_square([0.0, 0.0, icon_z], [0.026, 0.026, 1.0])
    // Play: a triangle pointing right.
    let play = flat_triangle([0.002, 0.0, icon_z], [0.026, 0.03, 1.0])
    stop.attach(stop_square)
    stop.attach(play)
    play.set_rendered(false)

    let next = button(name + "_next", BUTTON_X)
    let skip_triangle = flat_triangle([-0.006, 0.0, icon_z], [0.024, 0.028, 1.0])
    let skip_bar = flat_square([0.012, 0.0, icon_z], [0.006, 0.026, 1.0])
    next.attach(skip_triangle)
    next.attach(skip_bar)

    let text = Text { "console ready" C.rgba(0.08, 0.09, 0.10, 1.0) }
    let text_box = T.position(-TEXT_WIDTH * TEXT_SCALE / 2.0, -0.005, PANEL[2] / 2.0 + 0.002).scale(TEXT_SCALE, TEXT_SCALE, TEXT_SCALE) {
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
        R.cylinder(0.03, height, 16) { C.rgba(0.35, 0.36, 0.38, 1.0) }
        T.position(0.0, height + PANEL[1] / 2.0, 0.0).rotation(0.0, Math.pi, 0.0) {
            T.rotation(-TILT, 0.0, 0.0) {
                block([0.0, 0.0, 0.0], PANEL, PANEL_GREY)
                stop
                next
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
    return {
        root = root
        set_paused = set_paused
        set_text = fn(value) { text.set_text(value) }
    }
}
