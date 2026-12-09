#version 450
// MaterialBase.splat(): an additive glow halo around a shape in local XY,
// drawn on R.octagon (or the built-in quad, R.square, which also covers the
// unused corners). The model's columns carry the shape:
//   X scale = width along local X, Y scale = height along local Y,
//   Z scale = glow radius (local Z is otherwise unused).
// Width and height both ~0: a point, turned square to each view.
// Height ~0 only: a line along local X, turned about it to face each view.
// Otherwise: a rectangle fixed in its local XY plane, or, with a radius ~0,
// an ellipse filling that rectangle (a large soft splat; the fragment fades
// it from the centre to the rim).
// The mesh is expanded by the radius so its bounds fit the halo.
//
// Same vertex/instance inputs as toon-mesh.vert. Outputs keep its locations,
// with the splat meaning of two of them:
//   location 2 (v_uv): position in the shape's plane, in metres from its centre
//                      (x along the shape, y across it);
//   location 5 (flat vec4): half width, half height, radius, near-eye fade.
// The halo's colour is the instance colour times its alpha and opacity.

layout(location = 0) in vec3 in_pos;
layout(location = 5) in vec2 in_uv;
layout(location = 8) in vec3 in_normal;

// Per-instance model matrix.
layout(location = 1) in vec4 i_model_c0;
layout(location = 2) in vec4 i_model_c1;
layout(location = 3) in vec4 i_model_c2;
layout(location = 4) in vec4 i_model_c3;
layout(location = 6) in vec4 i_color;
layout(location = 7) in float i_emissive;
layout(location = 9) in float i_opacity;
layout(location = 12) in vec4 i_transmission;
layout(location = 13) in float i_transmission_roughness;

// Set 0: global camera, one per rendered view (each XR eye faces its own).
layout(set = 0, binding = 0) uniform CameraUBO {
    mat4 view;
    mat4 proj;
    mat3 camera2d;
    vec2 viewport;
    vec2 _pad0;
    vec3 ambient_light;
    uint renderer_flags;
} ubo;

layout(location = 0) out vec3 v_world_pos;
layout(location = 1) out vec3 v_normal;
layout(location = 2) out vec2 v_uv;
layout(location = 3) out vec4 v_color;
layout(location = 4) flat out float v_emissive;
layout(location = 5) flat out vec4 v_shape;
layout(location = 6) flat out float v_transmission_roughness;

// Shapes thinner than this are points or lines.
const float FLAT = 1e-3;
// Halos fade out between these eye distances (metres).
const float NEAR_FADE_START = 0.15;
const float NEAR_FADE_END = 0.6;

void main() {
    mat4 model = mat4(i_model_c0, i_model_c1, i_model_c2, i_model_c3);
    vec3 center = model[3].xyz;
    float width = length(model[0].xyz);
    float height = length(model[1].xyz);
    float radius = length(model[2].xyz);
    // Camera position: the view matrix is [R | t], so the eye is -R^T t.
    vec3 eye = -transpose(mat3(ubo.view)) * ubo.view[3].xyz;
    vec3 to_eye = eye - center;

    vec3 axis_x;
    vec3 axis_y;
    if (width < FLAT && height < FLAT) {
        // Rows of the view rotation are the camera's right and up axes.
        axis_x = vec3(ubo.view[0][0], ubo.view[1][0], ubo.view[2][0]);
        axis_y = vec3(ubo.view[0][1], ubo.view[1][1], ubo.view[2][1]);
        width = 0.0;
        height = 0.0;
    } else if (height < FLAT) {
        axis_x = model[0].xyz / width;
        vec3 side = cross(axis_x, to_eye);
        float side_length = length(side);
        // Looking straight down the line there is no facing side; keep local Y.
        axis_y = side_length > 1e-6 ? side / side_length : normalize(model[1].xyz);
        height = 0.0;
    } else {
        axis_x = model[0].xyz / width;
        axis_y = model[1].xyz / height;
    }

    vec2 half_size = 0.5 * vec2(width, height);
    // Mesh XY spans +-0.5. Each quadrant moves out by the half size and
    // scales by the radius, so R.square's corners land at +-(half_size +
    // radius) and R.octagon wraps the rounded shape with its corners cut.
    // A radius ~0 ellipse scales by the half size instead.
    vec2 local = radius < FLAT
        ? 2.0 * in_pos.xy * half_size
        : sign(in_pos.xy) * half_size + 2.0 * in_pos.xy * radius;
    vec3 world = center + axis_x * local.x + axis_y * local.y;

    vec3 normal = normalize(cross(axis_x, axis_y));
    if (dot(normal, to_eye) < 0.0) {
        normal = -normal;
    }

    v_world_pos = world;
    v_normal = normal;
    v_uv = local;
    v_color = i_color;
    v_color.a *= i_opacity;
    v_emissive = i_emissive;
    v_shape = vec4(half_size, radius,
        smoothstep(NEAR_FADE_START, NEAR_FADE_END, length(to_eye)));
    v_transmission_roughness = i_transmission_roughness;
    gl_Position = ubo.proj * ubo.view * vec4(world, 1.0);
}
