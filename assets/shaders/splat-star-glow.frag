#version 450
// Kawaii star for MaterialBase.splat() points (see splat-mesh.vert for the
// shape varyings): a chubby rounded star with a pale centre, a gaussian
// glow round it and two faint sparkle rays, all inside the point's glow
// radius. Each star twinkles and sways a little on its own phase, taken
// from its instance colour (vary the colour slightly per star). Blending is
// additive, so only rgb matters.
layout(location = 2) in vec2 v_uv;
layout(location = 3) in vec4 v_color;
layout(location = 5) flat in vec4 v_shape;
layout(location = 0) out vec4 f_color;
layout(set = 1, binding = 0, std140) uniform StarGlowInputs {
    float intensity;
    float time_seconds;
    float twinkle;
    float points;
    float core;
    float flare;
} star;

void main() {
    float radius = max(v_shape.z, 1e-4);
    vec2 q = v_uv / radius;
    float rho = length(q);
    if (rho >= 1.0) discard;

    float seed = fract(dot(v_color, vec4(17.13, 31.71, 7.37, 53.91)));
    float t = star.time_seconds;
    float shimmer = 0.5 + 0.5 * sin(t * (1.1 + 2.3 * seed) + seed * 6.2832);
    float brightness = 1.0 - star.twinkle * shimmer;

    // The star's outline: points rounded tips, pulled in between them.
    float sway = sin(t * 0.6 + seed * 11.0) * 0.12;
    float theta = atan(q.y, q.x) + seed * 6.2832 + sway;
    float lobes = pow(abs(cos(theta * max(star.points, 1.0) * 0.5)), 3.0);
    float outline = star.core * mix(0.55, 1.0, lobes);
    float body = 1.0 - smoothstep(outline * 0.8, outline, rho);
    vec3 body_color = mix(v_color.rgb, vec3(1.0, 0.98, 0.9), 0.6 * (1.0 - rho / max(outline, 1e-4)));

    float halo = exp2(-7.0 * rho * rho) * (1.0 - smoothstep(0.75, 1.0, rho));
    float rays = (exp(-abs(q.y) * 60.0) * exp(-abs(q.x) * 4.0)
                + exp(-abs(q.x) * 60.0) * exp(-abs(q.y) * 4.0)) * star.flare * shimmer;

    vec3 light = body_color * body * 1.4 + v_color.rgb * (halo * 0.5 + rays);
    f_color = vec4(light * (v_color.a * star.intensity * brightness * v_shape.w), 0.0);
}
