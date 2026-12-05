import { anime_surface } from "../materials/anime_surface.mms"
import { ui_unlit_material } from "../materials/ui_unlit.mms"

// A flat LCD monitor on a short stand that shows camera captures. The origin
// is under the middle of its stand; the screen faces +Z.
//
// The screen holds one layer per camera feed (each sampling that feed's
// capture texture, Texture.camera); show(index) brings one forward and the
// rest stay hidden, so switching cameras is only a visibility change. Until
// its feed has been captured, the screen reads "NO SIGNAL" over black.
//
// feeds: [{ feed (a capture-target Camera3D), label }].
// options (all optional): name, width (0.56 m screen), aspect (16 / 9).
// Returns { root, corner (a spot on the bezel's top right), side (a spot on
// the bezel's right edge, low: a socket goes there), show(index),
// captured(index), selected(), add_feed(feed, label) (one more layer, its
// index the next) }.
let BEZEL = 0.02

export fn lcd_computer_monitor(feeds, options) {
    let name = "lcd_computer_monitor"
    let width = 0.56
    let aspect = 16.0 / 9.0
    if options {
        if options["name"] != null { name = options.name }
        if options["width"] != null { width = options.width }
        if options["aspect"] != null { aspect = options.aspect }
    }
    let height = width / aspect
    // Text and stand grow with the screen (sized for 0.56 m).
    let k = width / 0.56
    let body = anime_surface()
    let screen_material = ui_unlit_material()
    let center_y = 0.14 + height / 2.0 + BEZEL
    // seen["" + i]: feed i has been captured (a table: arrays aren't
    // mutated by index here).
    let state = { selected = 0 seen = {} }

    let label = Text { "" C.rgba(0.70, 0.95, 0.75, 1.0) }
    let no_signal = Text { "NO SIGNAL" C.rgba(0.85, 0.86, 0.90, 1.0) }
    let layers = []
    let root = T {
        name = name
        // Foot, neck and bezel.
        T.position(0.0, 0.01, 0.02).scale(0.22 * k, 0.02, 0.16 * Math.sqrt(k)) { R.cube() { body C.rgba(0.14, 0.15, 0.17, 1.0) } }
        T.position(0.0, 0.08, -0.02).scale(0.04, 0.14, 0.03) { R.cube() { body C.rgba(0.14, 0.15, 0.17, 1.0) } }
        T.position(0.0, center_y, -0.01).scale(width + 2.0 * BEZEL, height + 2.0 * BEZEL, 0.025) {
            R.cube() { body C.rgba(0.10, 0.10, 0.12, 1.0) }
        }
        // Black behind every layer.
        T.position(0.0, center_y, 0.0035).scale(width, height, 1.0) {
            R.square() { screen_material C.rgba(0.0, 0.0, 0.0, 1.0) }
        }
        T.position(-0.1 * k, center_y, 0.006).scale(0.04 * k, 0.04 * k, 0.04 * k) { Raycastable.disabled() no_signal }
        T.position(-width / 2.0 + 0.01 * k, center_y - height / 2.0 + 0.02 * k, 0.008).scale(0.022 * k, 0.022 * k, 0.022 * k) {
            Raycastable.disabled() label
        }
    }
    fn add_layer(i, feed) {
        // Hidden layers sit behind the black panel; the shown one in front.
        let layer = T.position(0.0, center_y, 0.001).scale(width, height, 1.0) {
            name = name + "_layer_" + i
            Raycastable.disabled()
            R.square() { screen_material C.rgba(1.0, 1.0, 1.0, 1.0) Texture.camera(feed) }
        }
        root.attach(layer)
        layers.push(layer)
    }
    // A copy: add_feed grows it without touching the caller's list.
    let shown = []
    for entry in feeds { shown.push(entry) }
    for i in range(len(shown)) { add_layer(i, shown[i].feed) }
    fn refresh() {
        for i in range(len(layers)) {
            let z = 0.001
            if i == state.selected && state.seen["" + i] { z = 0.005 }
            layers[i].update_transform([0.0, center_y, z], [0.0, 0.0, 0.0], [width, height, 1.0])
        }
        let text = ""
        if len(shown) > 0 { text = shown[state.selected].label }
        label.set_text(text)
        if len(shown) > 0 && state.seen["" + state.selected] { no_signal.set_text("") } else { no_signal.set_text("NO SIGNAL") }
    }
    refresh()
    // A spot on the bezel's top right, for a status light.
    let corner = T.position(width / 2.0 + BEZEL * 0.5, center_y + height / 2.0 + BEZEL * 0.5, 0.006) { name = name + "_corner" }
    root.attach(corner)
    // On the bezel's right edge, a quarter of the way up.
    let side = T.position(width / 2.0 + BEZEL, center_y - height / 4.0, -0.01) { name = name + "_side" }
    root.attach(side)
    return {
        root = root corner = corner side = side
        add_feed = fn(feed, text) {
            shown.push({ feed = feed label = text })
            add_layer(len(shown) - 1, feed)
            refresh()
        }
        // Show feed index (its last capture, or NO SIGNAL).
        show = fn(index) {
            state.selected = index
            refresh()
        }
        // Feed index has an image now.
        captured = fn(index) {
            state.seen["" + index] = true
            refresh()
        }
        selected = fn() { return state.selected }
    }
}
