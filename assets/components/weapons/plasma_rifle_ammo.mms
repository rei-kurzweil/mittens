// A plasma cell for the plasma rifle: for now the bullet magazine's model
// (assets/models/bullet_ammo.glb) with its top glowing, a blue gaussian
// about twice the cell's width and a small near-white one the size of the
// opening on top of it. Push its top into a rifle's handle to refill it to
// PLASMA_CELL_SHOTS; like a magazine it fits one per thigh slot.
import { f32, str } from "types"
import { ammo_magazine } from "./bullet_magazine.mms"
import { gaussian_glow_material, glow_point, keep_shared } from "../materials/glow_splat.mms"

export let PLASMA_CELL_SHOTS: f32 = 200
export let PLASMA_AMMO_KIND: str = "plasma"
// The opening at the top of the model, in the cell's frame (its cap is at
// about 0.039 m); the cell is 2.9 cm across.
let TOP = 0.039

let shared = { outer = null inner = null }
fn outer_material() -> any {
    if !shared.outer { shared.outer = keep_shared(gaussian_glow_material(1.5)) }
    return shared.outer
}
fn inner_material() -> any {
    if !shared.inner { shared.inner = keep_shared(gaussian_glow_material(2.2)) }
    return shared.inner
}

export fn plasma_rifle_ammo(name: str) -> any {
    let cell = ammo_magazine(name, PLASMA_AMMO_KIND, PLASMA_CELL_SHOTS)
    let outer = outer_material()
    let inner = inner_material()
    // Camera-facing, so the top glows from any side. Additive, so the
    // small one brightens the middle of the large one.
    let glow = T.position(0.0, TOP, 0.0) {
        name = name + "_glow"
        Raycastable.disabled()
        T { outer glow_point(0.03, [0.2, 0.55, 1.0, 0.8]) }
        T { inner glow_point(0.009, [0.75, 0.9, 1.0, 1.0]) }
    }
    cell.attach(glow)
    return cell
}
