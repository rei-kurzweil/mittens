import { ui_unlit_material } from "./materials/ui_unlit.mms"

// Stack it under the health bar (health.add_stacked). Each layer is in
// [0, 100]. With only the blue layer, one full-height blue bar; with a
// yellow power-up's red and yellow layers, three bands in the same frame:
// yellow on top, red, then blue.
let BLUE = [0.16, 0.48, 1.0, 1.0]
let RED = [1.0, 0.30, 0.26, 1.0]
let YELLOW = [1.0, 0.84, 0.18, 1.0]
let FULL_HEIGHT = 0.44
let BAND_HEIGHT = 0.15
let BAND_Y = [0.19, 0.0, -0.19]
export fn shield_hud() {
    let material = ui_unlit_material()
    let state = { display = null fills = null layers = { blue = 100.0 red = 0.0 yellow = 0.0 } }
    let events = T {}
    // Rooftop combat scenes run at 120 BPM. Playing again replaces the timeout.
    let timer = Animation.paused().length(10.0) {
        Keyframe.at(0.0) {}
        Keyframe.at(10.0) { emit_data(events, "HideShields") }
    }
    let root = T {
        events
        timer
        // Keep the shared material alive while the display is hidden.
        T { material }
    }
    on(events, "DataEvent", fn(event) {
        if event == "HideShields" && state.display {
            state.display.remove_subtree()
            state.display = null
            state.fills = null
            if root.restack { root.restack() }
        }
    })
    fn make_display() {
        // [yellow, red, blue], drawn top to bottom when layered.
        let fills = [
            T { name = "shield_bar_fill_yellow" R.cube() { material C.rgba(YELLOW[0], YELLOW[1], YELLOW[2], 1.0) } },
            T { name = "shield_bar_fill_red" R.cube() { material C.rgba(RED[0], RED[1], RED[2], 1.0) } },
            T { name = "shield_bar_fill" R.cube() { material C.rgba(BLUE[0], BLUE[1], BLUE[2], 1.0) } },
        ]
        state.fills = fills
        return T {
            name = "shield_bar"
            Raycastable.disabled()
            Selectable.off()
            T.position(0.0, 0.0, -0.12).scale(10.0, 1.0, 0.08) {
                R.cube() { material C.rgba(0.60, 0.76, 1.0, 1.0) }
            }
            T.position(0.0, 0.0, -0.06).scale(9.6, 0.60, 0.08) {
                R.cube() { material C.rgba(0.03, 0.06, 0.15, 1.0) }
            }
            // As high over the bar as the health bar's title.
            T.position(-5.0, 1.32, 0.12) {
                Text.sdf(true) { name = "shield_bar_label" "SHIELDS" font_size(0.65) C.rgba(0.60, 0.76, 1.0, 1.0) Unlit {} }
            }
            for fill in fills { fill }
        }
    }
    fn draw() {
        if !state.fills { return }
        let layers = state.layers
        let values = [layers.yellow, layers.red, layers.blue]
        let layered = layers.red > 0.0 || layers.yellow > 0.0
        for index in range(3) {
            let width = 9.6 * Math.clamp(values[index] / 100.0, 0.0, 1.0)
            let y = 0.0
            let height = FULL_HEIGHT
            if layered {
                y = BAND_Y[index]
                height = BAND_HEIGHT
            }
            // An empty band (or red and yellow when not layered) has no size.
            if width <= 0.0 || (!layered && index < 2) {
                state.fills[index].update_transform([0.0, 0.0, 0.065], [0.0, 0.0, 0.0], [0.0, 0.0, 0.0])
            } else {
                state.fills[index].update_transform([-4.8 + width / 2.0, y, 0.065],
                    [0.0, 0.0, 0.0], [width, height, 0.09])
            }
        }
    }
    root.showing = fn() { return state.display != null }
    // layers: { blue, red, yellow }. show: on damage or a power-up, show
    // the meter (for 10 s after the last one).
    root.set_layers = fn(layers, show) {
        state.layers = layers
        if show {
            if !state.display {
                state.display = make_display()
                root.attach(state.display)
                if root.restack { root.restack() }
            }
            timer.play()
        }
        draw()
    }
    // A single blue layer.
    root.set_integrity = fn(integrity, damaged) {
        root.set_layers({ blue = integrity red = 0.0 yellow = 0.0 }, damaged)
    }
    return root
}
