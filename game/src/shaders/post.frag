#version 330 core
in vec2 uv;
uniform sampler2D image,handImage;
uniform int handPass;
uniform bool layer;
uniform vec4 contacts[4];
uniform vec2 stepSize;
uniform float blur,fade,impact,frost,shroud,saturation;
uniform vec4 dash; // strength, progress, lateral and forward motion
out vec4 pixel;
// A narrow fan of tapered dashes. Pixel distance keeps the fine core
// legible at low resolutions. The HUD is composited in a later pass.
vec3 speedLines(vec3 color, vec2 xy){
    float edge=max(abs(xy.x),abs(xy.y));
    if (edge < .56) return color;
    float lane, spacing, offset;
    bool strafing=abs(dash.z)>.82;
    if(strafing){
        // Sideways motion has a vanishing point outside the viewport.
        float x=sign(dash.z)*xy.x;
        spacing=(1.-.6*dash.w*x)/17.;
        lane=xy.y/spacing;
        offset=1.-x;
    }else{
        vec2 ray=xy-vec2(sign(dash.w)*dash.z*.65,0.);
        ray.x*=stepSize.y/stepSize.x;
        lane=atan(ray.y,ray.x)*10.185916; // 64 sectors
        spacing=length(ray)*.098175;
        offset=dash.w<0. ? 1.-edge : edge-.55;
    }
    float seed=fract(floor(lane)*.61803399);
    float variation=fract(seed*17.7);
    float phase=fract(seed*9.1+dash.y*(.72+.35*variation));
    float lengthLine=(strafing ? .28 : .14)+.21*variation;
    float t=(phase*(strafing ? 2.5 : .81)-offset)/lengthLine;
    if(t<=0. || t>=1.) return color;
    float width=4.*t*(1.-t);
    float across=abs(fract(lane)-(.2+.6*seed))*spacing;
    float px=2.*stepSize.y;
    float core=width*(.0014+.0025*variation);
    float stroke=1.-smoothstep(max(0.,core-px*.55),core+px*.6,across);
    float mist=1.-smoothstep(0.,core*4.+px,across);
    float weight=dash.x*smoothstep(.56,.73,edge)*width*(.60+.40*seed);
    vec3 ink=mix(vec3(.46,1.,.82),vec3(1.,1.,.84),variation);
    return mix(color,ink,weight*(.73*stroke+.18*mist));
}

// The solid weapon is drawn on transparent black. Linear filtering resolves
// its coverage and colour together, without bleeding sky into the silhouette.
vec3 sceneAt(vec2 at){
    vec3 world=texture(image,at).rgb;
    if(handPass==0)return world;
    vec4 nearColor;
    if(handPass==1 && blur<=.03){
        // A narrow tent only on the single-sample foreground. The twofold
        // target already resolves a 2x2 footprint with one linear lookup.
        vec2 delta=stepSize*.36;
        nearColor=.25*(texture(handImage,at+vec2(delta.x,0.))+
                       texture(handImage,at-vec2(delta.x,0.))+
                       texture(handImage,at+vec2(0.,delta.y))+
                       texture(handImage,at-vec2(0.,delta.y)));
    }else{
        nearColor=texture(handImage,at);
    }
    return world*(1.-nearColor.a)+nearColor.rgb;
}

void main(){
    if (layer) { pixel=texture(image,uv); return; }
    vec2 xy = uv * 2. - 1.;
    float vignette = smoothstep(.27,1.66,dot(xy,xy));
    vec3 c=sceneAt(uv);
    if (blur > .03){
        vec2 r=stepSize*blur;
        vec2 d=vec2(1.,0.);
        // Spiral aperture, kept off during combat.
        for (int i=0;i<16;i++){
            d=mat2(-.73737,.67549,-.67549,-.73737)*d;
            c+=sceneAt(uv+r*d*sqrt(float(i+1)*.0625));
        }
        c/=17.;
    }
    for(int i=0;i<4;i++){
        vec4 l=contacts[i];
        if(l.z<=0.)break;
        vec2 q=(uv-l.xy)/l.zw;
        float d=dot(q,q);
        c*=1.-.46*exp(-2.7*d)-.18*exp(-.85*d);
    }
    c*=1.-.12*vignette;
    float luma=dot(c,vec3(.24,.68,.08));
    c=mix(vec3(luma),c,saturation);
    c=(c-.4)*1.045+.4;
    c=mix(c,vec3(.08,.24,.24),fade);
    c=mix(c,vec3(.35,.84,1.),vignette*frost*.5);
    c=mix(c,vec3(.98,.12,.68),vignette*shroud*.45);
    if(dash.x>.001) c=speedLines(c,xy);
    c=mix(c,vec3(.95,.045,.07),vignette*impact*.72);
    pixel=vec4(c,1.);
}
