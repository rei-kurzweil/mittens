// Shared pool ceramic definition and defaults, also used by indoor_pool.
// RGB tangent normals + alpha albedo: assets/textures/pool/white-tiles-surface.png
import { f32 } from "types"

// shade_floor (optional, 0.48): how dark unlit tiles go, as a fraction of
// their colour; they ramp to full where the lights reach. light_tint
// (optional, 0): how much the lit tiles take on the lights' colour (1: a gold
// sun makes them gold).
// vertex_ao (optional, 0): strength of occlusion authored in UV.x.
export fn pool_tile_material(bucket, ambient_strength, shade_floor, light_tint, vertex_ao) {
    if bucket == null { bucket = "middle" }
    if ambient_strength == null { ambient_strength = 0.0 }
    if shade_floor == null { shade_floor = 0.48 }
    if light_tint == null { light_tint = 0.0 }
    if vertex_ao == null { vertex_ao = 0.0 }
    let definition = MaterialDefinition(MaterialBase()).opaque_bucket(bucket)
        .fragment("assets/shaders/pool-tiles.frag")
        .inputs({
            tile_size: f32
            normal_strength: f32
            specular_strength: f32
            shininess: f32
            rim_strength: f32
            shade_threshold: f32
            lit_threshold: f32
            ambient_strength: f32
            shade_floor: f32
            light_tint: f32
            vertex_ao: f32
        })
    return Material(definition).inputs({
        tile_size = 0.25
        normal_strength = 1.0
        specular_strength = 0.65
        shininess = 64.0
        rim_strength = 0.2
        shade_threshold = 0.05
        lit_threshold = 2.0
        ambient_strength = ambient_strength
        shade_floor = shade_floor
        light_tint = light_tint
        vertex_ao = vertex_ao
    })
}
