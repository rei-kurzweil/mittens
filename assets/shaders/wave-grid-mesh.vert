#version 450
// MaterialBase.wave_grid(): toon-mesh.vert's interface, with each vertex
// lifted along world +Y by three directional swells, so a tessellated grid
// (R.grid) heaves with real waves. The swells are read from the material's
// own uniform block, which must begin with:
//     float time_seconds; float big_height; float big_length;
// (ocean.frag's does). They're the same three swells, directions and speeds
// as ocean.frag's big waves, so its analytic normals match the surface.

layout(location = 0) in vec3 in_pos;
layout(location = 5) in vec2 in_uv;
layout(location = 8) in vec3 in_normal;

layout(location = 1) in vec4 i_model_c0;
layout(location = 2) in vec4 i_model_c1;
layout(location = 3) in vec4 i_model_c2;
layout(location = 4) in vec4 i_model_c3;
layout(location = 6) in vec4 i_color;
layout(location = 7) in float i_emissive;
layout(location = 9) in float i_opacity;
layout(location = 12) in vec4 i_transmission;
layout(location = 13) in float i_transmission_roughness;

layout(set = 0, binding = 0) uniform CameraUBO {
    mat4 view;
    mat4 proj;
    mat3 camera2d;
    vec2 viewport;
    vec2 _pad0;
    vec3 ambient_light;
    uint renderer_flags;
} ubo;

// The prefix of the material's block that this stage reads.
layout(set = 1, binding = 0, std140) uniform WaveGridInputs {
    float time_seconds;
    float big_height;
    float big_length;
} waves;

layout(location = 0) out vec3 v_world_pos;
layout(location = 1) out vec3 v_normal;
layout(location = 2) out vec2 v_uv;
layout(location = 3) out vec4 v_color;
layout(location = 4) flat out float v_emissive;
layout(location = 5) flat out vec4 v_transmission;
layout(location = 6) flat out float v_transmission_roughness;

// One swell's height at p (ocean.frag's wave_slope, integrated).
float wave_height(vec2 p, vec2 direction, float wavelength, float amplitude, float speed, float t) {
    float k = 6.2831853 / wavelength;
    vec2 d = normalize(direction);
    return amplitude * sin(k * dot(d, p) - speed * k * t);
}

void main() {
    mat4 model = mat4(i_model_c0, i_model_c1, i_model_c2, i_model_c3);
    vec4 world = model * vec4(in_pos, 1.0);

    float t = waves.time_seconds;
    float length_ = max(waves.big_length, 0.01);
    float speed = sqrt(9.81 * length_ / 6.2831853);
    vec2 p = world.xz;
    float h = wave_height(p, vec2(1.0, 0.35), length_, waves.big_height, speed, t)
        + wave_height(p, vec2(-0.45, 1.0), length_ * 0.71, waves.big_height * 0.6, speed * 0.84, t)
        + wave_height(p, vec2(0.8, -0.6), length_ * 1.37, waves.big_height * 0.8, speed * 1.17, t);
    world.y += h;

    v_world_pos = world.xyz;
    v_normal = normalize(mat3(model) * in_normal);
    v_uv = in_uv;
    v_color = i_color;
    v_color.a *= i_opacity;
    v_emissive = i_emissive;
    v_transmission = i_transmission;
    v_transmission_roughness = i_transmission_roughness;

    gl_Position = ubo.proj * ubo.view * world;
}
