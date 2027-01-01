import { f32, str, vec3 } from "types"
import { anime_surface } from "../materials/anime_surface.mms"

// An open wooden crate to lay weapons on: planks, metal corners and a rim
// round a deck of packing straw at CRATE_DECK. Its origin is on the floor under
// its middle, its front +Z. What's in it is the caller's.
export let CRATE_DECK: f32 = 0.42
let RIM = 0.09
let PLANK = 0.03
let WOOD = [0.47, 0.50, 0.33]
let BRACE = [0.36, 0.38, 0.25]
let CORNER = [0.34, 0.35, 0.37]
let STRAW = [0.80, 0.69, 0.42]

export fn weapon_crate(name: str, width: f32, depth: f32) -> any {
    let surface = anime_surface()
    let top = CRATE_DECK + RIM
    fn box(at: vec3, size: vec3, color: any) -> any {
        return T.position(at[0], at[1], at[2]).scale(size[0], size[1], size[2]) {
            R.cube() { C.rgba(color[0], color[1], color[2], 1.0) }
        }
    }
    return T {
        name = name
        CombineMesh {
            name = name + "_box"
            surface
            box([0.0, CRATE_DECK / 2.0, 0.0], [width - 2.0 * PLANK, CRATE_DECK, depth - 2.0 * PLANK], STRAW)
            for side in [-1.0, 1.0] {
                box([0.0, top / 2.0, side * (depth - PLANK) / 2.0], [width, top, PLANK], WOOD)
                box([side * (width - PLANK) / 2.0, top / 2.0, 0.0], [PLANK, top, depth - 2.0 * PLANK], WOOD)
                for y in [0.10, top - 0.07] { box([0.0, y, side * (depth / 2.0 + 0.008)], [width - 0.12, 0.07, 0.016], BRACE) }
                for end in [-1.0, 1.0] {
                    box([side * (width / 2.0 - 0.025), top / 2.0, end * (depth / 2.0 - 0.025)], [0.07, top + 0.01, 0.07], CORNER)
                }
            }
        }
        T.position(0.0, CRATE_DECK / 2.0, 0.0) {
            Zone.cube([width / 2.0, CRATE_DECK / 2.0, depth / 2.0]) { Collidable.static().friction(0.85) {} }
        }
    }
}
