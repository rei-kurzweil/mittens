#version 450
layout(location = 0) in vec3 v_world_pos;
layout(location = 1) in vec3 v_normal;
layout(location = 3) in vec4 v_color;
layout(location = 0) out vec4 f_color;

layout(set = 0, binding = 0, std140) uniform CameraUBO {
    mat4 view;
    mat4 proj;
    mat3 camera2d;
    vec2 viewport;
    vec2 _pad0;
    vec3 ambient_light;
    uint renderer_flags;
} camera;
layout(set = 1, binding = 0, std140) uniform ShieldInputs {
    float rim_power;
} shield;

void main() {
    vec3 normal = normalize(mat3(camera.view) * v_normal);
    vec3 toward_eye = normalize(-(camera.view * vec4(v_world_pos, 1.0)).xyz);
    float grazing = 1.0 - abs(dot(normal, toward_eye));
    float alpha = v_color.a * pow(grazing, shield.rim_power);
    if (alpha < 0.002) discard;
    f_color = vec4(v_color.rgb, alpha);
}
