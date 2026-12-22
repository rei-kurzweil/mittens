#version 450
#extension GL_GOOGLE_include_directive : require

layout(location = 0) in vec3 v_world_pos;
layout(location = 1) in vec3 v_normal;
layout(location = 2) in vec2 v_uv;
layout(location = 3) in vec4 v_color;
layout(location = 0) out vec4 f_color;
layout(set = 0, binding = 0, std140) uniform CameraUBO {
    mat4 view; mat4 proj; mat3 camera2d; vec2 viewport; vec2 _pad0;
    vec3 ambient_light; uint renderer_flags;
} camera;
#include <mesh_surface_lights.glsl>
layout(set = 1, binding = 0, std140) uniform TrainGlassInputs {
    vec3 tint;
} glass;

float reflection_band(float phase) {
    float width = max(fwidth(phase), 0.035);
    return smoothstep(0.45 - width, 0.45 + width, sin(phase));
}

void main() {
    // A pane is a thin box. Shade only the surface facing this eye, so
    // looking through it never applies the glass opacity twice.
    if (!gl_FrontFacing) discard;
    vec3 normal = normalize(v_normal);
    vec3 view_pos = (camera.view * vec4(v_world_pos, 1.0)).xyz;
    vec3 view_normal = normalize(mat3(camera.view) * normal);
    vec3 to_eye = normalize(-view_pos);
    float facing = clamp(dot(view_normal, to_eye), 0.0, 1.0);

    float light_weight = 0.0;
    float lit_facing = 0.0;
    for (uint i = 0u; i < light_count(); ++i) {
        Light light = g_lights.lights[i];
        vec3 direction;
        float distance_to_light;
        if (!light_direction(light, v_world_pos, normal, direction, distance_to_light)) continue;
        float weight = max(light.pos_intensity.w, 0.0) * light_attenuation(light, direction, distance_to_light);
        float ndotl = max(dot(normal, direction), 0.0);
        lit_facing += ndotl * ndotl * weight;
        light_weight += ndotl * weight;
    }
    float light_shift = lit_facing / max(light_weight, 0.15);

    // Project onto a virtual layer behind the pane. The offset uses the
    // pane's eye-space depth, so nearby reflections slide more as you move.
    float depth = max(-view_pos.z, 0.03);
    vec2 screen_ray = view_pos.xy / (depth + 0.28);
    float screen_phase = 10.0 * (screen_ray.y + 0.36 * screen_ray.x + 0.24 * light_shift);
    float screen_band = reflection_band(screen_phase);

    // At a shallow angle, fade to a broader, flatter reflection in the
    // plane of the window. N·L shifts both band coordinates.
    vec3 reflected = reflect(-to_eye, view_normal);
    float pane_phase = 6.0 * (v_uv.x * 0.35 + v_uv.y + 0.42 * reflected.y + 0.24 * light_shift);
    float shallow_band = smoothstep(-0.5, 0.9, sin(pane_phase));
    float band = mix(shallow_band, screen_band, smoothstep(0.18, 0.70, facing));
    float shade = mix(0.77, 1.05, band);
    float alpha = mix(0.72, 1.0, band) * v_color.a;
    f_color = vec4(glass.tint * shade * v_color.rgb, alpha);
}
