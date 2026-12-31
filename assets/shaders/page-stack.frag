#version 450
#extension GL_GOOGLE_include_directive : require
// The edges of a closed book's pages on a plain box: analytic bands of light
// grey down each side face (v runs along the book's thickness), so one box
// reads as many pages. Bands thinner than a pixel fade to their average.
layout(location=0) in vec3 v_world_pos;
layout(location=1) in vec3 v_normal;
layout(location=2) in vec2 v_uv;
layout(location=3) in vec4 v_color;
layout(location=0) out vec4 f_color;
layout(set=0,binding=0,std140) uniform CameraUBO {
    mat4 view; mat4 proj; mat3 camera2d; vec2 viewport; vec2 _pad0;
    vec3 ambient_light; uint renderer_flags;
} camera;
#include <mesh_surface_lights.glsl>
layout(set=1,binding=0,std140) uniform PageInputs {
    float pages; float band_strength;
} page;

// A band per page at this frequency, 0 to 1, or its average once a page is
// under about two pixels.
float bands(float coordinate) {
    float width=fwidth(coordinate);
    float wave=0.5-0.5*cos(6.2831853*coordinate);
    return mix(wave*wave,0.375,smoothstep(0.25,0.6,width));
}
void main() {
    vec3 N=normalize(v_normal);
    vec3 light_sum=max(camera.ambient_light,vec3(0));
    for(uint i=0u;i<light_count();i++) {
        Light light=g_lights.lights[i];
        vec3 L; float distance_to_light;
        if(!light_direction(light,v_world_pos,N,L,distance_to_light)) continue;
        float amount=max(light.pos_intensity.w,0.0)*light_attenuation(light,L,distance_to_light);
        light_sum+=max(light.color_distance.rgb,vec3(0))*amount*max(0.35+0.65*dot(N,L),0.0);
    }
    // A fine band per page, and a slower one so the stack is a little uneven.
    float along=v_uv.y*page.pages;
    float dark=0.7*bands(along)+0.3*bands(along*0.137);
    vec3 paper=v_color.rgb*(1.0-clamp(page.band_strength,0.0,1.0)*dark);
    f_color=vec4(paper*clamp(light_sum,vec3(0),vec3(1)),1.0);
}
