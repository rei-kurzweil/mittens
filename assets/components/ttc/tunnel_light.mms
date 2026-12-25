import { ui_unlit_material as unlit_surface } from "../materials/ui_unlit.mms"
import { gaussian_glow_material, glow_line, keep_shared } from "../materials/glow_splat.mms"

// The tunnels' lights: single bare fluorescent tubes (60 cm, 4 cm across)
// spaced out along the upper corners, each with a soft glow line for its
// glare. They light nothing themselves: one lamp string per tunnel piece
// (tunnel_lamp_string: a TubeLight with a frequency) along the middle of
// its ceiling lights the piece as a point light at each pair of tubes, so
// the whole row costs one light.
//
// tunnel_tubes(name, spots): spots [{ position, yaw }], each tube along
// local Z turned by yaw; every tube in one combined mesh and their glows in
// one instanced draw. tunnel_lamp_string(name, length, lamps): the light,
// along local Z and centred on the origin, `lamps` evenly spaced along
// `length` with half a spacing at each end (where tunnel_tubes' rows put
// theirs). TUBE_SPACING is how far apart a piece spaces its tubes (about;
// they're spread evenly).
export let TUBE_SPACING: f32 = 8.0
let TUBE_LENGTH = 0.6
let TUBE_RADIUS = 0.02
let TUBE_COLOR = [0.94, 0.97, 1.0]
let GLOW_RADIUS = 0.2
let GLOW_ALPHA = 0.5
// Each lamp's strength and reach. Reaching past half the spacing, two
// lamps' pools overlap a little and the shaders keep the nearer (see
// light_string_lamp in mesh_surface_lights.glsl); far enough to light the
// floor under a lamp.
let LAMP_INTENSITY = 1.6
let LAMP_DISTANCE = 6.0

let shared = { core = null glare = null }
fn materials() -> any {
    if !shared.core {
        shared.core = keep_shared(unlit_surface())
        shared.glare = keep_shared(gaussian_glow_material(1.0))
    }
    return shared
}

export fn tunnel_tubes(name: str, spots: any) -> any {
    let m = materials()
    return T {
        name = name
        Raycastable.disabled()
        CombineMesh {
            name = name + "_tubes"
            m.core
            for spot in spots {
                let p = spot.position
                // R.cylinder runs up +Y from its origin: lay it along Z.
                T.position(p[0], p[1], p[2]).rotation(0.0, spot.yaw, 0.0) {
                    T.position(0.0, 0.0, -TUBE_LENGTH / 2.0).rotation(Math.pi / 2.0, 0.0, 0.0) {
                        R.cylinder(TUBE_RADIUS, TUBE_LENGTH, 8) { C.rgba(TUBE_COLOR[0], TUBE_COLOR[1], TUBE_COLOR[2], 1.0) }
                    }
                }
            }
        }
        // Glow lines run along local X: turn them onto Z.
        T {
            m.glare
            for spot in spots {
                let p = spot.position
                T.position(p[0], p[1], p[2]).rotation(0.0, spot.yaw + Math.pi / 2.0, 0.0) {
                    glow_line(TUBE_LENGTH, GLOW_RADIUS, [TUBE_COLOR[0], TUBE_COLOR[1], TUBE_COLOR[2], GLOW_ALPHA])
                }
            }
        }
    }
}

export fn tunnel_lamp_string(name: str, length: f32, lamps: f32) -> any {
    return TubeLight.color(TUBE_COLOR[0], TUBE_COLOR[1], TUBE_COLOR[2]).intensity(LAMP_INTENSITY)
        .distance(LAMP_DISTANCE).length(length).frequency(lamps / length).phase(0.5) { name = name }
}
