import { anime_surface } from "../materials/anime_surface.mms"

// Handholds for a subway car. kind:
//   "strap"  a strap hanging `length` metres from its origin (on the
//            ceiling rail) with a triangular grip at the bottom
//   "pole"   an upright pole `length` metres tall from its origin on the
//            floor (beside the doors)
//   "rail"   a ceiling rail `length` metres long along local Z, centred on
//            its origin, that straps hang from
// options (all optional): metal and grip colours ([r, g, b]), material.
let BAR = 0.035

fn bar(position, size, color, material) {
    return T.position(position[0], position[1], position[2]).scale(size[0], size[1], size[2]) {
        R.cube() { material C.rgba(color[0], color[1], color[2], 1.0) }
    }
}

export fn subway_train_handle(kind, length, options) {
    let metal = [0.74, 0.76, 0.78]
    let grip = [0.93, 0.92, 0.88]
    let material = null
    if options {
        if options["metal"] != null { metal = options.metal }
        if options["grip"] != null { grip = options.grip }
        if options["material"] != null { material = options.material }
    }
    if !material { material = anime_surface() }
    if kind == "pole" {
        return T {
            name = "subway_train_pole"
            // R.cylinder runs from its origin up +Y.
            T.scale(BAR, length, BAR) {
                R.cylinder() { material C.rgba(metal[0], metal[1], metal[2], 1.0) }
            }
        }
    }
    if kind == "rail" {
        return T {
            name = "subway_train_rail"
            T.position(0.0, 0.0, -length / 2.0).rotation(Math.pi / 2.0, 0.0, 0.0).scale(BAR * 0.8, length, BAR * 0.8) {
                R.cylinder() { material C.rgba(metal[0], metal[1], metal[2], 1.0) }
            }
        }
    }
    // A strap: a flat band down to a triangle of three bars, point up.
    let strap = length - 0.16
    let side = 0.15
    let lean = Math.atan2(side / 2.0, 0.13)
    let slant = Math.sqrt(side * side / 4.0 + 0.13 * 0.13)
    return T {
        name = "subway_train_strap"
        CombineMesh {
            material
            bar([0.0, -strap / 2.0, 0.0], [0.025, strap, 0.012], grip, material)
            bar([0.0, -length + 0.015, 0.0], [side, 0.03, 0.03], grip, material)
            for s in [-1.0, 1.0] {
                T.position(s * side / 4.0, -strap - 0.065, 0.0).rotation(0.0, 0.0, s * lean) {
                    bar([0.0, 0.0, 0.0], [0.03, slant, 0.03], grip, material)
                }
            }
        }
    }
}
