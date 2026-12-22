#version 450
#extension GL_GOOGLE_include_directive : require
// TTC seat velvet (assets/components/ttc/ttc_materials.mms): the anime
// surface's light ramp, a soft sheen at grazing angles (velvet's pile
// catches light edge-on), and wear in the middle of each face: a radial
// mask on the face's UV (centre 0.5, 0.5) that fades the colour toward a
// dusty pastel of itself (half way to white, a quarter desaturated: red
// velvet wears pink, never grey) where people sit and lean. No texture: the mask is
// computed, so a seat costs nothing extra to draw.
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
layout(set=1,binding=0,std140) uniform VelvetInputs {
    vec3 shade_color; float shade_strength;
    float shade_threshold; float lit_threshold;
    vec3 sheen_color; float sheen_strength; float sheen_power;
    // How worn the middle is (0 none, 1 the full pastel), and how far out the wear
    // reaches (in UV, from the centre).
    float wear_strength; float wear_radius;
} velvet;

void main() {
    vec3 N=normalize(v_normal);
    vec3 illumination=max(camera.ambient_light,vec3(0));
    float facing=0.0;
    for(uint i=0u;i<light_count();i++) {
        Light light=g_lights.lights[i];
        vec3 L; float distance_to_light;
        if(!light_direction(light,v_world_pos,N,L,distance_to_light)) continue;
        float attenuation=light_attenuation(light,L,distance_to_light);
        if(dot(N,L)>0.0) {
            float amount=max(light.pos_intensity.w,0.0)*attenuation;
            facing+=amount;
            illumination+=max(light.color_distance.rgb,vec3(0))*amount;
        }
    }
    vec3 base=v_color.rgb;
    float from_centre=length(v_uv-vec2(0.5))/max(velvet.wear_radius,0.001);
    float wear=clamp(velvet.wear_strength,0.0,1.0)*(1.0-smoothstep(0.0,1.0,from_centre));
    vec3 pale=mix(base,vec3(1),0.5);
    vec3 worn=mix(pale,vec3(dot(pale,vec3(0.299,0.587,0.114))),0.25);
    base=mix(base,worn,wear);
    vec3 shade=mix(vec3(1),clamp(velvet.shade_color,vec3(0),vec3(1)),clamp(velvet.shade_strength,0.0,1.0));
    float ramp=velvet.lit_threshold<=velvet.shade_threshold ? step(velvet.lit_threshold,facing)
        : smoothstep(velvet.shade_threshold,velvet.lit_threshold,facing);
    vec3 color=base*mix(shade,vec3(1),ramp)*clamp(illumination,vec3(0),vec3(1));
    vec3 view_pos=(camera.view*vec4(v_world_pos,1)).xyz;
    vec3 view_normal=normalize(mat3(camera.view)*N);
    float sheen=pow(1.0-max(dot(view_normal,normalize(-view_pos)),0.0),max(velvet.sheen_power,0.01))
        *clamp(velvet.sheen_strength,0.0,1.0)*(1.0-0.6*wear);
    f_color=vec4(color+velvet.sheen_color*base*sheen,1.0);
}
