// Palette shared by the leaf and its shadow. Mirrors Pose::points.
uniform bool bending;
uniform mat4 blade[8];

vec3 bendLeaf(vec3 point, inout vec3 leafNormal) {
    float row = clamp(dot(point - blade[0][0].xyz, blade[0][1].xyz), 0., 6.);
    int i = min(int(row), 5);
    float w = row - float(i);
    mat4 lo = blade[1+i], hi = blade[2+i];
    vec4 p = mix(lo * vec4(point,1.), hi * vec4(point,1.), w);
    leafNormal = mix(mat3(lo)*leafNormal, mat3(hi)*leafNormal, w);
    float seam = distance(point, blade[0][0].xyz);
    float floorY = 0.014 + blade[0][2].w * smoothstep(0., 0.033, seam);
    return p.xyz + blade[0][2].xyz * max(0., floorY-dot(blade[0][3], p));
}
