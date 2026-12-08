import { ui_unlit_material } from "./materials/ui_unlit.mms"

// Stack it under the health bar (health.add_stacked). The magenta layer
// extends beyond the center fills like an outline. Yellow covers the blue
// fill from the left and reveals blue as it drains.
let BLUE = [0.16, 0.48, 1.0, 1.0]
let MAGENTA = [0.95, 0.22, 0.61, 1.0]
let YELLOW = [1.0, 0.84, 0.18, 1.0]
let FILL_WIDTH = 9.6
let FILL_HEIGHT = 0.44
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
        // Bind each transform before putting its live handle in the array.
        let magenta = T { name = "shield_bar_fill_red" R.cube() { material C.rgba(MAGENTA[0], MAGENTA[1], MAGENTA[2], 1.0) } }
        let blue = T { name = "shield_bar_fill" R.cube() { material C.rgba(BLUE[0], BLUE[1], BLUE[2], 1.0) } }
        let yellow = T { name = "shield_bar_fill_yellow" R.cube() { material C.rgba(YELLOW[0], YELLOW[1], YELLOW[2], 1.0) } }
        let fills = [magenta, blue, yellow]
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
        let values = [layers.red, layers.blue, layers.yellow]
        for index in range(3) {
            let capacity = FILL_WIDTH
            let height = FILL_HEIGHT
            if index == 0 {
                capacity = capacity + 0.18
                height = height + 0.12
            }
            let width = capacity * Math.clamp(values[index] / 100.0, 0.0, 1.0)
            let fill = state.fills[index]
            fill.set_rendered(width > 0.0)
            if width > 0.0 {
                fill.update_transform([(width - capacity) / 2.0, 0.0, 0.005 + index * 0.028],
                    [0.0, 0.0, 0.0], [width, height, 0.02])
            }
        }
    }
    root.showing = fn() { return state.display != null }
    // layers: { blue, red, yellow }. show: on damage or a power-up, show
    // the meter until the timeout.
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
