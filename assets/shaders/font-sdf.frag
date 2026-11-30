#version 450
layout(location = 2) in vec2 v_uv;
layout(location = 3) in vec4 v_color;
layout(location = 0) out vec4 f_color;

layout(set = 1, binding = 0, std140) uniform FontInputs {
    float threshold;
    float smooth_edges;
} font;
layout(set = 1, binding = 1) uniform sampler2D base_tex;

void main() {
    float distance = texture(base_tex, v_uv).r;
    float width = clamp(0.5 * fwidth(distance), 1.0 / 255.0, 0.25);
    float coverage = mix(
        step(font.threshold, distance),
        smoothstep(font.threshold - width, font.threshold + width, distance),
        font.smooth_edges
    );
    float alpha = coverage * v_color.a;
    if (alpha <= 0.001) {
        discard;
    }
    f_color = vec4(v_color.rgb, alpha);
}
