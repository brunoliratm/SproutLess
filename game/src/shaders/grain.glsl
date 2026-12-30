float hash(vec2 p){
    vec3 q=fract(p.xyx*vec3(.1031,.1030,.0973));
    q+=dot(q,q.yzx+33.33);
    return fract((q.x+q.y)*q.z);
}
// Reuse the exact lattice neighbours for colour and surface gradients.
uniform sampler2D grainAtlas;
vec4 corners(vec2 cell){
    return texelFetch(grainAtlas,ivec2(cell)&(textureSize(grainAtlas,0)-1),0);
}
float grain(vec2 x){
    vec2 q=floor(x),f=fract(x);f=f*f*(3.-2.*f);
    vec4 v=corners(q);
    return mix(mix(v.x,v.y,f.x),mix(v.z,v.w,f.x),f.y);
}
