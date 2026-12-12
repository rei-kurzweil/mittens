#version 450
layout(location = 2) in vec2 v_uv;
layout(location = 3) in vec4 v_color;
layout(location = 0) out vec4 f_color;

layout(set = 1, binding = 0, std140) uniform Cloud {
    vec3 tint;
    float falloff;
} cloud;

void main() {
    vec2 p = 2.0 * v_uv - 1.0;
    float r2 = dot(p, p);
    if (r2 >= 1.0) discard;
    float alpha = v_color.a * exp2(-cloud.falloff * r2) * (1.0 - smoothstep(0.67, 1.0, r2));
    vec3 shading = mix(vec3(0.89, 0.91, 0.96), vec3(1.0), smoothstep(-0.65, 0.64, p.y));
    f_color = vec4(cloud.tint * v_color.rgb * shading, alpha);
}
