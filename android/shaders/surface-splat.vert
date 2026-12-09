#version 450
// MaterialBase.splat() on the mobile renderer: assets/shaders/splat-mesh.vert
// (see it for the shapes) on surface.vert's inputs, where the instance colour
// already carries opacity. Outputs keep the desktop splat locations:
// v_uv (location 2) is the position in the shape's plane in metres, and
// location 5 (flat vec4) is half width, half height, radius, near-eye fade.
layout(location = 0) in vec3 position;
layout(location = 5) in vec2 uv;
layout(location = 8) in vec3 normal;
layout(location = 1) in mat4 model;
layout(location = 6) in vec4 color;
layout(set = 0, binding = 0, std140) uniform Camera {
    mat4 view; mat4 proj; mat3 camera2d; vec2 viewport; vec2 pad;
    vec3 ambient; uint renderer_flags;
} camera;
layout(location = 0) out vec3 v_world_pos;
layout(location = 1) out vec3 v_normal;
layout(location = 2) out vec2 v_uv;
layout(location = 3) out vec4 v_color;
layout(location = 4) flat out float v_emissive;
layout(location = 5) flat out vec4 v_shape;
layout(location = 6) flat out float v_roughness;

// Shapes thinner than this are points or lines.
const float FLAT = 1e-3;
// Halos fade out between these eye distances (metres).
const float NEAR_FADE_START = 0.15;
const float NEAR_FADE_END = 0.6;

void main() {
    vec3 center = model[3].xyz;
    float width = length(model[0].xyz);
    float height = length(model[1].xyz);
    float radius = length(model[2].xyz);
    // Camera position: the view matrix is [R | t], so the eye is -R^T t.
    vec3 eye = -transpose(mat3(camera.view)) * camera.view[3].xyz;
    vec3 to_eye = eye - center;

    vec3 axis_x;
    vec3 axis_y;
    if (width < FLAT && height < FLAT) {
        // Rows of the view rotation are the camera's right and up axes.
        axis_x = vec3(camera.view[0][0], camera.view[1][0], camera.view[2][0]);
        axis_y = vec3(camera.view[0][1], camera.view[1][1], camera.view[2][1]);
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
        ? 2.0 * position.xy * half_size
        : sign(position.xy) * half_size + 2.0 * position.xy * radius;
    vec3 world = center + axis_x * local.x + axis_y * local.y;

    vec3 normal = normalize(cross(axis_x, axis_y));
    if (dot(normal, to_eye) < 0.0) {
        normal = -normal;
    }

    v_world_pos = world;
    v_normal = normal;
    v_uv = local;
    v_color = color;
    v_emissive = 0.0;
    v_shape = vec4(half_size, radius,
        smoothstep(NEAR_FADE_START, NEAR_FADE_END, length(to_eye)));
    v_roughness = 0.0;
    gl_Position = camera.proj * camera.view * vec4(world, 1.0);
}
