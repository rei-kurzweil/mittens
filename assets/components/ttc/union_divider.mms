import { chrome } from "./ttc_materials.mms"

let SEAM = 0.008
let PANEL = 1.0
let POST_WIDTH = 0.08
let POST_DEPTH = 0.12
let LOWER_HALF = 0.035
let FACE = [0.065, 0.062, 0.064]
let SIDE = [0.013, 0.011, 0.013]

export fn union_divider(name: str, x: f32, length: f32, top: f32, dark: any) -> any {
    let lower = top / 3.0
    let upper = top - lower
    let panel_count = Math.floor(length / (PANEL + SEAM))
    let pitch = length / panel_count
    let posts = Math.floor(panel_count / 2.5)
    let metal = chrome()
    return T.position(x, 0.0, 0.0) {
        name = name
        CombineMesh {
            name = name + "_upper"
            metal.material
            Texture.with_uri(metal.uri)
            for i in range(panel_count) {
                T.position(0.0, lower + upper / 2.0, -length / 2.0 + (i + 0.5) * pitch)
                    .scale(0.06, upper, pitch - SEAM) {
                    R.cube() { C.rgba(0.40, 0.39, 0.38, 1.0) }
                }
            }
        }
        CombineMesh {
            name = name + "_base_and_posts"
            dark
            T.position(0.0, top / 2.0, 0.0).scale(0.045, top, length) {
                R.cube() { C.rgba(0.075, 0.066, 0.065, 1.0) }
            }
            T.position(0.0, lower / 2.0, 0.0).scale(2.0 * LOWER_HALF, lower, length) {
                R.cube() { C.rgba(0.109, 0.093, 0.090, 1.0) }
            }
            // Three planes per face of each post. Put the darkest albedo on
            // its two returns and a lighter charcoal on its wide face.
            for i in range(posts) {
                let z = -length / 2.0 + (i + 0.5) * 2.5 * pitch
                for side in [-1.0, 1.0] {
                    T.position(side * (LOWER_HALF + POST_DEPTH), lower / 2.0, z)
                        .rotation(0.0, side * Math.pi / 2.0, 0.0).scale(POST_WIDTH, lower, 1.0) {
                        R.plane() { C.rgba(FACE[0], FACE[1], FACE[2], 1.0) }
                    }
                    for end in [-1.0, 1.0] {
                        let yaw = 0.0
                        if end < 0.0 { yaw = Math.pi }
                        T.position(side * (LOWER_HALF + POST_DEPTH / 2.0), lower / 2.0, z + end * POST_WIDTH / 2.0)
                            .rotation(0.0, yaw, 0.0).scale(POST_DEPTH, lower, 1.0) {
                            R.plane() { C.rgba(SIDE[0], SIDE[1], SIDE[2], 1.0) }
                        }
                    }
                }
            }
        }
        T.position(0.0, top / 2.0, 0.0) {
            Zone.cube([LOWER_HALF, top / 2.0, length / 2.0]) { Collidable.static() {} }
        }
        for i in range(posts) {
            T.position(0.0, lower / 2.0, -length / 2.0 + (i + 0.5) * 2.5 * pitch) {
                Zone.cube([LOWER_HALF + POST_DEPTH, lower / 2.0, POST_WIDTH / 2.0]) { Collidable.static() {} }
            }
        }
    }
}
