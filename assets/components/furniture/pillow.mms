// A bed pillow, a stand-in for a GLB model: a flattened sphere 0.50 wide,
// 0.15 thick and 0.35 deep (multiples of 5 cm), in a soft fabric colour.
// The origin is at the pillow's centre on whatever it lies on (its bottom).
// color: [r, g, b] (optional, off-white).
// Returns its root T.
import { furniture_surface } from "./furniture_parts.mms"

export let PILLOW_SIZE = [0.50, 0.15, 0.35]

export fn pillow(name, color) {
    if color == null { color = [0.95, 0.94, 0.90] }
    let m = furniture_surface()
    let root = T {
        name = name
        Raycastable.disabled()
        T.position(0.0, PILLOW_SIZE[1] / 2.0, 0.0).scale(PILLOW_SIZE[0], PILLOW_SIZE[1], PILLOW_SIZE[2]) {
            R.sphere() { m C.rgba(color[0], color[1], color[2], 1.0) }
        }
    }
    return root
}
