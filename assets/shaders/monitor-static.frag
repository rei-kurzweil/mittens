#version 450

layout(location = 2) in vec2 v_uv;
layout(location = 0) out vec4 f_color;

layout(set = 1, binding = 0, std140) uniform StaticInputs {
    float time_seconds;
} inputs;

float noise(float x) {
    return fract(sin(x * 127.1) * 43758.5453);
}

float zigzag(float x, float seed) {
    float cell = floor(x);
    return mix(noise(cell + seed), noise(cell + 1.0 + seed), fract(x));
}

void main() {
    float t = inputs.time_seconds;
    float y = v_uv.y * 19.0;
    // Each boundary keeps its own shape. Neighbouring bands agree at the
    // boundary, so the jagged edges stay continuous as they drift.
    float row = floor(y);
    float x = v_uv.x * 29.0 + sin(t * 3.1 + row) * 0.8;
    float lower = (zigzag(x, row * 31.0) - 0.5) * 0.65;
    float upper = (zigzag(v_uv.x * 29.0 + sin(t * 3.1 + row + 1.0) * 0.8,
                          (row + 1.0) * 31.0) - 0.5) * 0.65;
    float warped = y - mix(lower, upper, fract(y));
    float wave = sin(3.14159265 * warped);
    float ramp = clamp(fwidth(wave) * 0.75, 0.14, 0.8);
    float level = mix(0.025, 0.93, smoothstep(-ramp, ramp, wave));
    f_color = vec4(vec3(level), 1.0);
}
