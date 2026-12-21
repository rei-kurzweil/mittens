// The pickup's headlights: the imported lamp faces (the "headlights" node,
// one primitive holding both lamps) drawn white and emissive, and over each
// an additive warm off-white rounded-rectangle glow, softened by a wider,
// fainter gaussian ellipse. Bloom is off by default, so the glow is analytic.
//
// pickup_headlight_glows() goes in the chassis frame (forward -Z); call
// light_headlights(gltf) from the model's GLTFInitialized, and keep the
// headlights out of the truck's static batch (its one shared paint colour
// would tint them).
import { gaussian_glow_material, glow_ellipse, glow_material, glow_rect, keep_shared } from "../materials/glow_splat.mms"
import { emissive_surface } from "../materials/emissive_surface.mms"

// Each lamp face in the chassis frame, measured from mitten_pickup.glb:
// 0.34 m wide, 0.24 m tall, centred 0.41 m either side at 1.19 m up, its
// face at z -1.548. The glows sit just ahead of it.
let LAMP_X = 0.4125
let LAMP_Y = 1.187
let LAMP_Z = -1.56
let LAMP_WIDTH = 0.339
let LAMP_HEIGHT = 0.236
let WARM = [1.0, 0.86, 0.66]

let shared = { rect = null soft = null }
fn rect_material() -> any {
    if !shared.rect { shared.rect = keep_shared(glow_material(0.9)) }
    return shared.rect
}
fn soft_material() -> any {
    if !shared.soft { shared.soft = keep_shared(gaussian_glow_material(0.8)) }
    return shared.soft
}

export fn pickup_headlight_glows() -> any {
    let rect = rect_material()
    let soft = soft_material()
    return T {
        name = "pickup_headlight_glows"
        Raycastable.disabled()
        for side in [-1.0, 1.0] {
            T.position(side * LAMP_X, LAMP_Y, LAMP_Z) {
                name = "pickup_headlight_glow_" + side
                T { rect glow_rect(LAMP_WIDTH, LAMP_HEIGHT, 0.09, [WARM[0], WARM[1], WARM[2], 0.85]) }
                T { soft glow_ellipse(LAMP_WIDTH * 2.6, LAMP_HEIGHT * 2.8, [WARM[0], WARM[1], WARM[2], 0.35]) }
            }
        }
    }
}

// The lamp faces: white, unshaded and emissive.
export fn light_headlights(gltf: any) {
    for lamp in gltf.query_all("[name='headlights'] > renderable") {
        let surface = emissive_surface()
        let glow = EM.on().intensity(2.5)
        lamp.attach(surface)
        lamp.attach(glow)
        lamp.set_color([1.0, 1.0, 1.0, 1.0])
    }
}
