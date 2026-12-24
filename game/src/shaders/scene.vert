#ifndef GL_ES
invariant gl_Position;
#endif
layout(location=0) in vec3 position;
layout(location=1) in vec3 normal;
layout(location=2) in vec3 color;
layout(location=3) in vec3 emission;
layout(location=4) in mat4 eachModel;
layout(location=8) in vec4 eachColor;
layout(location=9) in vec4 eachGlow;
uniform mat4 vp,model,shadowMat,handToWorld;
uniform bool instanced,hand,actor;
out vec3 p,n,albedo,emit,shadowCoord;
out vec3 rest;
out float alpha;
flat out float particleTag;
uniform vec3 fxView;
void main(){
    mat4 m=instanced?eachModel:model;
    rest=position;
    vec3 localNormal=normal;
    vec3 local=position;
    if(bending)local=bendLeaf(position,localNormal);
    vec4 pos=m*vec4(local,1.);
    // The gun has an independent projection for an unobstructed reticle.
    // Only its light samples and normals are transformed into the level.
    p=hand?(handToWorld*pos).xyz:pos.xyz;
    mat3 r=mat3(m);
    vec3 sc=max(vec3(dot(r[0],r[0]),dot(r[1],r[1]),dot(r[2],r[2])),vec3(1e-9));
    if(actor){
        // The face follows the skin with a shear. Cofactors give the
        // inverse transpose up to scale, even for very small moving parts.
        mat3 c=mat3(cross(r[1],r[2]),cross(r[2],r[0]),cross(r[0],r[1]));
        vec3 v=c*localNormal;
        if(dot(c[0],r[0])<0.)v=-v;
        n=normalize(v+vec3(0.,1.e-16,0.));
    }else{
        // Static level parts and FX have orthogonal axes.
        n=normalize(r*(localNormal/sc)+vec3(0.,.000001,0.));
    }
    if(hand)n=normalize(mat3(handToWorld)*n);
    albedo=instanced?color*eachColor.rgb:color;
    emit=instanced?emission*eachGlow.rgb:emission;
    alpha=instanced?eachColor.w:1.;
    particleTag=instanced?eachGlow.w:0.;
    float particle=abs(particleTag);
    if(particle>0.5){
        // Projected diameter in screen heights, also valid when zoomed in.
        // For streaks use just the width, never the length of the shot.
        float depth=(vp*m[3]).w;
        float extent=sqrt(max(sc.x,sc.z));
        if(particle>1.5)extent=max(extent,sqrt(sc.y));
        if(particle>1.1 && particle<1.5){
            // Limit subpixel flicker on distant shots without changing
            // their length, the muzzle point or the impact.
            float width=1.55*max(.0,depth)/max(fxView.z*fxView.y,.001);
            float expand=clamp(width/max(extent,.0001),1.,3.);
            pos.xyz+=(r[0]*position.x+r[2]*position.z)*(expand-1.);
            p=pos.xyz;
        }
        float diameter=fxView.z*extent/max(.001,depth-extent);
        alpha*=1.-smoothstep(.040,particle>1.5?.31:.125,diameter);
    }
    shadowCoord=(shadowMat*vec4(p+n*.027,1.)).xyz*.5+.5;
    gl_Position=vp*pos;
}
