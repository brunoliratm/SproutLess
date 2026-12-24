#version 330 core
in vec2 uv;
uniform mat4 invVP;
uniform vec3 zenith,horizon,solar,sun,eye;
uniform float glow,exposure,night;
out vec4 pixel;

// Direction-space stars are fixed in the sky, including during camera rolls.
float stars(vec3 d){
    vec2 xy=127.*d.xz/(1.+max(d.y,0.));
    vec2 cell=floor(xy);
    vec3 n=fract(vec3(cell.xyx)*vec3(.1031,.1030,.0973));
    n+=dot(n,n.yzx+33.33);
    vec3 seed=fract((n.xxy+n.yzz)*n.zyx);
    vec2 offset=fract(xy)-(.22+.56*seed.xy);
    float blur=max(.06,fwidth(xy.x)+fwidth(xy.y));
    float r=.038+.047*seed.x;
    return (1.-smoothstep(r*.2,r+blur*.46,length(offset))) *
        smoothstep(.055,.34,d.y)*smoothstep(.91,1.,seed.z)*min(1.,.2/blur);
}
void main(){
    vec4 q = invVP * vec4(uv * 2.0 - 1.0, 0., 1.);
    vec3 d = normalize(q.xyz - eye * q.w);
    float l = max(dot(d,sun),0.0);
    float y = smoothstep(-.15,.66,d.y);
    vec3 s = mix(horizon*.88,zenith*vec3(.72,.81,.94),y);
    s = mix(s,solar,glow*pow(l,12.)+.5*pow(l,120.));
    s += solar*(.6*smoothstep(.997,.999,l));
    if(night>0.){
        vec3 dusk=mix(.10*horizon+vec3(.036,.034,.103),.018*zenith+vec3(.004,.008,.042),y);
        vec3 moon=normalize(sun*vec3(1.,.48,1.));
        float m=max(dot(moon,d),0.);
        dusk+=stars(d)*vec3(.64,.76,1.);
        dusk+=vec3(.16,.26,.48)*(.28*pow(m,34.)+.55*pow(m,400.));
        dusk+=vec3(.64,.81,1.)*smoothstep(.9983,.99858,m);
        s=mix(s,dusk,night);
    }
    pixel=vec4(pow(max(s*exposure,vec3(.0)),vec3(1./2.2)),1.);
}
