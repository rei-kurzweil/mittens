import { ui_unlit_material as unlit_surface } from "../materials/ui_unlit.mms"
import { gaussian_glow_material, glow_point, glow_rect, keep_shared } from "../materials/glow_splat.mms"
import { brushed_metal } from "./ttc_materials.mms"

// A TTC train end's lights, a part for the new car: a red lamp at the top
// left and top right, each with a soft analytic glow round it and a red
// point light, and between them a black panel showing the line and
// destination ("1 Finch", "1 Vaughan") in glowing amber, with a long amber
// glow over it and an orange tube light above it that lights the tunnel
// ceiling between the red glows.
//
// Frame: the origin is on the end's outside face at the sign's middle; the
// lights face local +Z (out of the train). options: name, destination
// (default "1 Finch"), width (the end's width, 3 m), light (false leaves out
// the point and tube lights, e.g. for a car in the middle of a train).
// Returns { root, set_destination(text) }.
type TrainEngineLightsOptions = { name: str, destination?: str, width?: f32, light?: bool }

let RED = [1.0, 0.08, 0.05]
let AMBER = [1.0, 0.55, 0.10]
let PANEL = [1.0, 0.24]
let PANEL_COLOR = [0.02, 0.02, 0.02]
let LAMP = 0.12
// Glyph cell size: each character is about this wide.
let TEXT_SIZE = 0.10
let RED_GLOW = 0.30
let AMBER_GLOW = 0.16

let shared = { glow = null lamp = null }
fn materials() -> any {
    if !shared.glow {
        shared.glow = keep_shared(gaussian_glow_material(2.4))
        shared.lamp = keep_shared(unlit_surface())
    }
    return shared
}

export fn train_engine_lights(options: TrainEngineLightsOptions) -> any {
    let name = options.name
    let destination = "1 Finch"
    let width = 3.0
    let with_light = true
    if options.destination != null { destination = options.destination }
    if options.width != null { width = options.width }
    if options.light == false { with_light = false }
    let m = materials()
    let lamp_x = width / 2.0 - 0.22
    // Text sits with its top-left at its position: centre it on the panel.
    let text = Text { name = name + "_destination" destination C.rgba(AMBER[0], AMBER[1], AMBER[2], 1.0) EM.on() }
    let text_spot = T.position(-len(destination) * TEXT_SIZE / 2.0, TEXT_SIZE / 2.0, 0.025).scale(TEXT_SIZE, TEXT_SIZE, TEXT_SIZE) {
        Raycastable.disabled()
        text
    }
    let root = T {
        name = name
        Raycastable.disabled()
        // The black panel.
        T.position(0.0, 0.0, 0.01).scale(PANEL[0], PANEL[1], 0.02) {
            R.cube() { brushed_metal().material C.rgba(PANEL_COLOR[0], PANEL_COLOR[1], PANEL_COLOR[2], 1.0) }
        }
        text_spot
        // The red lamps.
        for side in [-1.0, 1.0] {
            T.position(side * lamp_x, 0.05, 0.015).scale(LAMP, LAMP, 0.03) {
                R.cube() { m.lamp C.rgba(RED[0], RED[1], RED[2], 1.0) }
            }
        }
        // Analytic glows: round each lamp, and a long amber one over the sign.
        T {
            m.glow
            for side in [-1.0, 1.0] {
                // Out from the car a little, so less of it hides behind the end.
                T.position(side * lamp_x, 0.05, 0.12) { glow_point(RED_GLOW, [RED[0], RED[1], RED[2], 0.9]) }
            }
            T.position(0.0, 0.0, 0.04) { glow_rect(PANEL[0] * 0.85, PANEL[1] * 0.5, AMBER_GLOW, [AMBER[0], AMBER[1], AMBER[2], 0.55]) }
        }
    }
    if with_light {
        let lights = T {
            for side in [-1.0, 1.0] {
                T.position(side * lamp_x, 0.05, 0.2) {
                    PL.color(RED[0], RED[1], RED[2]).intensity(0.8).distance(5.0) { name = name + "_red_" + side }
                }
            }
            // Along local X (turned from its own Z), a little out and up:
            // an orange wash on the ceiling ahead of the sign.
            T.position(0.0, 0.18, 0.3).rotation(0.0, Math.pi / 2.0, 0.0) {
                TubeLight.color(AMBER[0], AMBER[1] * 0.8, AMBER[2]).intensity(1.0).distance(4.0).length(PANEL[0] * 0.9) {
                    name = name + "_sign_light"
                }
            }
        }
        root.attach(lights)
    }
    fn set_destination(value: str) {
        text.set_text(value)
        text_spot.update_transform([-len(value) * TEXT_SIZE / 2.0, TEXT_SIZE / 2.0, 0.025], [0.0, 0.0, 0.0], [TEXT_SIZE, TEXT_SIZE, TEXT_SIZE])
    }
    return { root = root set_destination = set_destination }
}
