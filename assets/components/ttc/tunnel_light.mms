import { emissive_surface } from "../materials/emissive_surface.mms"
import { gaussian_glow_material, glow_line, keep_shared } from "../materials/glow_splat.mms"

// The tunnels' lights: single bare fluorescent tubes (60 cm, 4 cm across)
// spaced out along the upper corners, each with a soft glow line for its
// glare. They light nothing themselves: one faint TubeLight per tunnel piece
// (tunnel_fill_light) runs along its ceiling, so a long string of tubes
// costs one light.
//
// tunnel_tubes(name, spots): spots [{ position, yaw }], each tube along
// local Z turned by yaw; every tube in one combined mesh and their glows in
// one instanced draw. tunnel_fill_light(name, length): the TubeLight
// along local Z, centred on the origin. TUBE_SPACING is how far apart a
// piece spaces its tubes (about; they're spread evenly).
export let TUBE_SPACING: f32 = 8.0
let TUBE_LENGTH = 0.6
let TUBE_RADIUS = 0.02
let TUBE_COLOR = [0.94, 0.97, 1.0]
let GLOW_RADIUS = 0.2
let GLOW_ALPHA = 0.5
let FILL_INTENSITY = 1.4
let FILL_DISTANCE = 10.0

let shared = { core = null glare = null }
fn materials() -> any {
    if !shared.core {
        shared.core = keep_shared(emissive_surface())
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

export fn tunnel_fill_light(name: str, length: f32) -> any {
    return TubeLight.color(TUBE_COLOR[0], TUBE_COLOR[1], TUBE_COLOR[2]).intensity(FILL_INTENSITY)
        .distance(FILL_DISTANCE).length(length) { name = name }
}
