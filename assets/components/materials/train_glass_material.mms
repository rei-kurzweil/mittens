import { vec3 } from "types"
import { keep_shared } from "./glow_splat.mms"

let definition = MaterialDefinition(MaterialBase()).fragment("assets/shaders/train-glass.frag")
    .inputs({ tint: vec3 })
let shared = { material = null }

export fn train_glass_material() -> any {
    if !shared.material {
        shared.material = keep_shared(Material(definition).inputs({
            tint = [0.97, 0.92, 0.84]
        }))
    }
    return shared.material
}
