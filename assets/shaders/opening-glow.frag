#version 450
// Light spilling round a bright rectangular opening, on one quad lying on the
// wall or floor beside it: the glow falls off with the distance from the
// rectangle, analytically, so there is no texture or blur pass. Straight alpha.
layout(location=2) in vec2 v_uv;
layout(location=3) in vec4 v_color;
layout(location=0) out vec4 f_color;
// Metres on the quad, from its centre, +y up.
layout(set=1,binding=0,std140) uniform GlowInputs {
    float quad_width; float quad_height;
    float opening_x; float opening_y;
    float opening_half_width; float opening_half_height;
    float falloff;
} glow;
void main() {
    vec2 size=vec2(glow.quad_width,glow.quad_height);
    vec2 p=vec2(v_uv.x-0.5,0.5-v_uv.y)*size;
    vec2 from_opening=p-vec2(glow.opening_x,glow.opening_y);
    vec2 past=max(abs(from_opening)
        -vec2(glow.opening_half_width,glow.opening_half_height),vec2(0));
    float d=length(past);
    float falloff=max(glow.falloff,0.001);
    // A tight bright rim and a wide faint haze.
    float amount=0.6*exp(-d/falloff)+0.4*exp(-d/(3.5*falloff));
    // Gone by the edges it spreads toward; an opening on an edge stays lit.
    vec2 edge=0.5*size-sign(from_opening)*p;
    vec2 inside=step(vec2(0.0001),past);
    vec2 fade=mix(vec2(1),smoothstep(vec2(0),vec2(2.0*falloff),edge),inside);
    float alpha=clamp(v_color.a*amount*fade.x*fade.y,0.0,1.0);
    if(alpha<=0.002) discard;
    f_color=vec4(v_color.rgb,alpha);
}
