layout(location=0) in vec3 position;
uniform mat4 mvp;
void main(){
    vec3 local=position, unused=vec3(0.);
    if(bending)local=bendLeaf(position,unused);
    gl_Position=mvp*vec4(local,1.);
}
