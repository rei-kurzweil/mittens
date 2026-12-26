// A handheld log marker: a small grabbable pad with four raised coloured
// buttons, each with a white shape: red circle, yellow square, green
// triangle, blue cross (the shapes are only so they read as buttons).
// Clicking one prints a line to stdout: four hearts in its colour, the tag
// and a running count, so a moment in a playtest is easy to find in the
// log, e.g.
//   💚💚💚💚 [marker] #3
// It also marks the moment in a performance recording, if one is running
// (xr_fps_readout.mms's record button), in plain words: "green triangle #3".
// Grip it anywhere to carry it (set down in a train car, it rides along).
// Frame: centred on the origin, the buttons facing +Z.
// options: name; label (optional, printed after "[marker]", e.g. a scene).
// Returns { root }.
type LogMarkerPadOptions = { name: str, label?: str }

let PAD = [0.15, 0.15, 0.022]
let PAD_COLOR = [0.13, 0.13, 0.15]
let BUTTON = 0.055
let BUTTON_DEPTH = 0.012
let GAP = 0.065
let ICON = [0.97, 0.97, 0.99]
let BAR = 0.0045

let BUTTONS = [
    { id = "circle" tint = "red" heart = "❤️" color = [0.86, 0.20, 0.22] at = [-1.0, 1.0] },
    { id = "square" tint = "yellow" heart = "💛" color = [0.95, 0.80, 0.18] at = [1.0, 1.0] },
    { id = "triangle" tint = "green" heart = "💚" color = [0.20, 0.72, 0.40] at = [-1.0, -1.0] },
    { id = "cross" tint = "blue" heart = "💙" color = [0.22, 0.42, 0.88] at = [1.0, -1.0] }
]

fn bar(position: vec3, size: vec3, angle: f32) -> any {
    return T.position(position[0], position[1], position[2]).rotation(0.0, 0.0, angle).scale(size[0], size[1], size[2]) {
        R.cube() { C.rgba(ICON[0], ICON[1], ICON[2], 1.0) }
    }
}

// The white shape for a button, on its face at z.
fn shape(id: str, z: f32) -> any {
    let s = BUTTON * 0.55
    if id == "triangle" {
        let mark = T.position(0.0, -0.002, z).scale(s, s, 1.0) { R.triangle() { C.rgba(ICON[0], ICON[1], ICON[2], 1.0) } }
        return mark
    }
    if id == "circle" {
        let mark = T.position(0.0, 0.0, z).scale(s, s, 1.0) { R.annulus_2d() { C.rgba(ICON[0], ICON[1], ICON[2], 1.0) } }
        return mark
    }
    if id == "cross" {
        let mark = T {
            bar([0.0, 0.0, z], [s * 1.2, BAR, 0.002], Math.pi / 4.0)
            bar([0.0, 0.0, z], [s * 1.2, BAR, 0.002], -Math.pi / 4.0)
        }
        return mark
    }
    let mark = T {
        bar([0.0, s / 2.0, z], [s, BAR, 0.002], 0.0)
        bar([0.0, -s / 2.0, z], [s, BAR, 0.002], 0.0)
        bar([s / 2.0, 0.0, z], [BAR, s, 0.002], 0.0)
        bar([-s / 2.0, 0.0, z], [BAR, s, 0.002], 0.0)
    }
    return mark
}

export fn log_marker_pad(options: LogMarkerPadOptions) -> any {
    let name = options.name
    let tag = "[marker]"
    if options["label"] != null { tag = "[marker] " + options.label }
    let counts = { triangle = 0 circle = 0 cross = 0 square = 0 }
    let root = T {
        name = name
        Grabbable {}
        T.scale(PAD[0], PAD[1], PAD[2]) { R.cube() { C.rgba(PAD_COLOR[0], PAD_COLOR[1], PAD_COLOR[2], 1.0) } }
    }
    let face = PAD[2] / 2.0
    for button in BUTTONS {
        let c = button.color
        let item = T.position(button.at[0] * GAP / 2.0, button.at[1] * GAP / 2.0, face + BUTTON_DEPTH / 2.0) {
            name = name + "_" + button.id
            Raycastable.enabled() { interaction_priority(40.0) }
            T.scale(BUTTON, BUTTON, BUTTON_DEPTH) { R.cube() { C.rgba(c[0], c[1], c[2], 1.0) } }
        }
        let mark = shape(button.id, BUTTON_DEPTH / 2.0 + 0.001)
        item.attach(mark)
        root.attach(item)
        on(item, "Click", fn(event) {
            counts[button.id] = counts[button.id] + 1
            let hearts = button.heart + button.heart + button.heart + button.heart
            print(hearts + " " + tag + " #" + counts[button.id])
            Performance.mark(button.tint + " " + button.id + " #" + counts[button.id])
        })
    }
    return { root = root }
}
