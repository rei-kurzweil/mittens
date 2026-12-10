#version 450
// Gaussian ellipse along a line for MaterialBase.splat() (glow_ray in
// assets/components/materials/glow_splat.mms; see splat-mesh.vert for the
// varyings). The line's halo is half_size.x + radius long each way and
// radius across; this fills it with one elongated gaussian, brightest at its
// centre, instead of the even capsule splat-glow-gaussian.frag draws.
// Blending is additive, so only rgb matters.
layout(location = 2) in vec2 v_uv;
layout(location = 3) in vec4 v_color;
layout(location = 5) flat in vec4 v_shape;
layout(location = 0) out vec4 f_color;
layout(set = 1, binding = 0, std140) uniform RayInputs {
    float intensity;
} ray;

void main() {
    float radius = max(v_shape.z, 1e-4);
    vec2 q = v_uv / vec2(v_shape.x + radius, radius);
    float t2 = dot(q, q);
    if (t2 >= 1.0) discard;
    float halo = exp2(-6.0 * t2) * (1.0 - smoothstep(0.64, 1.0, t2));
    f_color = vec4(v_color.rgb * (v_color.a * ray.intensity * halo * v_shape.w), 0.0);
}
