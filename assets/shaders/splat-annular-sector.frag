#version 450

layout(location = 2) in vec2 v_uv;
layout(location = 3) in vec4 v_color;
layout(location = 5) flat in vec4 v_shape;
layout(location = 0) out vec4 f_color;

layout(set = 1, binding = 0, std140) uniform SectorInputs {
    float inner_ratio;
    float half_sweep;
} sector;

void main() {
    if (v_color.a <= 0.0) discard;

    // Measure in wheel units so a uniform scale on the MMS root keeps the
    // halo aligned. The rotating quad centers the sector on local +X.
    vec2 p = v_uv / v_shape.xy;
    p.y = abs(p.y);
    float outer_radius = 1.0;
    float inner_radius = sector.inner_ratio;
    float radius = length(p);
    vec2 end_ray = vec2(cos(sector.half_sweep), sin(sector.half_sweep));
    float distance_to_sector;
    if (end_ray.x * p.y <= end_ray.y * p.x) {
        distance_to_sector = max(max(inner_radius - radius, radius - outer_radius), 0.0);
    } else {
        float closest_radius = clamp(dot(p, end_ray), inner_radius, outer_radius);
        distance_to_sector = length(p - closest_radius * end_ray);
    }
    float t = distance_to_sector / (v_shape.z / v_shape.x);
    if (t >= 1.0) discard;
    float k = 1.0 - t * t;
    f_color = vec4(v_color.rgb * (v_color.a * k * k * k * v_shape.w), 0.0);
}
