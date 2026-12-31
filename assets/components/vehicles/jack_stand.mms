import { f32, str } from "types"
import { anime_surface } from "../materials/anime_surface.mms"

// A red jack stand holding something up at `height` (its saddle's top): four
// legs splayed from a collar to a square foot, and a ratchet post. It has no
// collider, so it can touch what it holds without pushing it.
let RED = [0.76, 0.10, 0.09]
let STEEL = [0.66, 0.68, 0.71]

export fn jack_stand(name: str, height: f32) -> any {
    let surface = anime_surface()
    let collar = height * 0.62
    let foot = 0.17
    let neck = 0.045
    let run = foot - neck
    let lean = Math.atan2(run, collar)
    let length = Math.sqrt(run * run + collar * collar)
    return T {
        name = name
        Raycastable.disabled()
        for turn in range(4) {
            T.rotation(0.0, Math.pi / 4.0 + turn * Math.pi / 2.0, 0.0) {
                T.position((foot + neck) / 2.0, collar / 2.0, 0.0).rotation(0.0, 0.0, lean).scale(0.03, length, 0.05) {
                    R.cube() { surface C.rgba(RED[0], RED[1], RED[2], 1.0) }
                }
            }
        }
        for side in [-1.0, 1.0] {
            T.position(side * foot * 0.70, 0.012, 0.0).scale(0.03, 0.024, 2.0 * foot * 0.75) {
                R.cube() { surface C.rgba(RED[0], RED[1], RED[2], 1.0) }
            }
            T.position(0.0, 0.012, side * foot * 0.70).scale(2.0 * foot * 0.75, 0.024, 0.03) {
                R.cube() { surface C.rgba(RED[0], RED[1], RED[2], 1.0) }
            }
        }
        T.position(0.0, collar, 0.0).scale(0.12, 0.09, 0.12) {
            R.cube() { surface C.rgba(RED[0], RED[1], RED[2], 1.0) }
        }
        T.position(0.0, (collar + height) / 2.0, 0.0).scale(0.05, height - collar, 0.035) {
            R.cube() { surface C.rgba(STEEL[0], STEEL[1], STEEL[2], 1.0) }
        }
        T.position(0.0, height - 0.012, 0.0).scale(0.13, 0.024, 0.08) {
            R.cube() { surface C.rgba(STEEL[0], STEEL[1], STEEL[2], 1.0) }
        }
        T.position(0.10, collar, 0.0).scale(0.14, 0.018, 0.018) {
            R.cube() { surface C.rgba(STEEL[0], STEEL[1], STEEL[2], 1.0) }
        }
    }
}
