#version 450

layout(location = 0) in vec3 in_pos;
layout(location = 5) in vec2 in_uv;
layout(location = 8) in vec3 in_normal;

// Per-instance model matrix.
layout(location = 1) in vec4 i_model_c0;
layout(location = 2) in vec4 i_model_c1;
layout(location = 3) in vec4 i_model_c2;
layout(location = 4) in vec4 i_model_c3;
layout(location = 6) in vec4 i_color;
layout(location = 7) in float i_emissive;
layout(location = 9) in float i_opacity;
layout(location = 12) in vec4 i_transmission;
layout(location = 13) in float i_transmission_roughness;

// Set 0: global camera.
// Unified camera path: clip = proj * view * world.
layout(set = 0, binding = 0) uniform CameraUBO {
    mat4 view;
    mat4 proj;
    mat3 camera2d;
    vec2 viewport;
    vec2 _pad0;
    vec3 ambient_light;
    uint renderer_flags;
} ubo;

layout(location = 0) out vec3 v_world_pos;
layout(location = 1) out vec3 v_normal;
layout(location = 2) out vec2 v_uv;
layout(location = 3) out vec4 v_color;
layout(location = 4) flat out float v_emissive;
layout(location = 5) flat out vec4 v_transmission;
layout(location = 6) flat out float v_transmission_roughness;

void main() {
    mat4 model = mat4(i_model_c0, i_model_c1, i_model_c2, i_model_c3);

    vec4 world = model * vec4(in_pos, 1.0);

    // World-space outputs (lighting expects world-space lights).
    v_world_pos = world.xyz;

    // Object-space normal provided by CPU mesh data; transform into world space.
    v_normal = normalize(mat3(model) * in_normal);
    v_uv = in_uv;
    v_color = i_color;
    v_color.a *= i_opacity;
    // Baked occlusion is the normal's length (ao_bake/vertices.rs); 1 without
    // any. Too short to be one: no normal at all.
    float open = length(in_normal);
    v_color.rgb *= open > 0.02 ? min(open, 1.0) : 1.0;
    v_emissive = i_emissive;
    v_transmission = i_transmission;
    v_transmission_roughness = i_transmission_roughness;

    gl_Position = ubo.proj * ubo.view * world;
}
