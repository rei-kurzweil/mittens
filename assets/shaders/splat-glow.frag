#version 450
// Default fragment for MaterialBase.splat() (see splat-mesh.vert for the
// shape varyings). The halo is the distance from the shape (a point, a line
// segment or a rectangle) divided by the glow radius; with no radius it is an
// ellipse, the elliptical distance from the centre to the rim. Either is
// shaped by a falloff:
//   falloff 0: (1 - t^2)^3, exactly zero at the radius;
//   falloff 1: exp2(-6 t^2), faded to zero just inside the radius.
// Blending is additive, so only rgb matters.
layout(location = 2) in vec2 v_uv;
layout(location = 3) in vec4 v_color;
layout(location = 5) flat in vec4 v_shape;
layout(location = 0) out vec4 f_color;
layout(set = 1, binding = 0, std140) uniform GlowInputs {
    float intensity;
    float falloff;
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
    float t2 = t * t;
    float halo;
    if (glow.falloff < 0.5) {
        float k = 1.0 - t2;
        halo = k * k * k;
    } else {
        halo = exp2(-6.0 * t2) * (1.0 - smoothstep(0.8, 1.0, t));
    }
    f_color = vec4(v_color.rgb * (v_color.a * glow.intensity * halo * v_shape.w), 0.0);
}
