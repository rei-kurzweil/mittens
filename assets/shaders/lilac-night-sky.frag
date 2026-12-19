#version 450
// Unlit night sky, all analytic (no textures). A deep navy zenith over a
// horizon that is blue on the moon's side and lilac opposite it, with a
// soft lilac haze hugging the horizon all round. A kawaii crescent moon
// (a disc with an offset disc taken out, turned by moon_rotation) sits in a
// pale blue halo. Stars are separate (kawaii_stars_glow.mms), so they can
// glow and twinkle. Background removes camera translation.
layout(location = 0) in vec3 v_world_pos;
layout(location = 0) out vec4 f_color;
layout(set = 1, binding = 0, std140) uniform LilacNightSky {
    vec3 zenith_color; float zenith_point;
    vec3 upper_color; float upper_point;
    vec3 moon_side_color; float side_power;
    vec3 far_side_color; float haze_strength;
    vec3 haze_color; float below_point;
    vec3 below_color; float moon_radius;
    vec3 moon_direction; float moon_rotation;
    vec3 moon_color; float moon_strength;
    vec3 glow_color; float glow_strength;
} sky;

void main() {
    vec3 direction = normalize(v_world_pos);
    vec3 moon = length(sky.moon_direction) > 0.0001 ? normalize(sky.moon_direction) : vec3(-0.9, 0.4, 0.0);
    float altitude = direction.y;

    // How far round the sky this direction is toward the moon (1 = its azimuth).
    vec2 flat_direction = direction.xz / max(length(direction.xz), 0.0001);
    vec2 flat_moon = moon.xz / max(length(moon.xz), 0.0001);
    // Clamped: opposite the moon, rounding can take this just below 0, and
    // pow() of a negative is NaN on NVIDIA (a black line up the sky).
    float toward = clamp(dot(flat_direction, flat_moon) * 0.5 + 0.5, 0.0, 1.0);
    float moon_side = pow(toward, max(sky.side_power, 0.01));

    vec3 horizon = mix(sky.far_side_color, sky.moon_side_color, moon_side);
    vec3 color = mix(horizon, sky.upper_color,
        smoothstep(0.0, max(sky.upper_point, 0.001), altitude));
    color = mix(color, sky.zenith_color,
        smoothstep(sky.upper_point, max(sky.zenith_point, sky.upper_point + 0.001), altitude));
    color = mix(color, sky.below_color,
        smoothstep(0.0, min(sky.below_point, -0.001), altitude));

    // Lilac haze in a band either side of the horizon, a little stronger
    // away from the moon.
    float haze = exp(-abs(altitude) * 9.0) * mix(1.0, 0.55, moon_side);
    color = mix(color, sky.haze_color, clamp(haze * sky.haze_strength, 0.0, 1.0));

    // The moon's halo: a wide pale wash and a tighter ring of light.
    float facing = max(dot(direction, moon), 0.0);
    float glow = 0.35 * pow(facing, 24.0) + 0.65 * pow(facing, 400.0);
    color += sky.glow_color * glow * sky.glow_strength;

    // The crescent, in the moon's own frame: x right and y up as seen.
    vec3 up = abs(moon.y) > 0.99 ? vec3(1.0, 0.0, 0.0) : vec3(0.0, 1.0, 0.0);
    vec3 right = normalize(cross(up, -moon));
    vec3 moon_up = cross(-moon, right);
    vec2 p = vec2(dot(direction, right), dot(direction, moon_up)) / max(sky.moon_radius, 0.0001);
    float behind = step(0.0, dot(direction, moon));
    float c = cos(sky.moon_rotation);
    float s = sin(sky.moon_rotation);
    vec2 bite = vec2(c * 0.55 - s * 0.25, s * 0.55 + c * 0.25);
    float edge = 0.06;
    float disc = 1.0 - smoothstep(1.0 - edge, 1.0 + edge, length(p));
    float hole = 1.0 - smoothstep(0.92 - edge, 0.92 + edge, length(p - bite));
    float crescent = clamp(disc - hole, 0.0, 1.0) * behind;
    color = mix(color, sky.moon_color * sky.moon_strength, crescent);

    f_color = vec4(color, 1.0);
}
