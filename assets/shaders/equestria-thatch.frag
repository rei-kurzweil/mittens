#version 450
layout(location = 1) in vec3 v_normal;
layout(location = 2) in vec2 v_uv;
layout(location = 0) out vec4 f_color;
layout(set = 1, binding = 0, std140) uniform ThatchInputs {
    vec3 sun_direction;
    float repeats;
} roof;
layout(set = 1, binding = 1) uniform sampler2D base_tex;

void main() {
    // Repeat along the ridge. The downslope coordinate ends in loose straw.
    vec2 uv = vec2(v_uv.x * roof.repeats, mix(0.008, 0.992, v_uv.y));
    vec4 straw = texture(base_tex, uv);
    if (straw.a < 0.32) {
        discard;
    }
    float light = clamp(dot(normalize(v_normal), normalize(roof.sun_direction)), 0.0, 1.0);
    f_color = vec4(straw.rgb * mix(vec3(0.64, 0.61, 0.67), vec3(1.0), light), 1.0);
}
