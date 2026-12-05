#version 450
// A pond on MaterialBase.wave_grid() reflecting a baked CubeCamera: the
// surface normal is the vertex stage's three swells plus a few ripples
// (analytic, shading only); the reflected view ray is box-projected onto the
// probe's surroundings and looked up in the cube once. Fresnel mixes the
// water's own colour with the reflection. No extra views, one texture read.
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

// wave_grid's vertex stage reads the first three fields.
layout(set=1,binding=0,std140) uniform PondInputs {
    float time_seconds;
    float big_height;          // swell amplitude (m)
    float big_length;          // swell wavelength (m)
    float ripple_height;       // ripple amplitude (m)
    float ripple_length;       // ripple wavelength (m)
    float reflection_strength; // 0: the water's own colour only
    float reflection_floor;    // reflectance looking straight down (Fresnel rises to 1 at grazing)
    vec3 water_color;          // looking straight down
    vec3 probe_position;       // where the CubeCamera baked from
    vec3 box_min;              // the surroundings, for box projection
    vec3 box_max;
} pond;

// The CubeCamera (the material's `cube` input).
layout(set=1,binding=2) uniform samplerCube environment;

// One directional wave's height slope (d/dx, d/dz) at p.
vec2 wave_slope(vec2 p, vec2 direction, float wavelength, float amplitude, float speed, float t) {
    float k = 6.2831853 / wavelength;
    vec2 d = normalize(direction);
    float phase = k * dot(d, p) - speed * k * t;
    return d * (amplitude * k * cos(phase));
}

// The cube direction for a ray from `position`: where the ray leaves the
// box, seen from the probe (a cube is exact only at its centre; this lines
// nearby walls up). The cube stores the world mirrored in z.
vec3 environment_direction(vec3 position, vec3 direction) {
    vec3 far_side = mix(pond.box_min, pond.box_max, step(0.0, direction));
    vec3 t = (far_side - position) / direction;
    float hit = min(min(t.x, t.y), t.z);
    vec3 d = position + direction * hit - pond.probe_position;
    return vec3(d.x, d.y, -d.z);
}

void main() {
    mat3 rotation = mat3(ubo.view);
    vec3 camera = -transpose(rotation) * ubo.view[3].xyz;
    vec3 V = normalize(camera - v_world_pos);

    vec2 p = v_world_pos.xz;
    float t = pond.time_seconds;
    // The vertex stage's swells (same directions and speeds), then ripples.
    float length_ = max(pond.big_length, 0.01);
    float big_speed = sqrt(9.81 * length_ / 6.2831853);
    float ripple_speed = sqrt(9.81 * pond.ripple_length / 6.2831853);
    vec2 slope = vec2(0.0);
    slope += wave_slope(p, vec2(1.0, 0.35), length_, pond.big_height, big_speed, t);
    slope += wave_slope(p, vec2(-0.45, 1.0), length_ * 0.71, pond.big_height * 0.6, big_speed * 0.84, t);
    slope += wave_slope(p, vec2(0.8, -0.6), length_ * 1.37, pond.big_height * 0.8, big_speed * 1.17, t);
    slope += wave_slope(p, vec2(0.6, 0.8), pond.ripple_length, pond.ripple_height, ripple_speed, t);
    slope += wave_slope(p, vec2(-0.9, 0.3), pond.ripple_length * 0.63, pond.ripple_height * 0.7, ripple_speed * 0.8, t);
    vec3 N = normalize(vec3(-slope.x, 1.0, -slope.y));

    vec3 R = reflect(-V, N);
    // Seen from above, the ray goes up; keep it there at grazing angles
    // (the probe skips its downward face).
    R.y = max(R.y, 0.02);
    vec3 reflection = texture(environment, environment_direction(v_world_pos, normalize(R))).rgb;

    float cos_view = clamp(dot(N, V), 0.0, 1.0);
    float floor_ = clamp(pond.reflection_floor, 0.0, 1.0);
    float fresnel = floor_ + (1.0 - floor_) * pow(1.0 - cos_view, 5.0);
    vec3 color = mix(pond.water_color, reflection, fresnel * pond.reflection_strength);
    f_color = vec4(color * v_color.rgb, 1.0);
}
