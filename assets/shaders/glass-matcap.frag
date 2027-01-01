#version 450
// Cartoon glass: a matcap (scripts/generate_glass_matcap.py) sampled by the
// reflected view direction, sphere-map style, so a flat pane shows soft
// diagonal streaks that slide across it as the viewer moves. No scene
// reflection: just the matcap's few shades. Tinted by the vertex colour;
// alpha is the colour's alpha times opacity.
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

layout(set=1,binding=1) uniform sampler2D matcap;
layout(set=1,binding=0,std140) uniform GlassInputs {float brightness; float opacity;} glass;
void main() {
    // One-sided: the see-through pass draws back faces too.
    if (!gl_FrontFacing) discard;
    vec3 normal = normalize(mat3(ubo.view) * normalize(v_normal));
    vec3 view_dir = normalize((ubo.view * vec4(v_world_pos, 1.0)).xyz);
    vec3 r = reflect(view_dir, normal);
    float m = 2.0 * sqrt(r.x * r.x + r.y * r.y + (r.z + 1.0) * (r.z + 1.0));
    vec2 uv = clamp(vec2(r.x / m + 0.5, 0.5 - r.y / m), vec2(0.001), vec2(0.999));
    vec3 shade = texture(matcap, uv).rgb;
    f_color = vec4(shade * glass.brightness * v_color.rgb, v_color.a * glass.opacity);
}
