in vec2 uv;
uniform mat4 invVP;
uniform vec3 zenith,horizon,solar,sun,eye;
uniform vec3 clouds;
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
// A wind-swept layer in view direction, independent of camera position.
// Shape the bright shoulder and cool underside from the same noise field.
vec3 cloudscape(vec3 sky,vec3 d,float light){
    vec2 x=d.xz*(1.84/(max(0.,d.y)+.135));
    x.x=x.x*clouds.y+clouds.z;
    x.y+=clouds.z*.32;
    vec2 across=mat2(.8,-.6,.6,.8)*x;
    float body=grain(x+sun.xz*7.);
    float fold=grain(across*2.23+body*.74);
    float wisp=grain(x*5.94+fold*1.03);
    float tuft=grain(across*14.53+wisp);
    float mass=body*.565+fold*.275+wisp*.12+tuft*.04;
    float band=mass-clouds.x;
    float cover=smoothstep(-.012,.014,band)*smoothstep(.015,.145,d.y);
    float rim=1.-smoothstep(.025,.061,band+.041*(fold-.5));
    float warmth=.36+.62*light;
    vec3 shade=mix(horizon*.62,zenith*.7,.51);
    vec3 edge=mix(horizon,solar*1.19,warmth);
    float billow=smoothstep(.41,.61,fold*.64+wisp*.25+tuft*.11);
    vec3 day=mix(shade,edge,clamp(.24+.33*rim+.28*billow+.15*wisp,0.,1.));
    float ambient=dot(horizon,vec3(.21,.72,.07));
    day*=.27+.87*smoothstep(.046,.78,ambient);
    vec3 dusk=vec3(.028,.038,.092)+vec3(.068,.096,.15)*(.33*fold+.53*rim+.21*light);
    return mix(sky,mix(day,dusk,night),cover*(.78-.27*night));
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
    if(clouds.x>0. && d.y>.015)s=cloudscape(s,d,l);
    pixel=vec4(pow(max(s*exposure,vec3(.0)),vec3(1./2.2)),1.);
}
