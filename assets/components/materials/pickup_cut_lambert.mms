import { f32, vec3 } from "types"

let definition = MaterialDefinition(MaterialBase.vertex_lambert()).opaque_bucket("near")
    .fragment("assets/shaders/pickup-cut-lambert.frag")
    .inputs({ minimum_light: f32, rim_strength: f32, rim_power: f32, rim_color: vec3 })

export fn pickup_cut_lambert() {
    return Material(definition).inputs({
        minimum_light = 0.14
        rim_strength = 0.45
        rim_power = 3.5
        rim_color = [0.90, 0.94, 1.0]
    })
}
