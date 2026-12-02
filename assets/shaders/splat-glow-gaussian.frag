#version 450
// Gaussian splat for the same shape varyings as splat-glow.frag.
layout(location = 2) in vec2 v_uv;
layout(location = 3) in vec4 v_color;
layout(location = 5) flat in vec4 v_shape;
layout(location = 0) out vec4 f_color;
layout(set = 1, binding = 0, std140) uniform GlowInputs {
    float intensity;
} glow;

void main() {
    float t;
    if (v_shape.z < 1e-3) {
        t = length(v_uv / max(v_shape.xy, vec2(1e-4)));
    } else {
        vec2 outside = max(abs(v_uv) - v_shape.xy, 0.0);
        t = length(outside) / v_shape.z;
    }
    if (t >= 1.0) discard;
    float halo = exp2(-6.0 * t * t) * (1.0 - smoothstep(0.8, 1.0, t));
    f_color = vec4(v_color.rgb * (v_color.a * glow.intensity * halo * v_shape.w), 0.0);
}
