import { f32, vec3 } from "types"

let definition = MaterialDefinition(MaterialBase.vertex_lambert()).opaque_bucket("near")
    .fragment("assets/shaders/pickup-cut-lambert.frag")
    .inputs({ minimum_light: f32, rim_strength: f32, rim_power: f32, rim_color: vec3 })

// The same shading for other surfaces, in any opaque bucket: per-vertex
// lambert (flat across each face of a box), never darker than
// minimum_light, with a rim light toward the silhouette.
let shared = { near = null middle = null far = null }
export fn vertex_lambert_rim(bucket, inputs) {
    if bucket == null { bucket = "middle" }
    if shared[bucket] == null {
        shared[bucket] = MaterialDefinition(MaterialBase.vertex_lambert()).opaque_bucket(bucket)
            .fragment("assets/shaders/pickup-cut-lambert.frag")
            .inputs({ minimum_light: f32, rim_strength: f32, rim_power: f32, rim_color: vec3 })
    }
    return Material(shared[bucket]).inputs(inputs)
}

export fn pickup_cut_lambert() {
    return Material(definition).inputs({
        minimum_light = 0.14
        rim_strength = 0.45
        rim_power = 3.5
        rim_color = [0.90, 0.94, 1.0]
    })
}
