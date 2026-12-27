import { f32, vec3 } from "types"

// Per-vertex lambert for any opaque bucket (flat across each face of a box),
// never darker than minimum_light, with a rim light toward the silhouette.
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
