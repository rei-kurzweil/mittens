#version 450

layout(location = 3) flat in vec4 v_color;
layout(location = 7) flat in vec3 v_diffuse;
layout(location = 0) out vec4 f_color;

layout(set = 1, binding = 0, std140) uniform PaintInputs {
    float minimum_light;
} paint;

void main() {
    f_color = vec4(v_color.rgb * clamp(v_diffuse, vec3(paint.minimum_light), vec3(1.0)), v_color.a);
}
