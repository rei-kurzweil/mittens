#version 450
layout(location = 0) in vec3 v_world_pos;
layout(location = 0) out vec4 f_color;

layout(set = 1, binding = 0, std140) uniform Dawn {
    vec3 sun_direction;
} sky;

void main() {
    vec3 direction = normalize(v_world_pos);
    vec3 sun = normalize(sky.sun_direction);
    float altitude = direction.y;
    vec2 azimuth = direction.xz / max(length(direction.xz), 0.0001);
    float sun_side = max(dot(azimuth, normalize(sun.xz)), 0.0);
    float gold = pow(sun_side, 2.7);
    vec3 horizon = mix(vec3(0.84, 0.58, 0.66), vec3(1.0, 0.88, 0.61), gold);
    vec3 color = mix(horizon, vec3(0.62, 0.46, 0.63), smoothstep(0.04, 0.78, altitude));
    color = mix(color, vec3(0.53, 0.46, 0.59), smoothstep(0.0, 0.52, -altitude));

    float alignment = max(dot(direction, sun), 0.0);
    float halo = 0.40 * pow(alignment, 8.0) + 0.18 * pow(alignment, 48.0);
    color = mix(color, vec3(1.0, 0.94, 0.73), halo);
    f_color = vec4(color, 1.0);
}
