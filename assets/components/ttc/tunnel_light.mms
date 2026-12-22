import { emissive_surface } from "../materials/emissive_surface.mms"
import { gaussian_glow_material, glow_point, keep_shared } from "../materials/glow_splat.mms"

let shared = { core = null glare = null }

export fn tunnel_corner_light(name: str) -> any {
    if !shared.core {
        shared.core = keep_shared(emissive_surface())
        shared.glare = keep_shared(gaussian_glow_material(1.0))
    }
    return T {
        name = name
        PL.color(1.0, 1.0, 1.0).intensity(1.25).distance(34.0) {}
        T.scale(0.09, 0.075, 0.33) {
            R.cube() { shared.core C.rgba(0.95, 0.96, 1.0, 1.0) }
        }
        T {
            shared.glare
            glow_point(0.32, [0.91, 0.95, 1.0, 0.17])
        }
    }
}
