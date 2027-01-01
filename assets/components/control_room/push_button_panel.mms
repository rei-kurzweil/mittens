import { str, vec3 } from "types"
import { anime_surface } from "../materials/anime_surface.mms"
import { gaussian_glow_material, glow_rect, keep_shared } from "../materials/glow_splat.mms"

// A metal box on a desk with a row of square push buttons, each with its name
// under it: bright and glowing while on, dark while off. Press one by pointing
// and clicking (XR trigger or mouse). This only draws and reports: the caller
// decides, then calls set_lit.
//
// The origin is under the middle of its base; the names read from +Z.
// Returns { root, buttons, set_lit(index, on) }; buttons[index] is the
// button's root: on(buttons[0], "Click", ...).
type PushButton = {
    label: any     // its lines, e.g. ["FRONT", "LIGHTS"]
    off: vec3
    lit: vec3
}

let SPACING = 0.12
let DEPTH = 0.18
let HEIGHT = 0.045
let CAP = [0.07, 0.02, 0.07]
let CAP_Z = -0.03
let BODY = [0.62, 0.64, 0.67]
let INK = [0.08, 0.08, 0.10]
let TEXT_SIZE = 0.016
// How wide a letter is, of the text's size.
let LETTER = 0.667
let GLOW_ALPHA = 0.8

let shared = { glow = null }
fn glow_material() -> any {
    if !shared.glow { shared.glow = keep_shared(gaussian_glow_material(1.4)) }
    return shared.glow
}

export fn push_button_panel(name: str, specs: any) -> any {
    let material = anime_surface()
    let count = len(specs)
    let root = T {
        name = name
        T.position(0.0, HEIGHT / 2.0, 0.0).scale(count * SPACING + 0.03, HEIGHT, DEPTH) {
            R.cube() { material C.rgba(BODY[0], BODY[1], BODY[2], 1.0) Raycastable.disabled() }
        }
    }
    let buttons = []
    let caps = []
    let halos = []
    for i in range(count) {
        let spec = specs[i]
        let x = (i - (count - 1) / 2.0) * SPACING
        let button = T.position(x, HEIGHT + CAP[1] / 2.0, CAP_Z) {
            name = name + "_button_" + i
            T.scale(CAP[0], CAP[1], CAP[2]) {
                R.cube() {
                    material
                    C.rgba(spec.off[0], spec.off[1], spec.off[2], 1.0)
                    Raycastable.click_only() { interaction_priority(180) }
                }
            }
        }
        let halo = T.position(x, HEIGHT + CAP[1] + 0.003, CAP_Z).rotation(-Math.pi / 2.0, 0.0, 0.0) {
            Raycastable.disabled()
            glow_material()
            glow_rect(CAP[0], CAP[2], 0.03, [spec.lit[0], spec.lit[1], spec.lit[2], 0.0])
        }
        root.attach(button)
        root.attach(halo)
        for row in range(len(spec.label)) {
            let words = spec.label[row]
            let caption = T.position(x - len(words) * TEXT_SIZE * LETTER / 2.0, HEIGHT + 0.0015, 0.035 + row * 0.022)
                .rotation(-Math.pi / 2.0, 0.0, 0.0).scale(TEXT_SIZE, TEXT_SIZE, TEXT_SIZE) {
                Raycastable.disabled()
                Text { words C.rgba(INK[0], INK[1], INK[2], 1.0) }
            }
            root.attach(caption)
        }
        buttons.push(button)
        caps.push(button.query("renderable"))
        halos.push(halo.query("renderable"))
    }
    fn set_lit(index: f32, on: bool) {
        let spec = specs[index]
        let color = spec.off
        let alpha = 0.0
        if on {
            color = spec.lit
            alpha = GLOW_ALPHA
        }
        caps[index].set_color([color[0], color[1], color[2], 1.0])
        halos[index].set_color([spec.lit[0], spec.lit[1], spec.lit[2], alpha])
    }
    return { root = root, buttons = buttons, set_lit = set_lit }
}
