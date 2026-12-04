#version 450
// Pastel sky: Bliss's gradient, haze, sun disc and glow, plus a faint
// iridescence, all analytic (no textures or noise): a thin-film sheen
// whose hue turns with the angle from the sun and the altitude, and a few
// soft neon discolourations drifting round the sun like lit cloud edges.
// The tints only shift the blue's tone (tint_strength around 0.05 to 0.1).
// Background removes camera translation, so the world position is a view
// direction. All colours are linear; time_seconds is set by the scene (a
// coarse step is fine, everything here moves slowly).
layout(location = 0) in vec3 v_world_pos;
layout(location = 0) out vec4 f_color;

layout(set = 1, binding = 0, std140) uniform PastelSky {
    vec3 zenith_color; float zenith_power;
    vec3 horizon_color; float haze_width;
    vec3 ground_color; float sun_radius;
    vec3 sun_direction; float sun_strength;
    vec3 glow_color; float glow_strength;
    vec3 sun_color; float glow_width;
    float time_seconds; float tint_strength; float sheen_strength; float tint_reach;
} sky;

const float TAU = 6.28318530718;

// Pastel neon hues round the wheel (a cosine palette): t in turns.
vec3 neon(float t) {
    return 0.62 + 0.38 * cos(TAU * (t + vec3(0.0, 0.33, 0.67)));
}

void main() {
    vec3 direction = normalize(v_world_pos);
    float altitude = direction.y;

    float up = pow(clamp(altitude, 0.0, 1.0), 1.0 / max(sky.zenith_power, 0.01));
    vec3 color = mix(sky.horizon_color, sky.zenith_color, up);
    float haze = 1.0 - smoothstep(0.0, max(sky.haze_width, 0.001), abs(altitude));
    color = mix(color, sky.horizon_color, haze * 0.6);

    vec3 sun = normalize(sky.sun_direction);
    float facing = dot(direction, sun);
    float t = sky.time_seconds;
    float above = smoothstep(-0.05, 0.08, altitude);

    // The sheen: hue bands by angle from the sun and by altitude, drifting.
    float sheen = sky.sheen_strength * above * (1.0 - 0.5 * up);
    color = mix(color, color * neon(facing * 1.3 + altitude * 0.8 + t * 0.006) * 1.25, sheen);

    // Discolourations round the sun: four soft lobes on a slowly turning
    // ring, each its own hue, in the sun's tangent plane.
    vec3 side = normalize(cross(sun, vec3(0.0, 1.0, 0.0)));
    vec3 lift = cross(side, sun);
    vec2 at = vec2(dot(direction, side), dot(direction, lift));
    float reach = max(sky.tint_reach, 0.05);
    vec3 tint = vec3(0.0);
    for (int i = 0; i < 4; i++) {
        float k = float(i);
        float angle = k * 1.7 + t * (0.010 + 0.004 * k);
        float radius = reach * (0.55 + 0.25 * sin(t * 0.013 + k * 2.1));
        vec2 centre = radius * vec2(cos(angle), sin(angle));
        vec2 d = (at - centre) / (reach * (0.45 + 0.1 * k));
        tint += neon(0.27 * k + t * 0.004) * exp(-dot(d, d));
    }
    // Only on the sun's side of the sky, fading out toward the horizon.
    color += tint * sky.tint_strength * smoothstep(0.0, 0.5, facing) * above;

    color = mix(color, sky.ground_color, smoothstep(0.0, -0.18, altitude));

    float width = max(sky.glow_width, 0.01);
    float lit = max(facing, 0.0);
    float glow = 0.35 * pow(lit, 6.0 / width) + 0.65 * pow(lit, 48.0 / width);
    color += sky.glow_color * glow * sky.glow_strength;
    float inner = cos(sky.sun_radius);
    float outer = cos(sky.sun_radius * 1.35);
    color = mix(color, sky.sun_color * sky.sun_strength, smoothstep(outer, inner, lit));

    f_color = vec4(color, 1.0);
}
