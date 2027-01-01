#version 450
// A doorway between somewhere bright and somewhere dark, as one quad in the
// opening: from outside it's inside's darkness, from inside the glare outside.
// It clears as the eye comes near and is solid from `*_solid` metres away, so
// whatever is behind it can come and go unseen. Worked out per eye from the
// view, so nothing drives it. Straight alpha.
//
// The quad's +Z faces inside.
layout(location=0) in vec3 v_world_pos;
layout(location=1) in vec3 v_normal;
layout(location=3) in vec4 v_color;
layout(location=0) out vec4 f_color;
layout(set=0,binding=0,std140) uniform CameraUBO {
    mat4 view; mat4 proj; mat3 camera2d; vec2 viewport; vec2 _pad0;
    vec3 ambient_light; uint renderer_flags;
} camera;
layout(set=1,binding=0,std140) uniform VeilInputs {
    vec3 center; float half_width;
    vec3 inside_color; float half_height;
    vec3 outside_color; float clear;
    float inside_solid; float outside_solid;
} veil;
void main() {
    vec3 eye=-transpose(mat3(camera.view))*camera.view[3].xyz;
    vec3 inward=normalize(v_normal);
    vec3 from_door=eye-veil.center;
    float depth=dot(from_door,inward);
    // How far past the opening's sides, top or bottom the eye is.
    float aside=abs(dot(from_door,cross(vec3(0,1,0),inward)))-veil.half_width;
    float above=abs(from_door.y)-veil.half_height;
    float away=max(abs(depth),max(aside,above));
    bool inside=depth>0.0;
    float solid=inside ? veil.inside_solid : veil.outside_solid;
    float alpha=smoothstep(veil.clear,max(solid,veil.clear+0.001),away);
    if(alpha<=0.002) discard;
    f_color=vec4(inside ? veil.inside_color : veil.outside_color,alpha);
}
