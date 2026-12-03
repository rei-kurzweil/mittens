#version 450
// Open ocean without a reflection capture: the surface normal comes from an
// analytic sum of directional waves, big swells and small ripples, and the
// reflected view ray looks up an analytic sky (horizon to zenith), a broad
// glow round the sun and a sharp sun glint. The waves bend the reflected ray,
// so they break the glint into a sparkling path toward the sun and ripple
// the horizon glow. Fresnel mixes the water's own colour with that; distance
// fades it into the horizon. Cheap enough for a headset: seven waves, no
// textures.
layout(location=0) in vec3 v_world_pos;
layout(location=1) in vec3 v_normal;
layout(location=2) in vec2 v_uv;
layout(location=3) in vec4 v_color;
layout(location=0) out vec4 f_color;
layout(set = 0, binding = 0) uniform CameraUBO {
    mat4 view;
    mat4 proj;
    mat3 camera2d;
    vec2 viewport;
    vec2 _pad0;
    vec3 ambient_light;
    uint renderer_flags;
} ubo;

layout(set=1,binding=0,std140) uniform OceanInputs {
    float time_seconds;
    float big_height;      // swell amplitude (m)
    float big_length;      // swell wavelength (m)
    float small_height;    // ripple amplitude (m)
    float small_length;    // ripple wavelength (m)
    float small_fade;      // ripples fade out over this distance (m)
    float glint_sharpness; // sun glint exponent (high: tight sparkles)
    float glint_strength;
    float glow_strength;   // the broad glow round the sun in the reflection
    float fog_distance;    // distance over which the water fades to the horizon
    vec3 sun_direction;    // toward the sun
    vec3 sun_color;
    vec3 horizon_color;
    vec3 zenith_color;
    vec3 water_color;      // the water's own colour, looking straight down
} ocean;

// One directional wave's height slope (d/dx, d/dz) at p.
vec2 wave_slope(vec2 p, vec2 direction, float wavelength, float amplitude, float speed, float t) {
    float k = 6.2831853 / wavelength;
    vec2 d = normalize(direction);
    float phase = k * dot(d, p) - speed * k * t;
    return d * (amplitude * k * cos(phase));
}

void main() {
    // The camera's world position from the view matrix (rotation | translation).
    mat3 rotation = mat3(ubo.view);
    vec3 camera = -transpose(rotation) * ubo.view[3].xyz;
    vec3 to_eye = camera - v_world_pos;
    float distance_to_eye = length(to_eye);
    vec3 V = to_eye / max(distance_to_eye, 0.0001);

    vec2 p = v_world_pos.xz;
    float t = ocean.time_seconds;
    // Deep water waves travel at sqrt(g / k): longer ones faster.
    float big_speed = sqrt(9.81 * ocean.big_length / 6.2831853);
    float small_speed = sqrt(9.81 * ocean.small_length / 6.2831853);
    vec2 slope = vec2(0.0);
    slope += wave_slope(p, vec2(1.0, 0.35), ocean.big_length, ocean.big_height, big_speed, t);
    slope += wave_slope(p, vec2(-0.45, 1.0), ocean.big_length * 0.71, ocean.big_height * 0.6, big_speed * 0.84, t);
    slope += wave_slope(p, vec2(0.8, -0.6), ocean.big_length * 1.37, ocean.big_height * 0.8, big_speed * 1.17, t);
    // Ripples, faded with distance (they'd only alias out there).
    float near = exp(-distance_to_eye / max(ocean.small_fade, 0.001));
    vec2 ripples = vec2(0.0);
    ripples += wave_slope(p, vec2(0.6, 0.8), ocean.small_length, ocean.small_height, small_speed, t);
    ripples += wave_slope(p, vec2(-0.9, 0.3), ocean.small_length * 0.63, ocean.small_height * 0.7, small_speed * 0.8, t);
    ripples += wave_slope(p, vec2(0.2, -1.0), ocean.small_length * 1.41, ocean.small_height * 0.9, small_speed * 1.2, t);
    ripples += wave_slope(p, vec2(-0.3, -0.7), ocean.small_length * 0.37, ocean.small_height * 0.4, small_speed * 0.6, t);
    slope += ripples * near;
    vec3 N = normalize(vec3(-slope.x, 1.0, -slope.y));

    // The sky the reflected ray sees: horizon to zenith, a broad glow round
    // the sun, and the sun's glint.
    vec3 R = reflect(-V, N);
    vec3 sun = normalize(ocean.sun_direction);
    float up = clamp(R.y, 0.0, 1.0);
    vec3 sky = mix(ocean.horizon_color, ocean.zenith_color, sqrt(up));
    float facing_sun = max(dot(R, sun), 0.0);
    sky += ocean.sun_color * ocean.glow_strength * pow(facing_sun, 8.0);
    vec3 glint = ocean.sun_color * ocean.glint_strength * pow(facing_sun, ocean.glint_sharpness);

    // Fresnel: water's own colour looking down, the sky at grazing angles.
    float cos_view = clamp(dot(N, V), 0.0, 1.0);
    float fresnel = 0.02 + 0.98 * pow(1.0 - cos_view, 5.0);
    // The water's own colour, a little brighter with the sun higher.
    vec3 body = ocean.water_color * (0.75 + 0.35 * clamp(sun.y, 0.0, 1.0));
    vec3 color = mix(body, sky, fresnel) + glint;

    // Far water fades into the horizon.
    float fog = 1.0 - exp(-distance_to_eye / max(ocean.fog_distance, 0.001));
    color = mix(color, ocean.horizon_color, fog * 0.85);
    f_color = vec4(color * v_color.rgb, 1.0);
}
