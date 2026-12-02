#version 450
// Gaussian glow cone for MaterialBase.splat() on the line shape (glow_cone in
// assets/components/materials/glow_splat.mms; see splat-mesh.vert for the
// varyings). The base is the line's local -X end. The gaussian is brightest
// on the axis at the base, narrows to taper * radius at the tip and fades to
// zero along the length; behind the base it rounds off over the radius.
// Blending is additive, so only rgb matters.
layout(location = 2) in vec2 v_uv;
layout(location = 3) in vec4 v_color;
layout(location = 5) flat in vec4 v_shape;
layout(location = 0) out vec4 f_color;
layout(set = 1, binding = 0, std140) uniform ConeInputs {
    float intensity;
    float taper;
} cone;

void main() {
    float span = max(2.0 * v_shape.x, 1e-4);
    float radius = max(v_shape.z, 1e-4);
    // Metres from the base along the axis, then the fraction of the length.
    float x = v_uv.x + v_shape.x;
    float s = clamp(x / span, 0.0, 1.0);
    float r = radius * mix(1.0, cone.taper, s);
    vec2 q = vec2(max(-x, 0.0) / radius, abs(v_uv.y) / r);
    float t2 = dot(q, q);
    if (t2 >= 1.0 || s >= 1.0) discard;
    float across = exp2(-6.0 * t2) * (1.0 - smoothstep(0.64, 1.0, t2));
    float along = exp2(-3.0 * s * s) * (1.0 - s);
    f_color = vec4(v_color.rgb * (v_color.a * cone.intensity * across * along * v_shape.w), 0.0);
}
