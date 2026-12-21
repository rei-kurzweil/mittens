import { emissive_surface } from "./materials/emissive_surface.mms"
import { gaussian_glow_material, glow_line, glow_material, keep_shared } from "./materials/glow_splat.mms"

let shared = { leds = null core = null halo = null }
// The LED strip's additive glow (bloom is off by default): a warm segment
// hugging the strip and a wider, fainter gaussian halo. Segments turn about
// their axis to face the viewer, so the strip glows from the side as well
// as from below.
fn glow_materials() -> any {
    if !shared.core {
        shared.core = keep_shared(glow_material(0.9))
        shared.halo = keep_shared(gaussian_glow_material(0.7))
    }
    return { core = shared.core halo = shared.halo }
}

// Roof fixture. The arm, LED strip and single spotlight turn together.
export fn lamp(label, position, yaw, metal) {
    let warm = [1.0, 0.89, 0.82]
    if !shared.leds { shared.leds = emissive_surface() }
    let leds = shared.leds
    let glow = glow_materials()
    let core = glow.core
    let halo = glow.halo
    return T.position(position[0], position[1], position[2]).rotation(0.0, yaw, 0.0) {
        name = label
        T.position(0.0, 0.045, 0.0).scale(0.36, 0.09, 0.36) {
            R.cube() { metal C.rgba(0.19, 0.18, 0.20, 1.0) }
        }
        T.position(0.0, 2.0, 0.0).scale(0.105, 4.0, 0.105) {
            R.cube() { metal C.rgba(0.23, 0.22, 0.24, 1.0) }
        }
        T.position(0.0, 3.96, 0.0) {
            TOP.hinge([1.0, 0.0, 0.0]).limits(-0.70, 0.70) {
                name = label + "_hinge"
                T.position(0.0, 0.0, 0.56) {
                    Grabbable {}
                    T.scale(0.15, 0.08, 1.12) {
                        R.cube() { metal C.rgba(0.23, 0.22, 0.24, 1.0) }
                    }
                    T.position(0.0, -0.043, 0.10).scale(0.094, 0.012, 0.80) {
                        R.cube() { leds C.rgba(warm[0], warm[1], warm[2], 1.0) Emissive.on().intensity(2.5) }
                    }
                    // Along the strip (local X turned onto Z), just under it.
                    T.position(0.0, -0.06, 0.10).rotation(0.0, Math.pi / 2.0, 0.0) {
                        name = label + "_glow"
                        Raycastable.disabled()
                        T { core glow_line(0.80, 0.10, [warm[0], warm[1], warm[2], 0.8]) }
                        T { halo glow_line(0.80, 0.45, [warm[0], warm[1], warm[2], 0.3]) }
                    }
                    T.position(0.0, -0.065, 0.10).rotation(Math.pi / 2.0, 0.0, 0.0) {
                        SL.color(warm[0], warm[1], warm[2]).intensity(4.5).distance(20.0).angle(0.84).penumbra(0.55)
                    }
                }
            }
        }
    }
}
