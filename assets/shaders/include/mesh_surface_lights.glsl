// MeshSurfaceV1 lights: the engine's light buffer (set 0, binding 1) and
// how a surface point sees each light. Include it with
//
//   #extension GL_GOOGLE_include_directive : require
//   #include <mesh_surface_lights.glsl>
//
// The block's layout is checked against the engine's when a custom material
// compiles (custom_material.rs, validate_engine_block) and packed by
// src/engine/graphics/light_data.rs: 64 lights of four vec4s each.
//   pos_intensity     xyz: position (directional: the direction toward the
//                     light), w: intensity
//   color_distance    rgb: linear colour, w: range (0: inverse square)
//   direction_angle   xyz: a spot's axis; a tube's half segment (it runs
//                     from pos - xyz to pos + xyz), w: cos of a spot's
//                     outer half-angle
//   meta              x: type, y: cos of a spot's inner angle (float bits),
//                     z and w unused
#ifndef MESH_SURFACE_LIGHTS_GLSL
#define MESH_SURFACE_LIGHTS_GLSL

const uint LIGHT_TYPE_POINT = 1u;
const uint LIGHT_TYPE_DIRECTIONAL = 2u;
const uint LIGHT_TYPE_SPOT = 3u;
const uint LIGHT_TYPE_TUBE = 4u;

struct Light { vec4 pos_intensity; vec4 color_distance; vec4 direction_angle; uvec4 meta; };
layout(set=0,binding=1,std430) readonly buffer LightsSSBO {
    uint count; uint _pad0; uint _pad1; uint _pad2; Light lights[64];
} g_lights;

uint light_count() { return min(g_lights.count, 64u); }

// The point a light shines from, seen from world_pos: its position, or
// for a tube the nearest point on its segment (the "representative point",
// so a tube lights evenly along its length and falls off like a point
// light away from it).
vec3 light_position(Light light, vec3 world_pos) {
    vec3 p = light.pos_intensity.xyz;
    if (light.meta.x != LIGHT_TYPE_TUBE) return p;
    vec3 h = light.direction_angle.xyz;
    float hh = dot(h, h);
    if (hh <= 1e-8) return p;
    return p + h * clamp(dot(world_pos - p, h) / hh, -1.0, 1.0);
}

// The unit direction from world_pos toward the light, and how far it is
// (for a directional light, the length of its stored direction). False
// when the point is on the light (skip it).
bool light_direction(Light light, vec3 world_pos, out vec3 L, out float distance_to_light) {
    vec3 delta = light.meta.x == LIGHT_TYPE_DIRECTIONAL
        ? light.pos_intensity.xyz
        : light_position(light, world_pos) - world_pos;
    distance_to_light = length(delta);
    L = distance_to_light > 0.00001 ? delta / distance_to_light : vec3(0.0, 1.0, 0.0);
    return distance_to_light > 0.00001;
}

// How far the light reaches: 1 - distance / range, clamped (1 for a
// directional light or one without a range).
float light_range_fade(Light light, float distance_to_light) {
    float range = light.color_distance.w;
    if (light.meta.x == LIGHT_TYPE_DIRECTIONAL || range <= 0.001) return 1.0;
    return clamp(1.0 - distance_to_light / range, 0.0, 1.0);
}

// A spot's cone, soft between its inner and outer angles (1 for others).
float light_cone(Light light, vec3 L) {
    if (light.meta.x != LIGHT_TYPE_SPOT) return 1.0;
    float outer = light.direction_angle.w;
    float inner = uintBitsToFloat(light.meta.y);
    return smoothstep(outer, max(inner, outer + 0.00001), dot(-L, normalize(light.direction_angle.xyz)));
}

// The anime family's falloff: the range fade squared, or inverse square
// without a range; times a spot's cone. 1 for a directional light.
float light_attenuation(Light light, vec3 L, float distance_to_light) {
    if (light.meta.x == LIGHT_TYPE_DIRECTIONAL) return 1.0;
    float range = light.color_distance.w;
    float fade = light_range_fade(light, distance_to_light);
    float falloff = range > 0.001 ? fade * fade : 1.0 / (1.0 + distance_to_light * distance_to_light);
    return falloff * light_cone(light, L);
}

#endif
