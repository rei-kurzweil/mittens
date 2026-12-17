import { anime_surface } from "../materials/anime_surface.mms"

let GRATE = [0.62, 0.64, 0.66]

// A removable grille, with a grab target and collision that move together.
export fn subway_vent_grate(name, position, yaw) {
    let metal = anime_surface()
    let grate_w = 0.88
    let grate_h = 0.7
    let bar = 0.035
    let bars = 6
    return T.position(position[0], position[1], position[2]).rotation(0.0, yaw, 0.0) {
        name = name
        Grabbable {}
        CombineMesh {
            name = name + "_bars"
            metal
            // The frame.
            T.position(0.0, grate_h / 2.0 - bar / 2.0, 0.0).scale(grate_w, bar, 0.03) { R.cube() { C.rgba(GRATE[0], GRATE[1], GRATE[2], 1.0) } }
            T.position(0.0, -grate_h / 2.0 + bar / 2.0, 0.0).scale(grate_w, bar, 0.03) { R.cube() { C.rgba(GRATE[0], GRATE[1], GRATE[2], 1.0) } }
            T.position(-grate_w / 2.0 + bar / 2.0, 0.0, 0.0).scale(bar, grate_h, 0.03) { R.cube() { C.rgba(GRATE[0], GRATE[1], GRATE[2], 1.0) } }
            T.position(grate_w / 2.0 - bar / 2.0, 0.0, 0.0).scale(bar, grate_h, 0.03) { R.cube() { C.rgba(GRATE[0], GRATE[1], GRATE[2], 1.0) } }
            // The bars between.
            for i in range(bars) {
                let x = -grate_w / 2.0 + (i + 1) * grate_w / (bars + 1)
                T.position(x, 0.0, 0.0).scale(bar * 0.6, grate_h - 2.0 * bar, 0.02) { R.cube() { C.rgba(GRATE[0], GRATE[1], GRATE[2], 1.0) } }
            }
        }
        // What you grab, and what stops you while it's in place.
        T.scale(grate_w, grate_h, 0.05) {
            R.cube() { C.rgba(0.0, 0.0, 0.0, 1.0) Opacity.opacity(0.0) Raycastable.enabled() }
            Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.6) {} }
        }
    }
}
