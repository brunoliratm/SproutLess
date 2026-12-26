#version 330 core
in vec3 p,n,albedo,emit,shadowCoord;
in vec3 rest;
uniform int surface,ground;
in float alpha;
flat in float particleTag;
uniform vec3 fxView;
uniform vec2 fxAim;
uniform vec3 eye,sun,hemi,soil,keyLight,fog,tint,flash;
uniform vec3 ambientExtent;
uniform vec4 lights[32];
uniform vec2 fogRange;
uniform sampler2DShadow shadowMap,mobileShadow;
uniform sampler3D ambientVolume,bounceVolume;
uniform bool bounce;
uniform bool shadows,studio,actor,hand,paint,mobile,softShadows;
uniform float exposure,hitLight;
uniform float shadowTexel,opacity;
out vec4 pixel;

float hash(vec2 p){
    vec3 q=fract(p.xyx*vec3(.1031,.1030,.0973));
    q+=dot(q,q.yzx+33.33);
    return fract((q.x+q.y)*q.z);
}
// Reuse the exact lattice neighbours for colour and surface gradients.
#ifdef GL_ES
vec4 corners(vec2 cell){
    return vec4(hash(cell),hash(cell+vec2(1,0)),hash(cell+vec2(0,1)),hash(cell+1.));
}
#else
uniform sampler2D grainAtlas;
vec4 corners(vec2 cell){
    return texelFetch(grainAtlas,ivec2(cell)&(textureSize(grainAtlas,0)-1),0);
}
#endif
float grain(vec2 x){
    vec2 q=floor(x),f=fract(x);f=f*f*(3.-2.*f);
    vec4 v=corners(q);
    return mix(mix(v.x,v.y,f.x),mix(v.z,v.w,f.x),f.y);
}
// Interpolate between slices of noise in world space. A single oblique
// projection used to stretch the grain into stripes on long vertical walls.
float grain3(vec3 p){
    vec2 cell=vec2(37.,17.);
    vec2 q=p.xz+cell*floor(p.y);
    return mix(grain(q),grain(q+cell),smoothstep(0.,1.,fract(p.y)));
}
float tap(sampler2DShadow map,vec3 t,vec2 at,vec2 slope){
    return texture(map,t+vec3(at,dot(slope,at)));
}
// Four bilinear comparisons integrate a 3x3 tent. Follow the receiver
// plane at each position, particularly on walls at grazing incidence.
float pcf(sampler2DShadow map,vec3 t,float texel,vec2 slope){
    vec2 f=fract(t.xy/texel-.5);
    vec2 w=vec2(3.)-2.*f;
    vec2 a=texel*((2.-f)/w-1.-f);
    vec2 b=texel*(1.+f/(4.-w)-f);
    vec2 l=w*.25;
    return mix(
        mix(tap(map,t,b,slope),tap(map,t,vec2(a.x,b.y),slope),l.x),
        mix(tap(map,t,vec2(b.x,a.y),slope),tap(map,t,a,slope),l.x),
        l.y);
}
float lightAt(float nl){
    vec3 t=shadowCoord;
    vec3 plane=cross(dFdx(t),dFdy(t));
    vec2 slope=abs(plane.z)>1e-11 ? clamp(-plane.xy/plane.z,vec2(-4.),vec2(4.)) : vec2(0.);
    if (!shadows || min(t.x,t.y)<.002 || max(t.x,t.y)>.998 || t.z>1.) return 1.;
    t.z-=.00016+.00037*(1.-nl);
    float reach=softShadows?pcf(shadowMap,t,shadowTexel,slope):texture(shadowMap,t);
    if(!mobile || reach<.01)return reach;
    t.z-=.00025;
    return min(reach,pcf(mobileShadow,t,1./float(textureSize(mobileShadow,0).x),slope));
}
// Sample just outside the surface. Blend back to unobstructed air at the
// edge of the playable volume, so tall scenery never inherits a roof's shade.
vec2 visibility(vec3 q){
    float border=max(max(abs(q.x-.5),abs(q.y-.5))*2.,q.z);
    return mix(texture(ambientVolume,q).rg,vec2(1.),smoothstep(.94,1.02,border));
}
// Value noise with its analytical gradient. Evaluating derivatives of
// a height already filtered with dFdx/dFdy would be undefined in GLSL, so the
// filter weights are applied directly to this part-local gradient.
vec3 grainSlope(vec2 x){
    vec2 cell=floor(x),f=fract(x);
    vec2 u=f*f*(3.-2.*f),du=6.*f*(1.-f);
    vec4 v=corners(cell);
    float a=v.x,b=v.y,c=v.z,d=v.w;
    float low=mix(a,b,u.x),high=mix(c,d,u.x);
    return vec3(mix(low,high,u.y),mix(b-a,d-c,u.y)*du.x,(high-low)*du.y);
}
vec4 grainSlope3(vec3 x){
    vec2 cell=vec2(37.,17.);
    vec2 q=x.xz+cell*floor(x.y);
    vec3 a=grainSlope(q),b=grainSlope(q+cell);
    float f=fract(x.y);
    float u=f*f*(3.-2.*f);
    vec3 r=mix(a,b,u);
    return vec4(r.x,r.y,(b.x-a.x)*6.*f*(1.-f),r.z);
}
// Terrain is tagged by the map painter. Work in metres so the soil crosses
// mesh boundaries, and filter small marks out before they can shimmer.
vec3 topsoil(vec3 base, inout vec3 normal, out vec3 glow){
    glow=vec3(0.);
    vec2 x=p.xz;
    float pixelSize=max(length(dFdx(x)),length(dFdy(x)));
    float fine=1.-smoothstep(.012,.046,pixelSize);
    mat2 turn=mat2(.8,.6,-.6,.8);
    float broad=grain(turn*x*.52);
    float broken=grain(x*1.67+vec2(1.62,-.81)*broad);
    vec3 clod=grainSlope(turn*x*5.6);
    float grit=pixelSize>=.026?0.:(grain(x*34.)-.5)*(1.-smoothstep(.008,.026,pixelSize));
    float rough=clod.x-.5+grit*.69;
    float patchiness=.55*broad+.26*broken+.19*clod.x+.12*grit;
    // Each draw has one profile. The even tag wears the same surface down
    // along the route. Reuse the same filtered samples for all six finishes.
    bool path=(ground&1)==0;
    float wear=path?.58:1.;
    float dirt=1.;
    vec3 chip;
    if(ground<=2){
        vec3 earth=mix(vec3(.275,.131,.057),vec3(.52,.31,.128),clamp(.28+.37*broken+.47*rough,0.,1.));
        if(!path){
            vec3 green=base*mix(vec3(.52,.72,.59),vec3(1.06,1.12,.80),broken);
            float rim=smoothstep(.44,.69,patchiness);
            green=mix(green,vec3(.46,.318,.093),rim*.64);
            dirt=smoothstep(.53,.63,patchiness);
            base=mix(green,earth,dirt);
        }else{
            // The dark shoulders of a path wear into the surrounding turf.
            float edge=1.-smoothstep(-.056,.021,p.y+.032*rough);
            float worn=clamp(.22+.32*patchiness+.24*rough+edge*.25,0.,1.);
            base=mix(base,earth,worn);
            dirt=1.-edge*smoothstep(.36,.78,1.-patchiness);
            base=mix(vec3(.245,.329,.065),base,dirt);
        }
        chip=mix(vec3(.57,.55,.115),vec3(.54,.362,.208),dirt);
    }else if(ground<=4){
        // Violet humus and blue-green mycelium. A frayed, luminous thread
        // follows the edge of each colony, with spores clustered around it.
        float colony=broken+.41*(broad-.5)+.16*rough;
        float thread=1.-smoothstep(.009,.072,abs(colony-.51));
        float moss=smoothstep(.48,.73,patchiness);
        vec3 violet=mix(vec3(.046,.037,.097),vec3(.24,.115,.32),broken);
        base=mix(base,mix(violet,vec3(.036,.179,.158),moss),.82*wear);
        vec3 hypha=mix(vec3(.24,.29,.76),vec3(.079,.74,.55),broad);
        float lace=thread*wear*(.35+.65*fine);
        base=mix(base,hypha,lace*.47);
        glow=hypha*lace*.16;
        dirt=smoothstep(.25,.73,broken);
        chip=mix(vec3(.64,.32,.72),vec3(.27,.89,.71),broad);
    }else if(ground<=6){
        // Blue ice shows through the packed snow. Keep white crests cool.
        float ice=smoothstep(.44,.68,patchiness);
        base=mix(base,vec3(.32,.55,.72),ice*(path?.39:.67));
        base*=1.+.21*(broken-.5);
        chip=vec3(.85,.97,1.);
    }else if(ground<=8){
        // Broken basalt, with occasional cinders between patches of ash.
        float crack=1.-smoothstep(.008,.052,abs(broken+.22*rough-.49));
        float heat=crack*smoothstep(.44,.78,broad)*wear;
        base*=mix(vec3(.45,.51,.66),vec3(1.39,1.15,1.04),patchiness);
        base=mix(base,vec3(.81,.19,.035),heat*.77);
        glow=vec3(.21,.039,.006)*heat;
        chip=mix(vec3(.22,.17,.15),vec3(.79,.32,.079),smoothstep(.55,.8,broad));
    }else if(ground<=10){
        // Broken reflections in rain pools below the violet and cyan signs.
        float wet=smoothstep(.50,.61,patchiness);
        vec3 signColor=mix(vec3(.041,.22,.34),vec3(.27,.08,.36),broken);
        base*=.68+.51*broken;
        base=mix(base,signColor,wet*(.18+.42*clod.x)*wear);
        chip=vec3(.16,.21,.29);
    }else if(ground<=12){
        // Wind combs parallel ridges across the dry sand between outcrops.
        float wave=fract(dot(x,vec2(.83,2.94))+1.7*broad+.36*broken);
        float crest=1.-smoothstep(.04,.36,abs(wave-.5));
        base*=.78+.32*broken+.24*crest*wear*fine;
        base=mix(base,vec3(.57,.258,.078),smoothstep(.54,.78,patchiness)*.56);
        chip=vec3(.68,.39,.16);
    }else{
        // Worn concrete, recessed joints and streaks of iron oxide.
        vec2 joint=abs(fract(x/2.6+.5)-.5)*2.6;
        float seam=1.-smoothstep(.005,.026+pixelSize,min(joint.x,joint.y));
        base*=1.-.38*seam*(1.-smoothstep(.012,.068,pixelSize));
        base=mix(base,vec3(.31,.117,.063),smoothstep(.55,.75,patchiness)*.66);
        chip=mix(vec3(.39,.43,.39),vec3(.44,.208,.092),broken);
    }
    base*=1.+.19*rough;
    if(paint && pixelSize<.027){
        // Scatter chips, spores or straw on the same metre grid.
        vec2 q=turn*x*4.3,cell=floor(q);
        float seed=hash(cell),scale=hash(cell+13.);
        vec2 center=.23+.54*vec2(hash(cell-18.),hash(cell+37.));
        vec2 offset=fract(q)-center;
        vec2 axis=normalize(vec2(scale-.5,seed-.47)+vec2(.01,.03));
        offset=mat2(axis,vec2(-axis.y,axis.x))*offset;
        vec2 size=mix(vec2(.026,.14),vec2(.116,.078),dirt)*(.36+.88*scale);
        vec2 local=offset/size;
        float d=max(length(local),dot(abs(local),vec2(.69,.84)));
        float fade=(1.-smoothstep(.006,.027,pixelSize))*smoothstep(.53,.84,seed);
        float aa=clamp(28.*pixelSize,.11,.85);
        float light=1.-smoothstep(1.-aa,1.+aa,d);
        float shade=1.-smoothstep(.75,1.7,length((offset-vec2(.014,.021))/size));
        chip*=.7+.34*scale+.18*smoothstep(-.2,.1,local.y+.35*local.x);
        base=mix(base*(1.-.30*shade*fade),chip,.86*light*fade);
    }
    if(paint){
        vec2 slope=clod.yz*turn;
        normal=normalize(normal-vec3(slope.x,0.,slope.y)*(.055+.05*dirt)*fine);
    }
    return base;
}
// Match the material tags exported by cast/export.mjs. Programmed relief
// is sampled in the same part-local coordinates as the painted finish. Fade
// each band before its period becomes subpixel, including the fabric weave.
struct Finish {
    vec3 base;
    vec3 gradient;
    float uneven;
};
Finish pigment(vec3 base){
    Finish result=Finish(base,vec3(0.),0.);
    if(surface==0 || surface==6)return result;
    float pixelSize=max(length(dFdx(rest)),length(dFdy(rest)));
    float amount=1.-smoothstep(.007,.032,pixelSize);
    if(amount<.002)return result;
    float wash=grain3(rest*6.5)-.5;
    float fine=1.-smoothstep(.0025,.0085,pixelSize);
    vec4 speckData=fine>0.?grainSlope3(rest*37.):vec4(0.);
    float speck=speckData.x-.5;
    vec3 speckSlope=speckData.yzw*37.;
    vec3 variation=vec3(0.);
    if(surface==1){ // leaf and stem
        float fibres=1.-smoothstep(.0018,.006,pixelSize);
        vec3 scale=vec3(88.,62.,11.);
        vec4 fibreData=fibres>0.?grainSlope3(rest*scale):vec4(0.);
        float fibre=fibreData.x-.5;
        variation=vec3(.32,.18,-.08)*wash+fine*.075*speck+fibres*.105*fibre;
        result.gradient=.0007*fine*speckSlope+.0012*fibres*fibreData.yzw*scale;
        result.uneven=.38*wash+.28*fibre*fibres;
    }else if(surface==2){ // fruit peel and plant weapons
        float pores=smoothstep(.10,.38,speck);
        variation=vec3(.115,.20,.16)*wash+fine*(.11*speck-.17*pores);
        float edgePoint=clamp((speck-.10)/.28,0.,1.);
        float poreSlope=6.*edgePoint*(1.-edgePoint)/.28;
        result.gradient=fine*(.0009-.0011*poreSlope)*speckSlope;
        result.uneven=.38*wash+.45*pores*fine;
    }else if(surface==3){ // skin
        variation=vec3(.25,.14,.19)*wash+fine*vec3(.10,.13,.12)*speck;
        result.gradient=.00085*fine*speckSlope;
        result.uneven=.40*wash+.18*speck*fine;
    }else if(surface==4){ // woven clothing
        float weaveFade=1.-smoothstep(.0016,.0042,pixelSize);
        vec2 thread=vec2(rest.x+rest.z,rest.y-rest.z)*246.;
        vec2 weave=sin(thread);
        float yarn=weave.x*weave.y;
        variation=vec3(.155*wash+.115*fine*speck+.045*weaveFade*yarn);
        vec2 yarnSlope=cos(thread)*weave.yx*246.;
        vec3 yarnGradient=vec3(yarnSlope.x,yarnSlope.y,yarnSlope.x-yarnSlope.y);
        result.gradient=.0010*fine*speckSlope+.00025*weaveFade*yarnGradient;
        result.uneven=.25*wash;
    }else if(surface==5){ // directional brushed metal
        float brushFade=1.-smoothstep(.0016,.0055,pixelSize);
        vec3 scale=vec3(24.,103.,10.);
        vec4 brushData=brushFade>0.?grainSlope3(rest*scale):vec4(0.);
        float brush=brushData.x-.5;
        variation=vec3(.065*wash+.075*fine*speck+.095*brushFade*brush);
        result.gradient=.00030*fine*speckSlope+.00062*brushFade*brushData.yzw*scale;
        result.uneven=.23*wash+.25*brushFade*brush;
    }else{ // leather and wood
        variation=vec3(.19*wash+.145*fine*speck);
        result.gradient=.0011*fine*speckSlope;
        result.uneven=.36*wash+.16*fine*speck;
    }
    // Close-up detail in part space, anchored to the leaf as the hand
    // moves. Filter it independently of the coarser third-person pattern.
    if(hand && pixelSize<.0045 && (surface==1 || surface==2)){
        float detail=1.-smoothstep(.0014,.0045,pixelSize);
        vec3 scale=surface==1 ? vec3(204.,168.,36.) : vec3(148.);
        vec4 small=grainSlope3(rest*scale+vec3(3.4,1.6,8.));
        float relief=small.x-.5;
        float fleck=surface==1 ? .05*relief : -.12*smoothstep(.19,.42,relief);
        variation+=detail*(.098*relief+fleck);
        result.gradient+=detail*.00034*small.yzw*scale;
        result.uneven+=detail*.20*relief;
    }
    result.base=base*(1.+amount*variation);
    result.gradient*=amount;
    result.uneven*=amount;
    return result;
}
// Perturb only the lighting normal, leaving the geometry and shadow receiver
// untouched. Transport the analytic local gradient along the interpolated
// surface using screen derivatives of the spatial coordinates themselves.
// Reuse the sampled gradient without adding tangent or UV attributes.
vec3 reliefNormal(vec3 geometric,vec3 gradient){
    vec3 px=dFdx(p),py=dFdy(p);
    vec3 rx=cross(py,geometric),ry=cross(geometric,px);
    float determinant=dot(px,rx);
    vec3 lx=dFdx(rest),ly=dFdy(rest);
    float scale=sqrt((dot(px,px)+dot(py,py))/max(1.e-12,dot(lx,lx)+dot(ly,ly)));
    vec3 slope=(rx*dot(gradient,lx)+ry*dot(gradient,ly))*sign(determinant)/max(abs(determinant),1.e-10);
    slope*=clamp(scale,.04,20.);
    // Cap very grazing or degenerate triangles to a subtle slope.
    slope*=min(1.,.145/max(length(slope),.00001));
    return normalize(geometric-slope);
}
float materialWrap(){
    if(surface==1)return .19;
    if(surface==2)return .095;
    if(surface==3)return .19;
    if(surface==4)return .065;
    if(surface==5)return .055;
    if(surface==6)return .08;
    return .105;
}
void main(){
    vec3 normal=normalize(n);
    if(!gl_FrontFacing)normal=-normal;
    vec3 v=normalize(eye-p);
    float coverage=opacity*alpha;
    float particle=abs(particleTag);
    if(particle>0.5){
        // Only the front of a translucent closed volume contributes.
        // Fade just the nearby portion of a streak, not its distant endpoint.
        // The particle pass blends without depth writes. Transparent
        // outputs avoid disabling early depth rejection for solid meshes.
        if(!gl_FrontFacing){pixel=vec4(0.); return;}
        float depth=1./(gl_FragCoord.w*fxView.z);
        float radius=length((gl_FragCoord.xy-fxAim*fxView.xy)/fxView.y);
        coverage*=smoothstep(.13,.48,depth);
        // Several fragments can overlap in the first frame of an impact.
        // Keep even the accumulated result faint inside the reticle.
        // A thin streak at combat distance stays legible across the
        // centre. Impact volumes still clear the immediate crosshair.
        if(particleTag<0.){
            // Keep tiny remote outlets readable even close to the aim point.
            // The lens and projected-diameter fades still protect close shots.
            float clear=smoothstep(1.15,3.6,depth);
            float width=mix(.114,.020,clear);
            coverage*=mix(.025+.46*clear,1.,smoothstep(width*.32,width,radius));
        }else if(particle>1.1 && particle<1.5){
            // A point-blank tracer can span much of the sight. Give it
            // the same clear centre as an impact until its width recedes.
            float distant=smoothstep(1.2,4.,depth);
            float width=mix(.114,.062,distant);
            coverage*=mix(.025+.23*distant,1.,smoothstep(width*.32,width,radius));
        }else{
            coverage*=mix(.023,1.,smoothstep(.032,.118,radius));
        }
        if(particle>1.5)coverage*=pow(max(dot(normal,v),0.),3.);
        if(coverage<.004){pixel=vec4(0.); return;}
    }
    vec3 geometric=normal;
    vec3 base=albedo*tint;
    vec3 groundGlow=vec3(0.);
    if(ground!=0)base=topsoil(base,normal,groundGlow);
    float uneven=0.;
    bool material=actor && surface>0 && surface<=7;
    if(material && (studio || paint)){
        Finish finish=pigment(base);
        base=finish.base;
        uneven=finish.uneven;
        if(surface!=6)normal=reliefNormal(geometric,finish.gradient);
    }
    float nl=dot(normal,sun);
    float k=lightAt(max(0.,dot(geometric,sun)));
    float wrapBias=material?materialWrap():.16;
    float wrap=clamp((nl+wrapBias)/(1.+wrapBias),0.,1.);
    vec3 env=mix(soil,hemi,.5+.5*normal.y);
    vec3 c;
    float rimGain=1.,air=0.;
    if(studio){
        float rim=clamp(dot(normal,normalize(vec3(.27,.62,-.63))),0.,1.);
        vec3 fill=vec3(.26,.36,.42)*max(0.,dot(normal,normalize(vec3(.93,.32,.47))));
        c=base*(vec3(.215,.247,.29)+env*.15+wrap*keyLight*.375+fill);
        c+=base*vec3(1.,.78,.36)*rim*.84;
        c+=vec3(1.,.86,.53)*pow(rim,4.)*.10;
    } else {
        if(paint && !actor && ground==0){
            float footprint=max(length(dFdx(p)),length(dFdy(p)));
            float fine=1.-smoothstep(.013,.045,footprint);
            base*=1.+.134*(grain3(p*2.25)-.5)+(fine>0.?.051*fine*(grain3(p*25.)-.5):0.);
        }
        vec3 q=(p+geometric*(actor?.055:.22)).xzy/ambientExtent+vec3(.5,.5,0.);
        vec2 vis=visibility(q);
        float sky=clamp(vis.r*1.24,0.,1.);
        float ao=mix(.42,1.,smoothstep(.14,.97,vis.g));
        vec3 indirect=env*(.065+.232*sky)+vec3(.023,.027,.040);
        vec3 direct=keyLight*(.31*wrap*k);
        vec3 local=vec3(0.);
        for(int i=0;i<16;i++){
            vec4 light=lights[i*2];
            if(light.w<.01)break;
            vec3 u=light.xyz-p;
            float d2=dot(u,u);
            if(d2>=light.w*light.w)continue;
            float d=sqrt(d2);
            float a=1.-d/light.w;
            float facing=clamp(dot(normal,u/max(.01,d))*.87+.13,.035,1.);
            vec4 source=lights[i*2+1];
            float att=a*a/(.78+d2);
            // Light fixtures are mounted under eaves or indoors.
            float gain=mix(.43,.82-.28*sky,source.w);
            local+=source.rgb*(facing*gain*att);
        }
        if(bounce && max(abs(q.x-.5),abs(q.y-.5))<.50 && q.z<1.){
            vec3 radiance=texture(bounceVolume,q).rgb;
            local+=radiance*radiance*2.4;
            // A little reflected light on dark tiles and machinery.
            indirect+=.04*env;
        }
        c=base*((indirect+local)*ao+direct*mix(.73,1.,ao));
        if(actor){
            float lamp=clamp(dot(local,vec3(.24,.68,.08)),0.,1.);
            rimGain=clamp(.28+.42*sky+.3*k+.45*lamp,.28,1.);
            float face=max(0.,dot(normal,normalize(v+vec3(-.55,.82,0.))));
            c+=base*(.062+(.105+.15*face)*rimGain);
        }
        // A short clear zone around the player keeps near combat crisp.
        float depth=max(0.,length(p-eye)-fogRange.x)/fogRange.y;
        float density=mix(.25,1.,smoothstep(.02,.67,sky));
        air=(1.-exp(-depth*depth*1.26))*mix(density,1.,smoothstep(.4,1.,depth));
        air*=1.-.52*smoothstep(9.,19.,p.y);
    }
    if(actor){
        float nv=clamp(dot(normal,v),0.,1.);
        vec3 h=normalize(v+sun);
        float gloss=33.,strength=.21,edge=1.,broad=0.;
        vec3 specTint=vec3(1.,.95,.84);
        vec3 rimTint=mix(vec3(.045,.073,.09),vec3(.29,.265,.16),max(0.,normal.y));
        if(surface==1){
            // Low satin reflection and a restrained warm transmission lobe.
            c+=base*vec3(.29,.23,.10)*max(0.,-nl)*rimGain;
            gloss=31.; strength=.10; edge=.60; broad=.020;
            rimTint=mix(rimTint,base*.24,.52);
        }else if(surface==2){
            // A waxy peel catches a small highlight, with rougher pore edges.
            gloss=53.; strength=.16; edge=.62; broad=.025;
            rimTint=mix(rimTint,base*.24,.43);
        }else if(surface==3){
            gloss=19.; strength=.052; edge=.45; broad=.013;
            rimTint=mix(rimTint,base*.24,.67);
        }else if(surface==4){
            // Fibres brighten at grazing angles without a shiny plastic rim.
            gloss=8.; strength=.014; edge=.35;
            rimTint=mix(rimTint,base*.37,.79);
        }else if(surface==5){
            // Reflect the authored sky/ground colors. Keep the metal's metal
            // tint and suppress the artificial white rim on its dark areas.
            vec3 r=reflect(-v,normal);
            float skyView=smoothstep(-.20,.44,r.y);
            vec3 reflected=mix(soil,hemi,skyView);
            float luminosity=dot(reflected,vec3(.24,.67,.09));
            vec3 reflectedTint=clamp(reflected/max(.10,luminosity),vec3(.52),vec3(1.42));
            vec3 metallicColor=mix(vec3(.43),clamp(base*1.45,vec3(.035),vec3(1.)),.65);
            float reflectedLevel=.38+.62*clamp(luminosity,0.,1.);
            c=c*.93+reflectedTint*metallicColor*(.065+.095*skyView)*rimGain*reflectedLevel;
            gloss=78.; strength=.61; edge=.86; broad=.027;
            specTint=mix(specTint,clamp(base*1.9+.12,vec3(.22),vec3(1.)),.43);
            rimTint=mix(rimTint,reflectedTint*metallicColor*.24,.63);
        }else if(surface==6){
            gloss=94.; strength=.55; edge=.34;
        }else if(surface==7){
            gloss=23.; strength=.055; edge=.41; broad=.012;
            rimTint=mix(rimTint,base*.27,.62);
        }
        float nh=max(0.,dot(h,normal));
        float fresnel=pow(1.-nv,2.8);
        if(material){
            // Broaden unresolved highlights using only derivatives of the
            // original normal (never higher-order derivatives of the relief).
            float normalFootprint=max(length(dFdx(geometric)),length(dFdy(geometric)));
            float smoothing=1.+gloss*.55*normalFootprint*normalFootprint;
            float exponent=max(4.,gloss*(1.-.32*uneven)/smoothing);
            float maxKey=max(keyLight.r,max(keyLight.g,keyLight.b));
            vec3 keyTint=clamp(keyLight/max(.12,maxKey),vec3(.50),vec3(1.));
            float lightLevel=clamp(maxKey,0.12,1.);
            float spec=pow(nh,exponent)*inversesqrt(smoothing);
            float lit=smoothstep(-.13,.16,nl)*k*lightLevel;
            c+=specTint*keyTint*(spec*strength+pow(nh,7.)*broad)*lit;
            c+=rimTint*fresnel*rimGain*edge;
            c*=.94+.06*smoothstep(0.,.27,nv);
        }else{
            // Untagged/emissive cast parts keep their existing response.
            float spec=pow(nh,gloss);
            c+=specTint*spec*strength*k;
            c+=rimTint*fresnel*rimGain*edge;
            c*=.89+.11*smoothstep(0.,.27,nv);
        }
        c+=hitLight*(base*.27+vec3(1.,.51,.26)*(.105+.68*fresnel));
    }
    c+=emit+flash+groundGlow;
    if(!studio)c=mix(c,fog,air)*exposure;
    // Soft highlight shoulder and sRGB transfer.
    c=max(c,vec3(.0));
    c=min(c,vec3(.81))+.19*(1.-exp(-max(c-.81,vec3(.0))*5.26));
    c=pow(c,vec3(.454545));
    pixel=vec4(c,coverage);
}
