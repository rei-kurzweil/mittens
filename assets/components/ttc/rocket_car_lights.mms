import { anime_surface_in } from "../materials/anime_surface.mms"
import { ui_unlit_material as unlit_surface } from "../materials/ui_unlit.mms"
import { gaussian_glow_material, glow_line, keep_shared } from "../materials/glow_splat.mms"

// A Toronto Rocket car's ceiling lights: two long fluorescent banks, one
// either side of the ceiling's middle, each a shallow housing with a lit
// diffuser along its bottom, a soft glow line under it and one TubeLight
// along it (two lights per car; they go with the car's detail LOD).
//
// The origin is on the ceiling at the car's middle; the banks hang below it
// along local Z.
// options: name, length (optional, each bank's length; 14 m), offset
// (optional, each bank's middle from the car's middle across X; 0.75),
// width (optional, the diffuser's width; 0.16), color (optional [r, g, b]),
// intensity and distance (optional, each bank's tube light; 1.4, 6.0),
// light (optional; false leaves out the tube lights), glow (optional, the
// glow lines' alpha; 0.35).
// Returns the root to attach.
type RocketCarLightsOptions = {
    name: str,
    length?: f32,
    offset?: f32,
    width?: f32,
    color?: vec3,
    intensity?: f32,
    distance?: f32,
    light?: bool,
    glow?: f32
}

let HOUSING_DEPTH = 0.04
let HOUSING_LIP = 0.03
let HOUSING_COLOR = [0.80, 0.80, 0.82]
let LIGHT_COLOR = [1.0, 0.98, 0.93]
let GLOW_RADIUS = 0.18
// The tube light runs just under the diffuser.
let LIGHT_DROP = -0.08

let shared = { housing = null diffuser = null glare = null }
fn materials() -> any {
    if !shared.housing {
        shared.housing = keep_shared(anime_surface_in("near"))
        shared.diffuser = keep_shared(unlit_surface())
        shared.glare = keep_shared(gaussian_glow_material(1.0))
    }
    return shared
}

export fn rocket_car_lights(options: RocketCarLightsOptions) -> any {
    let length = 14.0
    let offset = 0.75
    let width = 0.16
    let color = LIGHT_COLOR
    let intensity = 1.4
    let distance = 6.0
    let glow_alpha = 0.35
    if options.length != null { length = options.length }
    if options.offset != null { offset = options.offset }
    if options.width != null { width = options.width }
    if options.color != null { color = options.color }
    if options.intensity != null { intensity = options.intensity }
    if options.distance != null { distance = options.distance }
    if options.glow != null { glow_alpha = options.glow }
    let m = materials()
    let housing_width = width + 2.0 * HOUSING_LIP
    let root = T {
        name = options.name
        Raycastable.disabled()
        // The housings: a shallow box per bank, its bottom face just under
        // the diffuser's edges.
        CombineMesh {
            name = options.name + "_housings"
            m.housing
            for side in [-1.0, 1.0] {
                T.position(side * offset, -HOUSING_DEPTH / 2.0, 0.0).scale(housing_width, HOUSING_DEPTH, length + 0.06) {
                    R.cube() { C.rgba(HOUSING_COLOR[0], HOUSING_COLOR[1], HOUSING_COLOR[2], 1.0) }
                }
            }
        }
        CombineMesh {
            name = options.name + "_diffusers"
            m.diffuser
            for side in [-1.0, 1.0] {
                T.position(side * offset, -HOUSING_DEPTH - 0.005, 0.0).scale(width, 0.01, length) {
                    R.cube() { C.rgba(color[0], color[1], color[2], 1.0) }
                }
            }
        }
        // Glow lines run along local X: turn them onto Z.
        T {
            m.glare
            for side in [-1.0, 1.0] {
                T.position(side * offset, -HOUSING_DEPTH - 0.02, 0.0).rotation(0.0, Math.pi / 2.0, 0.0) {
                    glow_line(length, GLOW_RADIUS, [color[0], color[1], color[2], glow_alpha])
                }
            }
        }
    }
    if options.light != false {
        for side in [-1.0, 1.0] {
            let lamp = T.position(side * offset, LIGHT_DROP, 0.0) {
                TubeLight.color(color[0], color[1], color[2]).intensity(intensity).distance(distance).length(length) {
                    name = options.name + "_light_" + side
                }
            }
            root.attach(lamp)
        }
    }
    return root
}
