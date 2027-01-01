#version 450
#extension GL_GOOGLE_include_directive : require
// Chain-link fence from a texture (scripts/generate_chain_link_texture.py),
// repeated `tiles` times each way over the panel. The wires are round, so
// each has a lit side whichever way the light comes: no normals. Further off
// the mip levels thin to an even grey haze instead of shimmering.
layout(location=0) in vec3 v_world_pos;
layout(location=2) in vec2 v_uv;
layout(location=3) in vec4 v_color;
layout(location=0) out vec4 f_color;
layout(set=0,binding=0,std140) uniform CameraUBO {
    mat4 view; mat4 proj; mat3 camera2d; vec2 viewport; vec2 _pad0;
    vec3 ambient_light; uint renderer_flags;
} camera;
#include <mesh_surface_lights.glsl>
layout(set=1,binding=0,std140) uniform ChainLinkInputs { float tiles; float lit_share; } fence;
layout(set=1,binding=1) uniform sampler2D base_tex;
void main() {
    vec4 wire=texture(base_tex,v_uv*fence.tiles);
    if(wire.a<=0.004) discard;
    vec3 illumination=max(camera.ambient_light,vec3(0));
    for(uint i=0u;i<light_count();i++) {
        Light light=g_lights.lights[i];
        vec3 L; float distance_to_light;
        if(!light_direction(light,v_world_pos,L,distance_to_light)) continue;
        float amount=max(light.pos_intensity.w,0.0)*light_attenuation(light,L,distance_to_light);
        illumination+=max(light.color_distance.rgb,vec3(0))*amount*fence.lit_share;
    }
    f_color=vec4(wire.rgb*v_color.rgb*clamp(illumination,vec3(0),vec3(1)),wire.a);
}
