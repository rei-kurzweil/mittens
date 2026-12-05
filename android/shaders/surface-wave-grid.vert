#version 450
// MaterialBase.wave_grid() on the mobile renderer: surface.vert with each
// vertex lifted along world +Y by three directional swells, the same as the
// desktop's wave-grid-mesh.vert (same directions, wavelengths and speeds, so
// fragments written for it match). The material's uniform block must begin
// with: float time_seconds; float big_height; float big_length;
layout(location = 0) in vec3 position;
layout(location = 5) in vec2 uv;
layout(location = 8) in vec3 normal;
layout(location = 1) in mat4 model;
layout(location = 6) in vec4 color;
layout(set = 0, binding = 0, std140) uniform Camera {
    mat4 view; mat4 proj; mat3 camera2d; vec2 viewport; vec2 pad;
    vec3 ambient; uint renderer_flags;
} camera;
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
layout(location = 6) flat out float v_roughness;

float wave_height(vec2 p, vec2 direction, float wavelength, float amplitude, float speed, float t) {
    float k = 6.2831853 / wavelength;
    vec2 d = normalize(direction);
    return amplitude * sin(k * dot(d, p) - speed * k * t);
}

void main() {
    vec4 world = model * vec4(position, 1.0);
    float t = waves.time_seconds;
    float length_ = max(waves.big_length, 0.01);
    float speed = sqrt(9.81 * length_ / 6.2831853);
    vec2 p = world.xz;
    world.y += wave_height(p, vec2(1.0, 0.35), length_, waves.big_height, speed, t)
        + wave_height(p, vec2(-0.45, 1.0), length_ * 0.71, waves.big_height * 0.6, speed * 0.84, t)
        + wave_height(p, vec2(0.8, -0.6), length_ * 1.37, waves.big_height * 0.8, speed * 1.17, t);
    gl_Position = camera.proj * camera.view * world;
    v_world_pos = world.xyz;
    v_normal = normalize(transpose(inverse(mat3(model))) * normal);
    v_uv = uv; v_color = color;
    v_emissive = 0.0; v_transmission = vec4(0.0); v_roughness = 0.0;
}
