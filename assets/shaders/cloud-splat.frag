#version 450
layout(location = 0) in vec3 v_world_pos;
layout(location = 1) in vec3 v_normal;
layout(location = 2) in vec2 v_uv;
layout(location = 3) in vec4 v_color;
layout(location = 0) out vec4 f_color;

layout(set = 0, binding = 0) uniform CameraUBO {
    mat4 view;
    mat4 proj;
    mat3 camera2d;
    vec2 viewport;
    vec2 _pad0;
    vec3 ambient_light;
    uint renderer_flags;
} ubo;

const uint LIGHT_TYPE_POINT = 1u;
const uint LIGHT_TYPE_DIRECTIONAL = 2u;

struct Light {
    vec4 pos_intensity;
    vec4 color_distance;
    vec4 direction_angle;
    uvec4 meta;
};

layout(set = 0, binding = 1, std430) readonly buffer LightsSSBO {
    uint count;
    uint _pad0;
    uint _pad1;
    uint _pad2;
    Light lights[64];
} scene;

layout(set = 1, binding = 0, std140) uniform CloudInputs {
    float falloff;
    float directional_gain;
    float point_gain;
} cloud;

void main() {
    vec2 p = 2.0 * v_uv - 1.0;
    float r2 = dot(p, p);
    if (r2 >= 1.0) discard;
    float alpha = v_color.a * exp2(-cloud.falloff * r2) * (1.0 - smoothstep(0.72, 1.0, r2));
    if (alpha < 0.002) discard;

    vec3 irradiance = vec3(0.0);
    if (cloud.directional_gain > 0.0 || cloud.point_gain > 0.0) {
        vec3 right = vec3(ubo.view[0][0], ubo.view[1][0], ubo.view[2][0]);
        vec3 up = vec3(ubo.view[0][1], ubo.view[1][1], ubo.view[2][1]);
        // Give each flat splat a rounded, wrapped response to distant light.
        vec3 puff_normal = p.x * right - p.y * up + sqrt(1.0 - r2) * v_normal;
        for (uint i = 0u; i < min(scene.count, 64u); i++) {
            Light light = scene.lights[i];
            if (light.pos_intensity.w <= 0.0) continue;
            float weight = 0.0;
            if (light.meta.x == LIGHT_TYPE_DIRECTIONAL && cloud.directional_gain > 0.0) {
                vec3 direction = light.pos_intensity.xyz;
                float wrap = dot(puff_normal, direction) * inversesqrt(max(dot(direction, direction), 1e-6));
                weight = cloud.directional_gain * (0.5 + 0.5 * wrap);
            } else if (light.meta.x == LIGHT_TYPE_POINT && cloud.point_gain > 0.0) {
                vec3 delta = light.pos_intensity.xyz - v_world_pos;
                float range = light.color_distance.w;
                float fade = max(1.0 - dot(delta, delta) / max(range * range, 1e-6), 0.0);
                weight = cloud.point_gain * fade * fade;
            }
            irradiance += light.color_distance.rgb * (weight * light.pos_intensity.w);
        }
    }
    vec3 lit = v_color.rgb + (1.0 - v_color.rgb) * (1.0 - exp(-irradiance));
    f_color = vec4(lit, alpha);
}
