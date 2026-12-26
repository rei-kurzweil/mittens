import { f32, str, vec3 } from "types"

// A panel in a wall that slides down into the wall below it when dragged: a
// pointer on it (or on its grip) and the trigger, or the mouse. It moves
// along its frame's Y only and stays where it's let go, closing or opening
// fully when that's near.
//
// Draggable moves a hidden node freely in the wall's plane; the panel takes
// just its height, held within the travel.
//
// Frame: `at` is the closed panel's centre; the wall lies along X, the side
// it's dragged from is -Z.
// Returns { root, set_open(t) (0 closed to 1 open), open() }.
type SlidingPanelOptions = {
    name: str
    at: vec3
    drop: f32          // how far it slides down
    contents: any      // the panel, centred on its origin
    grip: vec3         // the grip's centre on the panel
    grip_width: f32
    on_open?: any      // (t, done) as it's dragged here; done as it's let go
}

let SNAP = 0.08
let GRIP_COLOR = [0.08, 0.08, 0.09]

export fn sliding_panel(options: SlidingPanelOptions) -> any {
    let state = { open = 0.0 }
    let contents = options.contents
    let grip = options.grip
    let dragged = T { name = options.name + "_drag" }
    let panel = T {
        name = options.name
        Draggable.target(dragged).plane("object")
        Grabbable.off()
        Selectable.off()
        Raycastable.enabled()
        contents
        T.position(grip[0], grip[1], grip[2]).scale(options.grip_width, 0.035, 0.035) {
            R.cube() { C.rgba(GRIP_COLOR[0], GRIP_COLOR[1], GRIP_COLOR[2], 1.0) }
        }
        // What holds the grip off the panel.
        T.position(grip[0], grip[1], grip[2] / 2.0).scale(0.03, 0.02, Math.abs(grip[2])) {
            R.cube() { C.rgba(GRIP_COLOR[0], GRIP_COLOR[1], GRIP_COLOR[2], 1.0) }
        }
    }
    let root = T.position(options.at[0], options.at[1], options.at[2]) {
        name = options.name + "_frame"
        dragged
        panel
    }
    fn set_open(t: f32) {
        state.open = Math.clamp(t, 0.0, 1.0)
        panel.update_transform([0.0, -state.open * options.drop, 0.0], [0.0, 0.0, 0.0], [1.0, 1.0, 1.0])
    }
    fn follow() { set_open(-dragged.trs().translation[1] / options.drop) }
    on(panel, "DragMove", fn(event) {
        follow()
        if options["on_open"] { options.on_open(state.open, false) }
    })
    on(panel, "DragEnd", fn(event) {
        follow()
        if state.open < SNAP { set_open(0.0) }
        if state.open > 1.0 - SNAP { set_open(1.0) }
        dragged.update_transform([0.0, -state.open * options.drop, 0.0], [0.0, 0.0, 0.0], [1.0, 1.0, 1.0])
        if options["on_open"] { options.on_open(state.open, true) }
    })
    return { root = root
        set_open = fn(t: f32) {
            set_open(t)
            dragged.update_transform([0.0, -state.open * options.drop, 0.0], [0.0, 0.0, 0.0], [1.0, 1.0, 1.0])
        }
        open = fn() -> f32 { return state.open } }
}
