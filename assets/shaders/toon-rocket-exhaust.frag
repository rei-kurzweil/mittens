#version 450
layout(location = 0) in vec3 v_world_pos;
layout(location = 1) in vec3 v_normal;
layout(location = 2) in vec2 v_uv;
layout(location = 3) in vec4 v_color;
layout(location = 0) out vec4 f_color;
layout(set = 0, binding = 0, std140) uniform CameraUBO {
    mat4 view; mat4 proj; mat3 camera2d; vec2 viewport; vec2 _pad0;
    vec3 ambient_light; uint renderer_flags;
} camera;
layout(set = 1, binding = 0, std140) uniform RocketExhaustInputs {
    vec3 launch_origin;
    vec3 flight_direction;
    vec3 light_color;
    vec3 shadow_color;
    float wave_frequency;
    float wave_amplitude;
    float trail_length;
    float trail_radius;
    float tail_width_scale;
    float flame_length;
    float drift;
} exhaust;

// How far out of the launcher this point is, for hiding smoke still behind
// it. A drifting rocket's smoke grows from the nozzle instead (rocket.mms).
float launched(float along) {
    return exhaust.drift > 0.5 ? 1.0 : smoothstep(0.0, 0.12, along);
}

// The point's offset from the capsule's axis, from its normal: a rocket that
// drifts isn't on its launch line. The normal's part along the axis is undone
// for the capsule's widening (tail_width_scale).
vec3 radial_from_normal(vec3 axis) {
    vec3 n = normalize(v_normal);
    float lengthwise = dot(n, axis);
    vec3 out_axis = n - lengthwise * axis;
    float across = length(out_axis);
    if (across < 0.0001) return vec3(0.0);
    float widened = across * exhaust.tail_width_scale;
    float ring = widened / sqrt(widened * widened + lengthwise * lengthwise);
    return out_axis / across * ring * exhaust.trail_radius * exhaust.tail_width_scale;
}

vec3 plume_color(float t, float shade) {
    vec3 smoke = mix(exhaust.shadow_color, exhaust.light_color, shade);
    if (exhaust.flame_length <= 0.0) return smoke;
    float distance = t * exhaust.trail_length;
    float heat = clamp(distance / exhaust.flame_length, 0.0, 1.0);
    vec3 flame = mix(vec3(1.0, 0.88, 0.36), vec3(1.0, 0.32, 0.06), heat);
    flame *= mix(0.7, 1.0, shade);
    return mix(flame, smoke, smoothstep(0.55, 1.0, heat));
}

// Scale the original ribbon profile with the capsule's radius.
vec4 ribbon_smoke(vec3 projected, vec3 center, vec3 axis, vec3 side) {
    float t = 0.5 - dot(projected - center, axis) / exhaust.trail_length;
    float along = dot(projected - exhaust.launch_origin, axis);
    if (t < 0.0 || t > 1.0 || (along <= 0.0 && exhaust.drift <= 0.5)) return vec4(exhaust.shadow_color, 0.0);

    float expansion = smoothstep(0.0, 0.5, t * exhaust.trail_length);
    float phase = along * exhaust.wave_frequency;
    float primary = sin(phase);
    float secondary = sin(phase * 2.3 + 1.7);
    float sway = expansion * exhaust.wave_amplitude * (primary + 0.4 * secondary);
    float half_width = mix(0.021, 0.22, expansion);
    half_width *= 1.0 + expansion * (0.13 * primary - 0.09 * secondary);
    half_width *= mix(1.0, exhaust.tail_width_scale, smoothstep(0.0, 1.0, t));
    float ribbon_width = 2.4 * exhaust.trail_radius;
    float across = (dot(projected - center, side) / ribbon_width - sway) / half_width;
    float outer = 1.0 - smoothstep(0.86, 1.0, abs(across));
    float middle = 1.0 - smoothstep(0.63, 0.73, abs(across + 0.12 * expansion * secondary));
    float core = 1.0 - smoothstep(0.27, 0.37, abs(across - 0.10 * expansion * primary));
    vec3 color = plume_color(t, 0.5 * (middle + core));
    float alpha = outer * (1.0 - smoothstep(0.2, 1.0, t)) * launched(along);
    return vec4(color, alpha);
}

vec4 cap_smoke(vec3 radial, vec3 to_eye, float t, float along) {
    float width_scale = mix(1.0, exhaust.tail_width_scale, smoothstep(0.0, 1.0, t));
    float radius = length(radial) / (exhaust.trail_radius * width_scale);
    float facing = dot(normalize(v_normal), normalize(to_eye));
    float edge = (1.0 - smoothstep(0.60, 1.0, radius)) * smoothstep(0.0, 0.55, facing);
    float shade = 1.0 - smoothstep(0.15, 0.8, radius);
    vec3 color = plume_color(t, shade);
    float alpha = edge * mix(0.8, 0.40, t) * launched(along);
    if (exhaust.flame_length > 0.0) alpha *= 1.0 - smoothstep(0.2, 1.0, t);
    return vec4(color, alpha);
}

void main() {
    if (!gl_FrontFacing) discard;
    vec3 axis = normalize(exhaust.flight_direction);
    vec3 offset = v_world_pos - exhaust.launch_origin;
    float along = dot(offset, axis);
    vec3 radial = exhaust.drift > 0.5 ? radial_from_normal(axis) : offset - along * axis;
    // Capsule V is linear along the axis. It locates the mesh center without
    // using the cylindrical U coordinate or the surface normal for the bands.
    float t = v_uv.y;
    vec3 center = v_world_pos - radial + (t - 0.5) * exhaust.trail_length * axis;
    vec3 eye = -transpose(mat3(camera.view)) * camera.view[3].xyz;
    vec3 to_eye = eye - v_world_pos;
    vec3 side = cross(axis, normalize(eye - center));
    float side_length = length(side);
    float ribbon_weight = smoothstep(0.08, 0.26, side_length);

    vec4 smoke = vec4(exhaust.shadow_color, 0.0);
    if (ribbon_weight > 0.0) {
        side /= side_length;
        vec3 plane_normal = cross(side, axis);
        float denom = dot(plane_normal, to_eye);
        if (abs(denom) > 0.0001) {
            // Find where this pixel's ray hits the old billboard. This keeps
            // both waves continuous in perspective, even at an oblique angle.
            vec3 projected = v_world_pos + to_eye * (dot(plane_normal, center - v_world_pos) / denom);
            smoke = ribbon_smoke(projected, center, axis, side);
        }
    }
    if (ribbon_weight < 1.0) {
        smoke = mix(cap_smoke(radial, to_eye, t, along), smoke, ribbon_weight);
    }
    smoke *= v_color;
    if (smoke.a < 0.001) discard;
    f_color = smoke;
}
