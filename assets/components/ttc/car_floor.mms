import { grip_floor, velvet_runner, GRIP_GREY, VELVET_RED } from "./ttc_materials.mms"

// A TTC car's floor surface, a part for the new car: two halves of grippy
// grey sheet (ttc_materials.mms grip_floor, its texture repeating every
// TILE metres) with a red velvet line down the middle between them. Three
// flat quads meeting edge to edge, so nothing overlaps (no overdraw, no
// z-fighting); drawing only, the car keeps its own floor collider.
//
// Frame: the floor's top at y = 0, centred on the origin, running along
// local Z. Returns { root }.
type CarFloorOptions = { name: str, length: f32, width: f32, line_width?: f32 }

let TILE = 1.0
let LINE_WIDTH = 0.12

// A flat quad from x0 to x1 and across the floor's length, its UV repeating
// every TILE metres.
fn quad(x0: f32, x1: f32, length: f32, material: any, uri: any, color: vec3) -> any {
    let u1 = (x1 - x0) / TILE
    let v1 = length / TILE
    return T.position((x0 + x1) / 2.0, 0.0, 0.0).rotation(-Math.pi / 2.0, 0.0, 0.0).scale(x1 - x0, length, 1.0) {
        R.plane() {
            material
            C.rgba(color[0], color[1], color[2], 1.0)
            UV.uv(0.0, v1).uv(u1, v1).uv(u1, 0.0).uv(0.0, 0.0)
            if uri != null {
                Texture.with_uri(uri)
                TextureFiltering.linear()
            }
        }
    }
}

export fn car_floor(options: CarFloorOptions) -> any {
    let line = LINE_WIDTH
    if options.line_width != null { line = options.line_width }
    let half = options.width / 2.0
    let grip = grip_floor()
    let root = T {
        name = options.name
        Raycastable.disabled()
        quad(-half, -line / 2.0, options.length, grip.material, grip.uri, GRIP_GREY)
        quad(-line / 2.0, line / 2.0, options.length, velvet_runner(), null, VELVET_RED)
        quad(line / 2.0, half, options.length, grip.material, grip.uri, GRIP_GREY)
    }
    return { root = root }
}
