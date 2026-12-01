#version 450

layout(location = 0) in vec3 v_world_pos;
layout(location = 1) flat in vec3 v_normal;
layout(location = 3) flat in vec4 v_color;
layout(location = 7) flat in vec3 v_diffuse;
layout(location = 0) out vec4 f_color;

layout(set = 0, binding = 0, std140) uniform CameraUBO {
    mat4 view; mat4 proj; mat3 camera2d; vec2 viewport; vec2 _pad0;
    vec3 ambient_light; uint renderer_flags;
} camera;
layout(set = 1, binding = 0, std140) uniform PaintInputs {
    float minimum_light;
    float rim_strength;
    float rim_power;
    vec3 rim_color;
} paint;

void main() {
    vec3 color = v_color.rgb * clamp(v_diffuse, vec3(paint.minimum_light), vec3(1.0));
    vec3 to_eye = normalize(-(camera.view * vec4(v_world_pos, 1.0)).xyz);
    vec3 view_normal = normalize(mat3(camera.view) * v_normal);
    float facing = clamp(dot(view_normal, to_eye), 0.0, 1.0);
    float rim = pow(1.0 - facing, max(paint.rim_power, 0.01)) * paint.rim_strength;
    f_color = vec4(min(v_color.rgb, color + paint.rim_color * rim), v_color.a);
}
