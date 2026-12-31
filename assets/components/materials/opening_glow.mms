import { f32, vec2 } from "types"

// The glow round a doorway or window onto somewhere much brighter: one quad
// (local XY, facing +Z) to lay just off the wall or floor beside it, shaded
// by the distance from the opening (assets/shaders/opening-glow.frag).
//
// size: the quad's, in metres. opening: the bright rectangle on it, as
// { center = [x, y], size = [w, h] } from the quad's middle.
type GlowOpening = { center: vec2, size: vec2 }

let shared = { definition = null }

export fn opening_glow(size: vec2, opening: GlowOpening, falloff: f32, strength: f32) -> any {
    if shared.definition == null {
        shared.definition = MaterialDefinition(MaterialBase())
            .fragment("assets/shaders/opening-glow.frag")
            .inputs({
                quad_width: f32, quad_height: f32
                opening_x: f32, opening_y: f32
                opening_half_width: f32, opening_half_height: f32
                falloff: f32
            })
    }
    let material = Material(shared.definition).inputs({
        quad_width = size[0], quad_height = size[1]
        opening_x = opening.center[0], opening_y = opening.center[1]
        opening_half_width = opening.size[0] / 2.0, opening_half_height = opening.size[1] / 2.0
        falloff = falloff
    })
    // Under 1 so it's drawn with the transparent surfaces.
    let alpha = Math.min(strength, 0.99)
    return T.scale(size[0], size[1], 1.0) {
        Raycastable.disabled()
        R.plane() { material C.rgba(1.0, 1.0, 1.0, alpha) }
    }
}
