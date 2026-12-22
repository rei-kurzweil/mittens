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
//                     z: a tube's lamps per metre (float bits; 0: an even
//                     tube), w: their phase in cycles (float bits)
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

// A lamp string (a tube with lamps per metre in meta.z): the lamp nearest
// world_pos, lit as a point light. Lamps sit where metres from the
// segment's -h end * frequency + phase is whole, inside the segment. With
// the light's range at most half the spacing no surface is in reach of two
// lamps, so the nearest one is exact: a row of point lights for the price
// of one. A longer range drops the further lamp where two overlap.
vec3 light_string_lamp(Light light, vec3 world_pos, float frequency) {
    vec3 h = light.direction_angle.xyz;
    float half_length = length(h);
    if (half_length <= 1e-4) return light.pos_intensity.xyz;
    vec3 axis = h / half_length;
    vec3 start = light.pos_intensity.xyz - h;
    float phase = uintBitsToFloat(light.meta.w);
    float first = ceil(phase);
    float last = max(first, floor(2.0 * half_length * frequency + phase));
    float lamp = clamp(round(dot(world_pos - start, axis) * frequency + phase), first, last);
    return start + axis * ((lamp - phase) / frequency);
}

// The point a light shines from, seen from world_pos: its position, or
// for a tube the nearest point on its segment (the "representative point",
// so a tube lights evenly along its length and falls off like a point
// light away from it).
vec3 light_position(Light light, vec3 world_pos) {
    vec3 p = light.pos_intensity.xyz;
    if (light.meta.x != LIGHT_TYPE_TUBE) return p;
    float frequency = uintBitsToFloat(light.meta.z);
    if (frequency > 0.0) return light_string_lamp(light, world_pos, frequency);
    vec3 h = light.direction_angle.xyz;
    float hh = dot(h, h);
    if (hh <= 1e-8) return p;
    return p + h * clamp(dot(world_pos - p, h) / hh, -1.0, 1.0);
}

// A tube as a surface facing N sees it: the nearest point on the part of
// the segment at least TUBE_FRONT in front of the surface. The plain
// nearest point lies in the plane of a surface facing along the tube
// (within its length), lighting it edge-on: N.L comes out as float noise
// around 0 and the facing test flickers. A surface entirely behind the
// tube gets the plain nearest point (and stays unlit).
const float TUBE_FRONT = 0.02;
vec3 light_position(Light light, vec3 world_pos, vec3 N) {
    vec3 p = light.pos_intensity.xyz;
    if (light.meta.x != LIGHT_TYPE_TUBE) return p;
    // A lamp string's lamps are points: nothing to keep in front.
    float frequency = uintBitsToFloat(light.meta.z);
    if (frequency > 0.0) return light_string_lamp(light, world_pos, frequency);
    vec3 h = light.direction_angle.xyz;
    float hh = dot(h, h);
    if (hh <= 1e-8) return p;
    // Height above the surface's plane at the middle, and per unit t
    // along the segment p + h * t, t in [-1, 1].
    float above = dot(N, p - world_pos);
    float rate = dot(N, h);
    float lo = -1.0;
    float hi = 1.0;
    if (abs(rate) > 1e-6) {
        float t = (TUBE_FRONT - above) / rate;
        if (rate > 0.0) lo = max(lo, t); else hi = min(hi, t);
    } else if (above < TUBE_FRONT) {
        lo = 2.0;
    }
    float nearest = dot(world_pos - p, h) / hh;
    if (lo > hi) return p + h * clamp(nearest, -1.0, 1.0);
    return p + h * clamp(nearest, lo, hi);
}

// light_direction for a surface facing N: tubes light it from the part in
// front of it (see light_position above). Prefer this one in lit shaders.
bool light_direction(Light light, vec3 world_pos, vec3 N, out vec3 L, out float distance_to_light) {
    vec3 delta = light.meta.x == LIGHT_TYPE_DIRECTIONAL
        ? light.pos_intensity.xyz
        : light_position(light, world_pos, N) - world_pos;
    distance_to_light = length(delta);
    L = distance_to_light > 0.00001 ? delta / distance_to_light : vec3(0.0, 1.0, 0.0);
    return distance_to_light > 0.00001;
}

// The direction a specular highlight reflects from: for a tube, toward the
// point on it nearest the reflected view ray R (Karis 2013), so its
// highlight is a streak along the tube rather than a spot that slides
// along a shiny wall like a point light's; for other lights, the diffuse L.
vec3 light_specular_direction(Light light, vec3 world_pos, vec3 R, vec3 L) {
    if (light.meta.x != LIGHT_TYPE_TUBE || uintBitsToFloat(light.meta.z) > 0.0) return L;
    vec3 h = light.direction_angle.xyz;
    vec3 start = light.pos_intensity.xyz - h;
    vec3 along = 2.0 * h;
    vec3 to_start = start - world_pos;
    float r_along = dot(R, along);
    float denominator = dot(along, along) - r_along * r_along;
    float t = denominator > 1e-6
        ? (dot(R, to_start) * r_along - dot(to_start, along)) / denominator
        : 0.5;
    vec3 delta = start + along * clamp(t, 0.0, 1.0) - world_pos;
    float distance_to_point = length(delta);
    return distance_to_point > 0.00001 ? delta / distance_to_point : L;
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
