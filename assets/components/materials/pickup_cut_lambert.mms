import { f32 } from "types"

let definition = MaterialDefinition(MaterialBase.vertex_lambert()).opaque_bucket("near")
    .fragment("assets/shaders/pickup-cut-lambert.frag")
    .inputs({ minimum_light: f32 })

export fn pickup_cut_lambert() {
    return Material(definition).inputs({ minimum_light = 0.14 })
}
