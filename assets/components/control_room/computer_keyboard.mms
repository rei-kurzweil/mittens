import { anime_surface } from "../materials/anime_surface.mms"
import { gaussian_glow_material, glow_rect, keep_shared } from "../materials/glow_splat.mms"

// A flat keyboard with a row of large keys, each pressed by pointing and
// clicking (XR trigger or mouse). The origin is under the middle of its
// base on the desk; the keys face up, the labels toward +Z (the user).
//
// Toggle keys carry a soft glow (a gaussian splat lying just over the key):
// green while on, yellow while off; set_lit(label, on) sets it.
//
// labels: the keys, left to right (e.g. ["Capture", "Camera", "Arm", "Scan"]).
// options (all optional): name, color, key_color ([r, g, b]), toggles (the
// labels that are toggles).
// Returns { root, keys, set_lit(label, on) }: keys[label] is the key's root;
// on(key, "Click", ...) for its presses.
let KEY_WIDTH = 0.16
let KEY_DEPTH = 0.07
let KEY_GAP = 0.02
let GLOW_ON = [0.25, 1.0, 0.4, 0.9]
let GLOW_OFF = [1.0, 0.82, 0.15, 0.7]

let shared = { glow = null }
fn glow_material() {
    if !shared.glow { shared.glow = keep_shared(gaussian_glow_material(1.8)) }
    return shared.glow
}

export fn computer_keyboard(labels, options) {
    let name = "computer_keyboard"
    let color = [0.20, 0.21, 0.24]
    let key_color = [0.86, 0.87, 0.89]
    let toggles = []
    if options {
        if options["name"] != null { name = options.name }
        if options["color"] != null { color = options.color }
        if options["key_color"] != null { key_color = options.key_color }
        if options["toggles"] != null { toggles = options.toggles }
    }
    let material = anime_surface()
    let count = len(labels)
    let width = count * (KEY_WIDTH + KEY_GAP) + KEY_GAP
    let root = T {
        name = name
        T.position(0.0, 0.0125, 0.0).scale(width, 0.025, KEY_DEPTH + 2.0 * KEY_GAP) {
            R.cube() { material C.rgba(color[0], color[1], color[2], 1.0) Raycastable.disabled() }
        }
    }
    let keys = {}
    let glows = {}
    for i in range(count) {
        let label = labels[i]
        let x = -width / 2.0 + KEY_GAP + (i + 0.5) * (KEY_WIDTH + KEY_GAP)
        let caption = Text { label C.rgba(0.12, 0.13, 0.16, 1.0) }
        let key = T.position(x, 0.035, 0.0) {
            name = name + "_key_" + i
            T.scale(KEY_WIDTH, 0.02, KEY_DEPTH) {
                R.cube() {
                    material C.rgba(key_color[0], key_color[1], key_color[2], 1.0)
                    Raycastable.click_only() { interaction_priority(180) }
                }
            }
            // Lying on the key top, reading from the user's side.
            T.position(-KEY_WIDTH / 2.0 + 0.012, 0.011, 0.012).rotation(-Math.pi / 2.0, 0.0, 0.0).scale(0.02, 0.02, 0.02) {
                Raycastable.disabled()
                caption
            }
        }
        root.attach(key)
        keys[label] = key
        let toggle = false
        for name_of in toggles { if name_of == label { toggle = true } }
        if toggle {
            // Flat over the key top (glow_rect lies in its local XY plane).
            let glow = T.position(x, 0.047, 0.0).rotation(-Math.pi / 2.0, 0.0, 0.0) {
                name = name + "_glow_" + i
                Raycastable.disabled()
                glow_material()
                glow_rect(KEY_WIDTH, KEY_DEPTH, 0.03, GLOW_OFF)
            }
            root.attach(glow)
            glows[label] = glow.query_all("renderable")
        }
    }
    fn set_lit(label, on) {
        let parts = glows[label]
        if !parts { return }
        let tint = GLOW_OFF
        if on { tint = GLOW_ON }
        for part in parts { part.set_color(tint) }
    }
    return { root = root keys = keys set_lit = set_lit }
}
