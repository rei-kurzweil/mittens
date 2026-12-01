#version 450

layout(location = 0) in vec3 in_pos;
layout(location = 8) in vec3 in_normal;
layout(location = 1) in vec4 i_model_c0;
layout(location = 2) in vec4 i_model_c1;
layout(location = 3) in vec4 i_model_c2;
layout(location = 4) in vec4 i_model_c3;
layout(location = 6) in vec4 i_color;
layout(location = 9) in float i_opacity;

layout(set = 0, binding = 0, std140) uniform CameraUBO {
    mat4 view; mat4 proj; mat3 camera2d; vec2 viewport; vec2 _pad0;
    vec3 ambient_light; uint renderer_flags;
} camera;

struct Light { vec4 pos_intensity; vec4 color_distance; vec4 direction_angle; uvec4 meta; };
layout(set = 0, binding = 1, std430) readonly buffer LightsSSBO {
    uint count; uint _pad0; uint _pad1; uint _pad2; Light lights[64];
} scene;

layout(location = 0) out vec3 v_world_pos;
layout(location = 1) flat out vec3 v_normal;
layout(location = 3) flat out vec4 v_color;
layout(location = 7) flat out vec3 v_diffuse;

void main() {
    mat4 model = mat4(i_model_c0, i_model_c1, i_model_c2, i_model_c3);
    vec4 world = model * vec4(in_pos, 1.0);
    vec3 normal = normalize(transpose(inverse(mat3(model))) * in_normal);
    vec3 diffuse = max(camera.ambient_light, vec3(0.0));
    for (uint i = 0u; i < min(scene.count, 64u); ++i) {
        Light light = scene.lights[i];
        uint kind = light.meta.x;
        vec3 delta = kind == 2u ? light.pos_intensity.xyz : light.pos_intensity.xyz - world.xyz;
        float distance2 = dot(delta, delta);
        float range = light.color_distance.w;
        if (distance2 < 1e-10 || (kind != 2u && range > 0.001 && distance2 >= range * range)) continue;
        vec3 direction = delta * inversesqrt(distance2);
        float lambert = dot(normal, direction);
        if (lambert <= 0.0) continue;
        float attenuation = 1.0;
        if (kind != 2u) {
            float fade = 1.0 - sqrt(distance2) / max(range, 0.001);
            attenuation = range > 0.001 ? fade * fade : 1.0 / (1.0 + distance2);
            if (kind == 3u) {
                float outer = light.direction_angle.w;
                float inner = max(outer + 0.00001, uintBitsToFloat(light.meta.y));
                attenuation *= smoothstep(outer, inner, dot(-direction, light.direction_angle.xyz));
            }
        }
        diffuse += max(light.color_distance.rgb, vec3(0.0)) *
            (lambert * attenuation * max(light.pos_intensity.w, 0.0));
    }
    v_world_pos = world.xyz;
    v_normal = normal;
    v_diffuse = diffuse;
    v_color = vec4(i_color.rgb, i_color.a * i_opacity);
    gl_Position = camera.proj * camera.view * world;
}
