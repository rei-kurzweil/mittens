import { emissive_surface } from "./materials/emissive_surface.mms"

let shared = { leds = null }

// Roof fixture. The arm, LED strip and single spotlight turn together.
export fn lamp(label, position, yaw, metal) {
    let warm = [1.0, 0.89, 0.82]
    if !shared.leds { shared.leds = emissive_surface() }
    let leds = shared.leds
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
                    T.position(0.0, -0.065, 0.10).rotation(Math.pi / 2.0, 0.0, 0.0) {
                        SL.color(warm[0], warm[1], warm[2]).intensity(4.5).distance(20.0).angle(0.84).penumbra(0.55)
                    }
                }
            }
        }
    }
}
