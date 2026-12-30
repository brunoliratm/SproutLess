// Continuous profiles for the uniforms and limbs. Measurements are in the
// original sculpting coordinates, so each profile still turns on the same
// shoulder, elbow, knee and ankle pivots when animated.
//
// A row runs around a body part: height, centre X/Z, radii X/Z, colour, fold.
function uniformProfile(p, rows, sides=14) {
  const positions=[], uv=[], indices=[];
  const ringColors=[];
  for(let row=0; row<rows.length; row++) {
    const [y,x,z,rx,rz,color,fold=0]=rows[row];
    ringColors.push(new THREE.Color(color));
    for(let i=0;i<sides;i++) {
      const angle=i*TAU/sides;
      const radius=1+fold*(Math.cos(angle*3+.8)+.28*Math.sin(angle*5+row*.3));
      positions.push(x+rx*Math.sin(angle)*radius,y,z+rz*Math.cos(angle)*radius);
      uv.push(i/sides,row/(rows.length-1));
    }
    if(!row) continue;
    // Coincident rings split the normals and paint at a material boundary.
    // Both surfaces end on the same edge, with no zero-area joining faces.
    const previous=rows[row-1];
    if(!fold&&!previous[6]&&y===previous[0]&&x===previous[1]&&z===previous[2]&&
       rx===previous[3]&&rz===previous[4]) continue;
    for(let i=0;i<sides;i++) {
      const a=(row-1)*sides+i, b=(row-1)*sides+(i+1)%sides;
      indices.push(a,a+sides,b,b,a+sides,b+sides);
    }
  }
  // Close the nearly flat end rings. The cap shares the boundary normals,
  // giving the fabric or skin a round edge without a separate joint bead.
  for(const end of [0,rows.length-1]) {
    const [y,x,z]=rows[end];
    const center=positions.length/3, start=end*sides;
    positions.push(x,y,z); uv.push(.5,end===0?0:1);
    for(let i=0;i<sides;i++) {
      const a=start+i,b=start+(i+1)%sides;
      if(end===0) indices.push(center,a,b);
      else indices.push(center,b,a);
    }
  }
  const geometry=new THREE.BufferGeometry();
  geometry.setAttribute('position',new THREE.Float32BufferAttribute(positions,3));
  geometry.setAttribute('uv',new THREE.Float32BufferAttribute(uv,2));
  geometry.setIndex(indices);
  geometry.computeVertexNormals();
  p.add(geometry,rows[0][5]);
  const colors=geometry.attributes.color;
  for(let row=0;row<rows.length;row++) {
    const c=ringColors[row];
    for(let i=0;i<sides;i++) colors.setXYZ(row*sides+i,c.r,c.g,c.b);
  }
  colors.setXYZ(rows.length*sides,ringColors[0].r,ringColors[0].g,ringColors[0].b);
  const last=ringColors[ringColors.length-1];
  colors.setXYZ(rows.length*sides+1,last.r,last.g,last.b);
}

function clothShade(color, amount=.20) {
  return new THREE.Color(color).lerp(new THREE.Color(0x283744),amount);
}
function removeProfileBases(p, start, count) {
  for(const geometry of p.geometries.splice(start,count)) geometry.dispose();
}

// Interpolate the section of a garment in its original sculpt coordinates.
function profileRow(rows, y) {
  if(y>=rows[0][0]) return [y,...rows[0].slice(1)];
  for(let i=1;i<rows.length;i++){
    const top=rows[i-1], bottom=rows[i];
    if(y<bottom[0]) continue;
    const t=(top[0]-y)/(top[0]-bottom[0]);
    return [y,...top.slice(1,5).map((v,j)=>THREE.MathUtils.lerp(v,bottom[j+1],t)),
      top[5],THREE.MathUtils.lerp(top[6]||0,bottom[6]||0,t)];
  }
  return [y,...rows[rows.length-1].slice(1)];
}

// Two rings in the same plane make a narrow ledge. Keep each colour
// change on that ledge, so the outward face of the tape has a clean edge.
function stripedProfile(rows,bands) {
  const result=rows.slice();
  for(const [middle,width,color] of bands){
    const top=middle+width/2, bottom=middle-width/2;
    const [,tx,tz,tr,td,coat]=profileRow(rows,top);
    const [,bx,bz,br,bd,lining]=profileRow(rows,bottom);
    for(let i=result.length-1;i>=0;i--){
      if(result[i][0]<=top&&result[i][0]>=bottom)result.splice(i,1);
    }
    result.push(
      [top,tx,tz,tr,td,coat],
      [top,tx,tz,tr,td,color],
      [top-.003,tx,tz,tr+.004,td+.004,color],
      [bottom+.003,bx,bz,br+.004,bd+.004,color],
      [bottom,bx,bz,br,bd,color],
      [bottom,bx,bz,br,bd,lining]
    );
  }
  return result.sort((a,b)=>b[0]-a[0]);
}

function garmentFront(rows,x,y) {
  const [,cx,cz,rx,rz]=profileRow(rows,y);
  const f=Math.min(.995,Math.abs(x-cx)/rx);
  return cz+rz*Math.sqrt(1-f*f);
}

// A fabric appliqué follows the curvature of the jacket beneath it. Subdivide
// the original bevelled shape before wrapping, so its broad faces bend as well.
function bendPanel(p, geometry,color,rows,reference) {
  const points=geometry.attributes.position, index=geometry.index;
  const vertices=[], tex=[], faces=[], lookup=new Map();
  function vertex(x,y,z) {
    const key=[x,y,z].map(v=>Math.round(v*100000)).join(',');
    if(lookup.has(key)) return lookup.get(key);
    const i=vertices.length/3;
    lookup.set(key,i);
    // A small stand-off keeps the cloth visible over the shallow fold ridges.
    vertices.push(x,y,z+garmentFront(rows,x,y)-reference+.012);
    tex.push(x,y);
    return i;
  }
  geometry.computeBoundingBox();
  const bounds=geometry.boundingBox;
  const span=Math.max(bounds.max.x-bounds.min.x,bounds.max.y-bounds.min.y);
  const subdivisions=span>.65?6:span>.30?4:span>.14?2:1;
  for(let t=0;t<index.count;t+=3) {
    const a=index.getX(t),b=index.getX(t+1),c=index.getX(t+2);
    const ax=points.getX(a),ay=points.getY(a),az=points.getZ(a);
    const bx=points.getX(b),by=points.getY(b),bz=points.getZ(b);
    const cx=points.getX(c),cy=points.getY(c),cz=points.getZ(c);
    const grid=[];
    for(let i=0;i<=subdivisions;i++){
      grid.push([]);
      for(let j=0;j<=subdivisions-i;j++){
        const u=i/subdivisions,v=j/subdivisions;
        grid[i].push(vertex(ax+(bx-ax)*u+(cx-ax)*v,
          ay+(by-ay)*u+(cy-ay)*v,az+(bz-az)*u+(cz-az)*v));
      }
    }
    for(let i=0;i<subdivisions;i++)for(let j=0;j<subdivisions-i;j++){
      faces.push(grid[i][j],grid[i+1][j],grid[i][j+1]);
      if(j<subdivisions-i-1) faces.push(grid[i+1][j],grid[i+1][j+1],grid[i][j+1]);
    }
  }
  geometry.dispose();
  const panel=new THREE.BufferGeometry();
  panel.setAttribute('position',new THREE.Float32BufferAttribute(vertices,3));
  panel.setAttribute('uv',new THREE.Float32BufferAttribute(tex,2));
  panel.setIndex(faces);
  panel.computeVertexNormals();
  p.add(panel,color);
}

function wrappedPanel(p,poly,rows,reference,color,x,y,z,points,depth=.045,bevel=.015,rx=0,ry=0,rz=0) {
  poly(color,x,y,z,points,Math.min(.024,depth*.6),Math.min(.008,bevel),rx,ry,rz);
  bendPanel(p,p.geometries.pop(),color,rows,reference);
}

// Hardware keeps its thickness. Place it at the actual triangle of the
// finished garment, not the old depth of the unbent drawing.
function facing(geometry) {
  const surface=new THREE.Mesh(geometry);
  const ray=new THREE.Raycaster(V(0,0,2),V(0,0,-1));
  return (x,y)=>{
    ray.ray.origin.set(x,y,2);
    const hit=ray.intersectObject(surface,false)[0];
    if(!hit)throw new Error('Fitting outside its panel at '+x+', '+y);
    return hit.point.z;
  };
}

function stitchedLines(x,y,z,dx,dy) {
  const lines=[];
  const stroke=(ax,ay,bx,by)=>{
    const line=new THREE.LineCurve3(V(ax,ay,z),V(bx,by,z));
    lines.push(new THREE.TubeGeometry(line,Math.ceil(Math.hypot(bx-ax,by-ay)/.003),.009,8,false));
  };
  stroke(x-dx/2,y-dy/2,x+dx/2,y+dy/2);
  for(const f of [-.33,0,.33]) {
    const cx=x+dx*f, cy=y+dy*f;
    stroke(cx-.011,cy+.024,cx+.011,cy-.024);
  }
  return lines;
}

function markRay(ray,x,y,z) {
  const radius=Math.hypot(x,z), dx=x/radius, dz=z/radius;
  ray.ray.origin.set(dx*2,y,dz*2);
  ray.ray.direction.set(-dx,0,-dz);
}

// Fit a complete row of stitches to the triangulated surface before moving
// any vertices. A narrow thread retains its relief, with its base in contact.
function fitMarks(geometries,depth,relief,surfaces,ray) {
  const projected=[];
  for(const geometry of geometries) {
    const points=geometry.attributes.position, mapped=[];
    for(let i=0;i<points.count;i++) {
      markRay(ray,points.getX(i),points.getY(i),depth);
      const hit=ray.intersectObjects(surfaces,false)[0];
      if(!hit)return false;
      const offset=.001+(points.getZ(i)-depth)*relief;
      mapped.push(hit.point.addScaledVector(ray.ray.direction,-offset));
    }
    projected.push(mapped);
  }
  for(let j=0;j<geometries.length;j++) {
    const geometry=geometries[j], points=geometry.attributes.position;
    projected[j].forEach((v,i)=>points.setXYZ(i,v.x,v.y,v.z));
    points.needsUpdate=true;
    geometry.computeVertexNormals();
  }
  return true;
}

// The boiler's faceplate carries the dial, louvres, bolts and steam pipes.
// Nothing on this rigid shell should be seated against a fabric profile.
function boiler(p,d){
  const dark=0x414e58, brass=d.trim;
  p.box(0x424d5b,0,1.08,-.024,1.18,.59,.61);
  p.ball(0x79858a,0,1.33,-.022,.62,.174,.337);
  p.box(0x363844,0,.785,.007,.80,.098,.42);
  for(const side of [-1,1]){
    p.box(side<0?0x82999b:0x69767f,side*.325,1.098,.293,.432,.445,.099);
    for(let i=0;i<3;i++)p.box(0xe3b049,side*.333,.984+i*.11,.346,.292,.045,.024,-side*.32);
    for(const y of [.908,1.288])bolt(p,side*.507,y,.343,brass,.041);
    p.cyl(0x4e5a5f,side*.46,1.3,-.32,.087,.105,.36);
    p.cyl(0x9a7a5b,side*.46,1.48,-.32,.12,.12,.058);
    p.ball(0x252f40,side*.46,1.51,-.32,.07,.023,.07);
    p.rod(brass,[side*.39,1.345,.22],[side*.39,1.485,.16],.054);
    p.ball(0xb87832,side*.39,1.479,.16,.055,.038,.055);
  }
  p.box(0x534d54,0,1.09,.322,.26,.43,.112);
  p.cyl(dark,0,1.12,.390,.111,.118,.084,Math.PI/2);
  p.ring(brass,0,1.12,.416,.112,.027);
  p.ball(0xea7940,0,1.12,.426,.086,.086,.036);
  p.ball(0xffd06d,0,1.12,.453,.048,.048,.013);
  p.ring(0xe3ac4b,0,1.44,-.025,.32,.041,Math.PI/2);
}

function dressOfficer(p,d,rows){
  const ball=p.ball.bind(p),tube=p.tube.bind(p),gem=p.gem.bind(p);
  const w=d.wide;
  let tentacle;
  p.ball=(color,x,y,z,...args)=>{
    if(color===d.trim && y<1.2 && z>.2){
      // Buttons on the two curved lapels.
      z=garmentFront(rows,x,y)+.034;
    }
    if(color===0x91aeb2){
      const t=Math.round((y-.29)/.07);
      const at=tentacle.getPoint(.38+.155*t);
      x=at.x; y=at.y; z=at.z+.056;
    }
    ball(color,x,y,z,...args);
  };
  p.tube=(color,points,r,n)=>{
    if(color===d.skin && points.length===5){
      tentacle=new THREE.CatmullRomCurve3(points.map(pt=>V(...pt)));
    }
    if(color===d.trim && points.length===4 && points[0][0]<0){
      points=[[-.23*w,1.275],[-.16*w,1.154],[0,1.089],[.1*w,1.103],[.20*w,1.207]].map(
        ([x,y],i)=>[x,y,garmentFront(rows,x,y)+([.026,.064,.077,.065,.030][i])]);
    } else if(color===d.trim && points[0][1]===1.34){
      points=points.map(([x,y],i)=>[x,y,garmentFront(rows,x,y)+(i===0||i===3?.023:.052)]);
    }
    tube(color,points,r,n);
  };
  p.gem=(color,x,y,z,...args)=>{
    if(color===0xdb6d8f) z=garmentFront(rows,0,1.089)+.078;
    if(color===0xf8d882) z=garmentFront(rows,x,y)+.044;
    gem(color,x,y,z,...args);
  };
}

function trousersColor(id,d) {
  return ['bomba','mineiro','bruto','mergulhador','marujo'].includes(id)?0x55626e:d.coat;
}

const costumeTorso=torso;
torso=function(p,id,d) {
  if(d.robot){boiler(p,d);return;}
  const start=p.geometries.length;
  const w=d.wide, big=d.big;
  const shoulder=(big?.38:.308)*w, chest=(big?.385:.305)*w;
  const depth=big?.29:.21, waist=big?.285:.264;
  const dark=clothShade(d.coat,.26);
  const hips=trousersColor(id,d);
  const strong=id==='bruto',beltY=strong?.90:big?.76:.83;
  const beltZ=strong?.055:-.006, beltDepth=strong?.326:.232, beltScale=strong?1.05:1;
  const rows=[
    [1.49,0,-.02,.115*d.head,.103,d.coat],
    [1.445,0,-.024,shoulder*.64,depth*.72,d.coat],
    [1.385,0,-.031,shoulder*.96,depth*.91,d.coat,.023],
    [1.285,0,-.021,shoulder,depth,d.coat,.025],
    [1.15,0,-.016,chest,depth,d.coat,.018],
    [1.01,0,-.013,chest*.92,depth*.91,d.coat,.037],
    [beltY+.09,0,strong?.027:-.010,waist*w,strong?.258:Math.min(.212,depth*.87),dark,.032],
    [beltY+.054,0,beltZ,.321*w*beltScale,beltDepth*.897,dark,.018],
    [beltY+.042,0,beltZ,.349*w*beltScale,beltDepth*.966,0x453748],
    [beltY+.025,0,beltZ,.357*w*beltScale,beltDepth,0x382e42],
    [beltY-.035,0,beltZ,.353*w*beltScale,beltDepth*.991,0x382e42],
    [beltY-.053,0,beltZ-.003,.327*w*beltScale,beltDepth*.935,0x453748],
    [beltY-.073,0,strong?.035:-.012,.300*w,strong?.255:.198,hips,.028],
    [.67,0,-.013,.260*w,.173,hips,.022],
    [.61,0,-.014,.128*w,.095,hips],
    [.60,0,-.014,.065*w,.05,hips],
  ];
  if(id==='ninja'){
    // Turn the sash all the way around the waist. Its folded edges and knot
    // replace the standard leather belt, buckle and front keepers.
    const fold=clothShade(d.trim,.035);
    rows.splice(6,7,
      [.978,0,-.012,.286*w,.183,d.coat],
      [.961,0,-.010,.309*w,.197,d.coat],
      [.961,0,-.010,.309*w,.197,fold],
      [.952,0,-.008,.346*w,.225,d.trim],
      [.929,0,-.006,.344*w,.224,d.trim],
      [.905,0,-.005,.356*w,.233,fold],
      [.870,0,-.005,.369*w,.244,d.trim],
      [.830,0,-.006,.371*w,.240,d.trim],
      [.813,0,-.009,.349*w,.224,fold],
      [.813,0,-.009,.349*w,.224,hips],
      [.789,0,-.012,.307*w,.201,hips]
    );
  }
  const inlay=id==='geada'?{}:null;
  if(d.robe){
    // The skirt flares from the waist. Give the shorter robe more depth
    // over the bent knees and turn its hem just above the ankle hardware.
    const skirt=(y,r,z,fold,color=d.coat)=>[y,0,-.014,r*w,z, color,fold];
    rows.splice(6,rows.length-6,
      skirt(.99,.266,.225,.015),
      skirt(.92,.264,.26*w,.024),
      skirt(.86,.285,.285*w,.025),
      skirt(.74,.318,.318*w,.020));
    if(id==='geada'){
      rows.push(
        [.61,0,-.004,.372*w,.365,d.coat,.014],
        [.47,0,.009,.424*w,.411,d.coat,.012],
        [.35,0,.014,.449*w,.439,d.coat,.010],
        [.324,0,.015,.452*w,.443,clothShade(d.coat,.11),.009],
        [.305,0,.015,.449*w,.440,clothShade(d.coat,.24),.009]);
    }else{
      const hem=.52*w;
      rows.push(
        skirt(.60,.361,.361*w,.023),
        [.46,0,-.014,hem*.87,hem*.87,d.coat,.020],
        [.32,0,-.014,hem*.985,hem*.985,d.coat,.018],
        [.286,0,-.014,hem,hem,clothShade(d.coat,.11),.018],
        [.270,0,-.014,hem*.993,hem*.993,clothShade(d.coat,.24),.018]);
    }
    const cylinder=p.cyl.bind(p),tube=p.tube.bind(p),gem=p.gem.bind(p);
    p.gem=(c,x,y,z,...size)=>{
      // The short secondary ice points sat inside the articulated sleeve.
      // Keep the high crystal fans behind the shoulders.
      if(id==='geada'&&c===d.trim&&y===1.26)return;
      // Fit the clasp to the new chest contour under the robe panel.
      gem(c,x,y,x===0&&y===1.16?garmentFront(rows,x,y)+.033:z,...size);
    };
    p.cyl=(color,x,y,z,...args)=>{
      if(color===d.coat&&y===.63)return;
      cylinder(color,x,y,z,...args);
    };
    p.tube=(color,points,r,n)=>{
      // The front braid follows the cloth panel rather than cutting through
      // the old straight-sided cone.
      if(color===d.trim&&points.length===5&&points[0][1]===.35){
        if(inlay){
          inlay.braid=points;
          return;
        }
        points=points.map(([x,y])=>[x,y,garmentFront(rows,x,y)+.040]);
      }
      tube(color,points,r,n);
    };
  }
  // The turned neckline rises from the same shoulder profile. Keep the
  // lower edge above the lapels, clear of the jaw when the head tilts.
  if(!big&&!d.wings&&!['mergulhador','bomba'].includes(id)){
    const piping=clothShade(d.coat,.31);
    rows.splice(1,0,
      [1.475,0,-.020,.143*d.head,.121,piping],
      [1.455,0,-.023,shoulder*.58,depth*.68,piping],
      [1.455,0,-.023,shoulder*.58,depth*.68,d.coat]
    );
  }
  const poly=p.poly.bind(p), reference=big?.29:.217;
  const wrap=(...args)=>wrappedPanel(p,poly,rows,reference,...args);
  if(id==='sprinter'){
    // Both trucks and the four wheels follow the tilt of the skateboard.
    const ball=p.ball.bind(p);
    p.ball=(color,...args)=>{if(color!==0xb9b1a0) ball(color,...args);};
  }
  if(id==='cuspidor'){
    const ball=p.ball.bind(p),tube=p.tube.bind(p);
    p.ball=(color,x,y,z,...args)=>{
      if(color===0xb2d850) z=garmentFront(rows,x,y)+.029;
      ball(color,x,y,z,...args);
    };
    p.tube=(color,points,r,n)=>{
      if(color===0x4b4659){
        // Keep the two tank hoses on the back of the jacket. Their terminal
        // clamps stay on the torso while the shoulders articulate freely.
        const side=Math.sign(points[0][0]),x=side*.135,y=1.405;
        const [,cx,cz,rx,rz]=profileRow(rows,y);
        const z=cz-rz*Math.sqrt(Math.max(.01,1-((x-cx)/rx)**2));
        points=[[side*.18,1.43,-.23],[side*.154,1.47,-.209],
          [side*.135,1.463,-.153],[x,y,z-.013]];
        r=.026;
        ball(0x52636a,x,y,z-.012,.033,.034,.025);
      }
      tube(color,points,r,n);
    };
  }
  if(strong){
    const ball=p.ball.bind(p),tube=p.tube.bind(p);
    p.ball=(color,x,y,z,...args)=>{
      if(color===d.skin&&y===1.12&&z===.253){y=1.14;args[1]=.285;}
      ball(color,x,y,z,...args);
    };
    p.tube=(color,points,r,n)=>{
      if(color===0x3e596a){
        const side=Math.sign(points[0][0]);
        points=points.slice(0,-1).concat([[side*.19*w,beltY-.015,.355]]);
      }
      tube(color,points,r,n);
    };
  }
  const officer=id==='capitao'||id==='almirante';
  if(officer) dressOfficer(p,d,rows);
  const conform=new Set(['sprinter','cuspidor','medico','roqueiro','ninja','capitao','almirante',
    'apicultor','maquinista','ferreiro','cartografo','ilusionista','zelador','faroleiro']);
  // Only garment panels are bent. Cylinders, harnesses, equipment and the
  // robe/armor pieces retain their original three-dimensional construction.
  p.poly=(...args)=>{
    const [,x,y,z]=args;
    if(id==='arqueiro'&&y===1.20&&z===.225) return;
    if(id==='ninja'&&y===.89&&z===.238)return;
    // The knotted end is free below the sash. Wrapping it to the narrow
    // hip profile would tuck it into the thigh and out the other side.
    if(id==='ninja'&&y===.87&&z===.24){poly(...args);return;}
    if(d.robe&&y===.71&&z===.325){
      if(inlay)inlay.color=args[0];
      else wrappedPanel(p,poly,rows,.325,...args);
      return;
    }
    if(officer && y===1.365) args[3]+=.026;
    if(conform.has(id)&&y>.8&&y<1.42&&z>.19) wrap(...args);
    else poly(...args);
  };
  if(id==='arqueiro'){
    const tube=p.tube.bind(p), box=p.box.bind(p);
    p.tube=(color,points,r,n)=>{
      if(color===0x6d583f){
        points=Array.from({length:12},(_,i)=>{
          const x=-.232+i*.041, y=1.379-i*.048;
          return [x,y,garmentFront(rows,x,y)+.036];
        });
      }
      tube(color,points,r,n);
    };
    p.box=(color,x,y,z,...args)=>box(color,x,y,z===.289?garmentFront(rows,x,y)+.073:z,...args);
  }
  if(id==='ninja'){
    const ball=p.ball.bind(p);
    p.ball=(color,x,y,z,...size)=>ball(color,x,y,y===.89?garmentFront(rows,x,y)+.027:z,...size);
  }
  if(id==='roqueiro'){
    const tube=p.tube.bind(p),gem=p.gem.bind(p);
    // The right-handed bass hangs from the musician's physical left shoulder.
    p.tube=(color,points,r,n)=>{
      if(color===0xd4c2b8) points=points.map(([x,y,z])=>[-x,y,z]);
      tube(color,points,r,n);
    };
    // Seat the three studs on each curved lapel; the first stud on the
    // instrument side rests on the strap that crosses the lapel.
    p.gem=(color,x,y,z,...size)=>{
      if(color===STEEL&&z===.239){
        const row=Math.round((1.36-y)/.046);
        z=(x<0?[.163,.155,.105]:[.258,.161,.102])[row];
      }
      gem(color,x,y,z,...size);
    };
  }
  if(id==='maquinista'||id==='apicultor'){
    const tube=p.tube.bind(p);
    p.tube=(color,points,r,segments)=>{
      if(color===0x8ca3a2) points=points.map(([x,y])=>[x,y,garmentFront(rows,x,y)+.049]);
      if(color===0x665448){
        const side=Math.sign(points[0][0]);
        // Turn the strap over the shoulder before it reaches the front panel.
        points=[[side*.20*w,1.438,.034],[side*.205*w,1.392,.113],...points.slice(1)];
      }
      tube(color,points,r,segments);
    };
  }
  if(id==='cartografo'){
    const cylinder=p.cyl.bind(p), ring=p.ring.bind(p);
    p.cyl=(color,x,y,z,...args)=>{
      // The roster supplied -.19 as a radial segment count; that created
      // an empty mesh inside the visible strap. It is the roll's Z rotation.
      if(color===0xd8bd8b) cylinder(color,x,y,-.31,.12,.115,.61,0,-.19,12);
      else cylinder(color,x,y,z,...args);
    };
    p.ring=(color,x,y,z,...args)=>ring(color,color===0x785b4c?.172:x,y,color===0x785b4c?-.31:z,...args);
  }
  // Keep the source stitch layout, but wait until the old body has been
  // replaced to place the seams on the finished garment.
  const previousStitch=stitch, seams=[];
  stitch=(model,...args)=>seams.push(args);
  try {
    costumeTorso(p,id,d);
  } finally {
    stitch=previousStitch;
  }
  delete p.poly;
  if(officer){delete p.ball;delete p.gem;delete p.tube;}
  if(id==='cuspidor'||strong){delete p.ball;delete p.tube;}
  if(d.robe){delete p.cyl;delete p.tube;delete p.gem;}
  if(id==='ninja')delete p.ball;
  if(id==='mineiro'){
    // Continuous clips underneath the three rows of metal clasps.
    for(const s of [-1,1])p.box(0x564946,s*.16,.90,.226,.116,.254,.094);
  }
  if(id==='escudo')p.box(0x53616d,0,.946,.216,.28,.154,.068);
  if(id==='maquinista'||id==='apicultor'||id==='arqueiro'||id==='roqueiro') delete p.tube;
  if(id==='roqueiro') delete p.gem;
  if(id==='arqueiro') delete p.box;
  if(id==='sprinter'){
    delete p.ball;
    const wheel=(x,y,z)=>[x*Math.cos(.30)+y*Math.sin(.30),1.11+y*Math.cos(.30)-x*Math.sin(.30),z];
    for(const h of [-.20,.20]){
      p.rod(STEEL,wheel(-.113,h,-.272),wheel(.113,h,-.272),.017);
      for(const s of [-1,1])p.ball(0xb9b1a0,...wheel(s*.115,h,-.276),.042,.043,.038);
    }
  }
  if(id==='cartografo'){
    delete p.cyl;
    delete p.ring;
  }
  if(id==='marujo') removeProfileBases(p,start+7,7);
  // The original torso starts with three stacked spheres, the neck and the
  // belt (whose two buckle components follow). Retain the neck and hardware.
  if(strong){
    // Retain the buckle on the new raised, broader belt.
    const rise=beltY-.76,depth=beltZ+beltDepth-.225;
    for(const geometry of p.geometries.slice(start+5,start+7))geometry.translate(0,rise,depth);
  }
  removeProfileBases(p,start+4,d.robe||id==='ninja'?3:1);
  removeProfileBases(p,start,3);
  const garmentStart=p.geometries.length;
  if(id==='marujo'){
    const stripes=stripedProfile(rows,[[1.24,.030,0xe5d8b6],[1.12,.030,0xe5d8b6],
      [1.00,.030,0xe5d8b6]]);
    uniformProfile(p,stripes,20);
    // Narrow sailor collar and tied neckerchief. Each part follows the front
    // of the jersey; the collar also folds over the neckline at the shoulder.
    for(const s of [-1,1]){
      const x=s*.214*w;
      p.ball(d.trim,x,.948,garmentFront(rows,x,.948),.032,.032,.024);
      wrap(0xe6dab9,s*.075,1.34,.215,[[s*.015,.107],[s*.142,.052],
        [s*.120,-.012],[-s*.063,-.142],[-s*.10,-.116]],.021,.007);
    }
    wrap(0xc36b58,0,1.21,.247,[[-.038,.048],[.039,.048],[.030,-.022],[-.025,-.022]],.025,.008);
    wrap(0xaf6252,0,1.115,.240,[[-.033,.078],[.021,.078],[.065,-.099],
      [.004,-.071],[-.066,-.115]],.019,.006);
  } else {
    if(d.robe){
      uniformProfile(p,rows,32);
      if(inlay) frostInlay(p,d,rows,p.geometries[garmentStart],32,inlay);
    }else if(id==='ninja') uniformProfile(p,rows,32);
    else uniformProfile(p,rows,18);
    if(id==='arqueiro'){
      // Two pieces of a fitted hunting jerkin meet beneath the existing
      // quiver sling. Leave the central space between them for the closure.
      for(const sign of [-1,1]){
        wrap(0x647b5f,sign*.13,1.15,.218,[[sign*.0,.203],[sign*.095,.155],
          [sign*.09,-.205],[-sign*.08,-.208],[-sign*.09,.142]],.017,.004);
        const x=sign*.037;
        p.tube(0x3d594e,[[x,1.32,garmentFront(rows,x,1.32)+.021],
          [x,1.13,garmentFront(rows,x,1.13)+.021],
          [x,1.01,garmentFront(rows,x,1.01)+.021]],.007,6);
      }
    }
  }
  finishGarment(p,id,d,rows,p.geometries[garmentStart],beltY);
  if(seams.length) {
    const surfaces=p.geometries.slice(start).map(g=>new THREE.Mesh(g));
    const ray=new THREE.Raycaster();
    for(const [x,y,z,dx,dy,color] of seams) {
      if(id==='ninja'&&y===.96)continue;
      const lines=stitchedLines(x,y,z,dx,dy);
      markRay(ray,x,y,z);
      const candidates=new Set(ray.intersectObjects(surfaces,false).map(hit=>hit.object));
      // A seam belongs to a single garment panel or to the bare skin of the
      // Bruto. Do not stretch it over the edge of a pocket or across a strap.
      const surface=[...candidates].find(mesh=>fitMarks(lines,z,.7,[mesh],ray));
      if(!surface)throw new Error('Missing fabric for stitch on '+id);
      for(const geometry of lines)p.add(geometry,color);
    }
  }
};

function hunterHood(p,d) {
  const cloth=0x45665e, rim=0x9f9762;
  const rows=[
    [.615,-.03,.025,.018,.50],
    [.562,-.039,.138,.115,.63],
    [.482,-.044,.236,.181,.72],
    [.389,-.038,.322,.247,.89],
    [.288,-.029,.354,.261,1.01],
    [.192,-.023,.354,.267,1.07],
    [.085,-.028,.322,.251,1.11],
    [-.035,-.052,.281,.218,1.16],
  ];
  const count=16, vertices=[], uv=[], indices=[], edge=[];
  for(let i=0;i<rows.length;i++){
    const [y,z,rx,rz,opening]=rows[i];
    for(let j=0;j<=count;j++){
      const a=opening+(TAU-2*opening)*j/count;
      vertices.push(Math.sin(a)*rx*d.head,y,z+Math.cos(a)*rz);
      uv.push(j/count,i/(rows.length-1));
      if(i&&j<count){
        const a=(i-1)*(count+1)+j,b=a+1;
        indices.push(a,a+count+1,b,b,a+count+1,b+count+1);
      }
    }
    edge.push([Math.sin(opening)*rx*d.head,y,z+Math.cos(opening)*rz]);
  }
  const geometry=new THREE.BufferGeometry();
  geometry.setAttribute('position',new THREE.Float32BufferAttribute(vertices,3));
  geometry.setAttribute('uv',new THREE.Float32BufferAttribute(uv,2));
  geometry.setIndex(indices);
  geometry.computeVertexNormals();
  p.add(geometry,cloth);
  const opening=edge.slice().reverse().concat(edge.map(([x,y,z])=>[-x,y,z]));
  p.tube(rim,opening,.020,20);
  // Fasten the hood at the side. Its old cord ran in front of the cheeks.
  for(const side of [-1,1]){
    const [x,y,z]=edge[5];
    p.ball(0x755033,side*x,y,z,.035,.045,.026);
    p.ball(d.trim,side*x,y,z+.021,.019,.021,.010);
  }
  // Curve the quill around the hood and build both vanes on its spine.
  const quill=[[.266,.268,.084],[.329,.337,.037],[.373,.423,.015],
    [.433,.510,.007],[.475,.604,.002]];
  p.ball(0x694c33,.303,.329,.041,.042,.041,.029);
  p.ball(d.trim,.308,.334,.064,.023,.024,.010);
  p.tube(0x865533,quill,.012,14);
  for(const side of [-1,1]){
    const points=[[0,-.095],[side*.045,-.045],[side*.050,.009],
      [side*.021,.004],[side*.050,.034],[side*.035,.086],
      [0,.141],[0,.03]];
    p.poly(side>0?0xe7ad47:0xf6d484,.416,.496,.009,points,.009,.002,0,0,-.50);
  }
  p.tube(0xc78239,quill.slice(2).map(([x,y,z])=>[x,y,z+.007]),.006,8);
}

function engineerCap(p,d) {
  uniformProfile(p,[
    [.507,0,-.018,.13,.109,0x647e8c],
    [.494,0,-.018,.242,.205,0x647e8c],
    [.472,0,-.018,.294,.236,0x536c80],
    [.426,0,-.018,.330,.269,0x536c80],
    [.402,0,-.018,.339,.276,0x415d78],
    [.395,0,-.018,.336,.272,0x415d78],
    [.395,0,-.018,.336,.272,0x253d58],
    [.380,0,-.018,.332,.269,0x253d58],
    [.353,0,-.018,.310,.246,0x253d58],
    [.343,0,-.018,.253,.205,0x253d58],
  ],28);
  const crown=facing(p.geometries.at(-1));
  p.poly(0x303c4d,0,.352,.225,[[-.29,.02],[-.25,.100],[-.14,.155],
    [0,.17],[.14,.155],[.25,.100],[.29,.02],[.21,-.065],[-.21,-.065]],
    .026,.013,Math.PI/2);
  // Follow the crown facets so the piping stays seated along both panels.
  for(const side of [-1,1]){
    for(const width of [.15,.22]){
      const points=Array.from({length:5},(_,i)=>{
        const x=side*width*(1-i*.034), y=.406+i*.017;
        return [x,y,crown(x,y)+.002];
      });
      p.tube(0x9fb9c0,points,.007,7);
    }
  }
  p.poly(d.trim,0,.418,.255,[[-.060,-.033],[.060,-.033],[.060,.027],[0,.045],[-.060,.027]],.018,.009);
  p.ring(0x8b6450,0,.419,.273,.027,.009);
  // Brass badge rail follows the front of the cap, clear of the jaw.
  p.rod(d.trim,[-.083,.386,.251],[.083,.386,.251],.011);
}

// Split the skin triangles along the sides of each stroke. Both halves
// share the exact edge and interpolated normals. There is no decal, tube
// or depth bias that can leave a shadow or a sliver outside the cheek.
function paintCheek(skin,x,y,z,dx,dy,color) {
  const radius=Math.hypot(x,z), nx=x/radius, nz=z/radius;
  const ink=new THREE.Color(color);
  const strokes=[];
  function line(u,v,a,b,half) {
    const length=Math.hypot(a,b), c=a/length,s=b/length;
    strokes.push([[c,s,length*.5],[-c,-s,length*.5],[-s,c,half],[s,-c,half]]
      .map(([i,j,h])=>p=>h-i*(p.u-u)-j*(p.v-v)));
  }
  const du=dx*nz;
  line(0,0,du,dy,.0056);
  for(const t of [-.32,0,.32]) line(t*du,t*dy,-dy*.35,du*.35,.0046);
  const mix=(a,b,t)=>({
    u:a.u+(b.u-a.u)*t,v:a.v+(b.v-a.v)*t,
    p:a.p.clone().lerp(b.p,t),n:a.n.clone().lerp(b.n,t),
    uv:a.uv.clone().lerp(b.uv,t),c:a.c.clone().lerp(b.c,t)
  });
  function cut(polygon,distance) {
    const inside=[],outside=[];
    let a=polygon[polygon.length-1],da=distance(a);
    for(const b of polygon){
      const db=distance(b);
      if((da<0)!==(db<0)){
        const split=mix(a,b,da/(da-db));
        inside.push(split);outside.push(split);
      }
      (db<0?outside:inside).push(b);
      a=b;da=db;
    }
    return [inside,outside];
  }
  let painted=0;
  for(const g of skin) {
    const attrs=g.attributes, indices=g.index.array;
    const points=[],normals=[],uvs=[],colors=[];
    const pointsIn=Array.from({length:attrs.position.count},(_,i)=>{
      const p=new THREE.Vector3().fromBufferAttribute(attrs.position,i);
      return {p,u:p.x*nz-p.z*nx,v:p.y-y,n:new THREE.Vector3().fromBufferAttribute(attrs.normal,i),
        uv:new THREE.Vector2().fromBufferAttribute(attrs.uv,i),c:new THREE.Color().fromBufferAttribute(attrs.color,i)};
    });
    const triangles=(poly,mark=false)=>{
      for(let j=1;j<poly.length-1;j++){
        for(const v of [poly[0],poly[j],poly[j+1]]){
          points.push(v.p.x,v.p.y,v.p.z);
          const n=v.n.clone().normalize();
          normals.push(n.x,n.y,n.z);
          uvs.push(v.uv.x,v.uv.y);
          const c=mark?ink:v.c;
          colors.push(c.r,c.g,c.b);
        }
        if(mark)painted++;
      }
    };
    const prior=painted;
    for(let i=0;i<indices.length;i+=3){
      const tri=[pointsIn[indices[i]],pointsIn[indices[i+1]],pointsIn[indices[i+2]]];
      if(tri.every(a=>a.p.x*nx+a.p.z*nz<.11) || ['u','v'].some(axis=>
        tri.every(a=>a[axis]<-.065)||tri.every(a=>a[axis]>.065))){
        triangles(tri);
        continue;
      }
      let rest=[tri];
      for(const planes of strokes){
        const next=[];
        for(let poly of rest){
          if(planes.some(plane=>poly.every(v=>plane(v)<0))){next.push(poly);continue;}
          for(const plane of planes){
            const [inside,outside]=cut(poly,plane);
            if(outside.length>=3)next.push(outside);
            poly=inside;
            if(poly.length<3)break;
          }
          if(poly.length>=3)triangles(poly,true);
        }
        rest=next;
      }
      for(const poly of rest)triangles(poly);
    }
    if(prior===painted)continue;
    g.setIndex(Array.from({length:points.length/3},(_,i)=>i));
    for(const [name,array,size] of [['position',points,3],['normal',normals,3],['uv',uvs,2],['color',colors,3]])
      g.setAttribute(name,new THREE.Float32BufferAttribute(array,size));
  }
  if(!painted)throw new Error('Missing cheek for facial mark');
}

// Offset the hollow towards the jaw and blend a shallow crescent into the
// upper cartilage. The smaller lower lobe carries the sailor's earring.
sculptEar=function(p,d,x,y,side){
  const shadow=new THREE.Color(d.skin).lerp(new THREE.Color(d.shade),.73);
  const rim=new THREE.Color(d.skin).lerp(new THREE.Color(0xe4d6be),.08);
  const sides=20;
  uniformProfile(p,[
    [.039,-.015*side,.009,.012,.018,shadow],
    [.041,-.014*side,.007,.025,.035,shadow],
    [.045,-.010*side,.002,.036,.051,d.skin],
    [.045,-.004*side,-.003,.044,.066,shadow],
    [.052,.001*side,-.009,.052,.076,d.skin],
    [.056,.003*side,-.008,.064,.091,rim],
    [.041,.002*side,-.004,.079,.112,d.skin],
    [.010,0,0,.086,.123,d.skin],
    [-.036,0,0,.075,.106,d.skin],
    [-.066,0,0,.046,.062,d.skin],
    [-.075,0,0,.019,.024,d.shade],
  ],sides);
  const ear=p.geometries.at(-1), points=ear.attributes.position;
  for(let i=0;i<sides;i++){
    const a=TAU*i/sides;
    const fold=.5+.5*(side*.80*Math.sin(a)-.60*Math.cos(a));
    points.setY(2*sides+i,.043+.009*fold);
    points.setY(3*sides+i,.046-.005*fold);
  }
  ear.computeVertexNormals();
  ear.scale(d.head,1,1).rotateX(Math.PI/2)
    .rotateY(side*.20).rotateZ(-side*.23).translate(x,y,-.018);
};

// Keep the authored angle and joint centre. The thick inner end hugs the
// bridge, while the arch sweeps back to a point over the temple.
function sculptBrow(p,id,color,x,y,z,width,height,depth,tilt){
  const side=Math.sign(x);
  const arch=['bomba','medico','marujo'].includes(id)?.020:
    ['ninja','ferreiro','mergulhador'].includes(id)?.006:.013;
  const top=new THREE.Color(color).lerp(new THREE.Color(0x9c9ba9),.095);
  const under=new THREE.Color(color).multiplyScalar(.59);
  const rows=[];
  for(const [t,r] of [[.99,.09],[.91,.36],[.72,.63],[.42,.83],[.08,.94],
    [-.29,1],[-.57,1],[-.76,.89],[-.87,.62],[-.91,.23]]){
    const rise=arch*(1-(t-.08)**2)-.004;
    const sweep=.012-.094*Math.max(0,t)**2-.010*t;
    rows.push([width*t,-side*rise,sweep,height*r,depth*r,color]);
  }
  const sides=10;
  uniformProfile(p,rows,sides);
  const shape=p.geometries.at(-1);
  shape.rotateZ(tilt-side*Math.PI/2).translate(x,y,z);
  const paint=shape.attributes.color;
  for(let i=0;i<rows.length*sides;i++){
    const light=.5-.5*side*Math.sin(TAU*(i%sides)/sides);
    const tone=under.clone().lerp(top,light);
    paint.setXYZ(i,tone.r,tone.g,tone.b);
  }
}

// The soft amber edge and the shadow under the brow travel with the lid
// when it blinks. Use the globe's own normals, leaving the iris and glints free.
function shadeEye(globe){
  const {normal,color}=globe.attributes;
  const amber=new THREE.Color(0xdd882d);
  const c=new THREE.Color();
  for(let i=0;i<normal.count;i++){
    const edge=THREE.MathUtils.smoothstep(normal.getZ(i),.10,.52);
    const shadow=THREE.MathUtils.smoothstep(normal.getY(i),.27,.91);
    c.fromBufferAttribute(color,i).lerp(amber,.64*(1-edge)).multiplyScalar(1-.42*shadow);
    color.setXYZ(i,c.r,c.g,c.b);
  }
}

function articulatedHead(add,id,d,hip){
  const features=[];
  add('head',[0,1.55-hip,.028],p=>{
    p.feature=(name,x,y,z)=>{
      const part=new Sculpture();
      const side=x<0?'left':'right';
      const joint=name==='bite'?name:name+'-'+side;
      features.push(['expression-'+joint,[x,y,z],part]);
      if(name==='ridge')part.ball=(...args)=>sculptBrow(part,id,...args);
      return part;
    };
    face(p,id,d);
    headgear(p,id,d);
  });
  if(features.length!==(expressions[id].mouth?5:4))throw new Error('Missing facial joints for '+id);
  for(const [name,pivot,part] of features){
    if(name.startsWith('expression-lid'))shadeEye(part.geometries[0]);
    add(name,pivot,p=>p.geometries.push(...part.geometries),'head',pivot);
  }
}

// Desktop mouths are a sculpted lip and inner gum over the face surface.
// Teeth rise from the same arc as the gums and never extend sideways beyond
// the aperture. All pieces enter the existing articulated bite together.
sculptMouth=function(p,id,d,expr){
  if(!expr.mouth)return;
  const [x,y,w,h,tilt]=expr.mouth,s=d.head;
  const cx=x*s,rx=w*s,ry=h,cos=Math.cos(tilt),sin=Math.sin(tilt);
  const skin=p.geometries.slice(0,3).map(geometry=>new THREE.Mesh(geometry));
  const ray=new THREE.Raycaster(V(0,0,2),V(0,0,-1));
  // Cache samples shared by the lip, teeth and gums. At the extreme edge
  // of a very open mouth, extend the supporting skin from its closest point.
  const fitted=new Map();
  function surface(u,v,offset){
    const px=cx+rx*u*cos-ry*v*sin,py=y+rx*u*sin+ry*v*cos;
    const key=u.toFixed(5)+','+v.toFixed(5);
    if(!fitted.has(key)){
      let z=.224;
      for(let r=1;r>=.29;r-=.07){
        ray.ray.origin.set(cx+(px-cx)*r,y+(py-y)*r,2);
        const hit=ray.intersectObjects(skin,false)[0];
        if(hit){z=hit.point.z;break;}
      }
      fitted.set(key,z);
    }
    return [px,py,fitted.get(key)+offset];
  }
  function mesh(positions,uv,indices,colors){
    const g=new THREE.BufferGeometry();
    g.setAttribute('position',new THREE.Float32BufferAttribute(positions,3));
    g.setAttribute('uv',new THREE.Float32BufferAttribute(uv,2));
    g.setIndex(indices);g.computeVertexNormals();
    p.add(g,0xffffff);
    g.setAttribute('color',new THREE.Float32BufferAttribute(colors,3));
  }
  const shade=new THREE.Color(d.shade),skinColor=new THREE.Color(d.skin);
  const lip=skinColor.clone().lerp(shade,.70);
  const gum=shade.clone().lerp(new THREE.Color(0x9e626c),.53);
  const cavity=new THREE.Color(0x20232c);
  const depth=.023+Math.min(.013,h*.11);
  const rings=[
    [.26,.006,cavity], [.56,.008,cavity], [.74,.010,cavity],
    [.81,.013,shade.clone().lerp(gum,.60)], [.88,depth*.72,gum],
    [.95,depth*.91,lip], [1.00,depth,lip],
    [1.064,depth*.58,skinColor.clone().lerp(shade,.48)],
    [1.16,-.010,skinColor],
  ];
  const sides=40,positions=surface(0,0,.006),uv=[.5,.5],colors=cavity.toArray(),indices=[];
  for(const [i,[radius,z,tint]] of rings.entries()){
    for(let j=0;j<sides;j++){
      const a=j*TAU/sides,u=radius*Math.cos(a),v=radius*Math.sin(a);
      positions.push(...surface(u,v,z));uv.push(.5+u*.40,.5+v*.40);
      const t=i===3||i===4 ? tint.clone().lerp(shade,.42*(1-Math.abs(Math.sin(a)))) : tint;
      colors.push(...t.toArray());
      const k=1+i*sides+j,b=1+i*sides+(j+1)%sides;
      if(i===0)indices.push(0,k,b);
      else indices.push(k-sides,k,b,k-sides,b,b-sides);
    }
  }
  mesh(positions,uv,indices,colors);

  // A soft tongue is set against the inner lower wall, behind the teeth.
  const bite=expr.bite,open=h>.095;
  if(['roar','gasp','drool','fangs'].includes(bite)){
    const tongue=new THREE.Color(0x98616f),edge=new THREE.Color(0x62424f);
    const pos=surface(.035,-.45,.020),tex=[.5,.5],rgb=tongue.toArray(),faces=[];
    for(let k=1;k<=3;k++){
      const t=k/3;
      for(let j=0;j<20;j++){
        const a=j*TAU/20,u=.035+.32*t*Math.cos(a),v=-.45+.16*t*Math.sin(a);
        pos.push(...surface(u,v,.006+.014*Math.sqrt(1-t*t)));tex.push(.5+.5*t*Math.cos(a),.5+.5*t*Math.sin(a));
        rgb.push(...tongue.clone().lerp(edge,t*.72).toArray());
        const a0=1+(k-1)*20+j,b=1+(k-1)*20+(j+1)%20;
        if(k===1)faces.push(0,a0,b);else faces.push(a0-20,a0,b,a0-20,b,b-20);
      }
    }
    mesh(pos,tex,faces,rgb);
  }

  // A tooth has four chamfered sections. The root is buried beneath the
  // raised gum, then its crown follows the curving front of the oral cavity.
  // Width, missing teeth, crooked crowns and pointed canines vary by bite.
  function tooth(u,half,length,upper,fang,index){
    const sign=upper?1:-1;
    const sections=fang?[[0,.76,.007,.004],[.20,1,.016,.009],[.68,.53,.018,.008],[1,.075,.016,.003]]:
      [[0,.85,.007,.004],[.22,1,.017,.009],[.82,.89,.019,.009],[1,.66,.016,.005]];
    const section=[[-.76,-1],[.76,-1],[1,-.59],[1,.59],[.76,1],[-.76,1],[-1,.59],[-1,-.59]];
    const pos=[],tex=[],rgb=[],faces=[],paint=new THREE.Color(index%2?0xe6d29b:BONE);
    const drift=fang?-Math.sign(u)*.095:Math.sin(index*2.9+u*3.9)*.026;
    for(const [row,[t,width,z,thickness]] of sections.entries()){
      for(const [j,[lateral,front]] of section.entries()){
        const tu=u+half*width*lateral+drift*t;
        // The curved base of each tooth matches the gum's elliptical arc.
        const root=Math.sqrt(Math.max(.04,.94*.94-tu*tu));
        const tv=sign*(root-length*t);
        pos.push(...surface(tu,tv,z+thickness*front));tex.push(j/section.length,t);
        const c=paint.clone().lerp(new THREE.Color(0xb39a69),.21*(1-t)+.10*(1-front));
        rgb.push(...c.toArray());
        if(row>0){
          const a=(row-1)*8+j,b=(row-1)*8+(j+1)%8,c=row*8+j,d=row*8+(j+1)%8;
          if(upper)faces.push(a,b,c,b,d,c);else faces.push(a,c,b,b,c,d);
        }
      }
    }
    // Close both ends. Their narrow root faces remain inside the wall.
    for(const row of [0,sections.length-1]){
      const j0=row*8;
      for(let j=1;j<7;j++){
        const reverse=upper===(row===0);
        if(reverse)faces.push(j0,j0+j+1,j0+j);else faces.push(j0,j0+j,j0+j+1);
      }
    }
    mesh(pos,tex,faces,rgb);
  }
  const count=['gasp','drool'].includes(bite)?3:5;
  for(let i=0;i<count;i++){
    if(bite==='grin'&&i===1||bite==='underbite'&&i===3)continue;
    const f=(i-(count-1)/2)/(count/2),u=f*.79;
    const fang=['fangs','roar'].includes(bite)&&(i===0||i===count-1);
    const half=Math.min(.19,.72/count),length=fang?.68:open?.35+(i%2?.04:.10):.48+(i%2?-.06:.04);
    tooth(u,half,length,true,fang,i);
  }
  const lowerCount=bite==='underbite'?4:['smile','grit'].includes(bite)?1:3;
  for(let i=0;i<lowerCount;i++){
    const f=(i-(lowerCount-1)/2)/(lowerCount/2),u=f*.72;
    const half=Math.min(.17,.67/Math.max(3,lowerCount));
    const length=bite==='underbite'?.55:open?.29+(i%2?.05:0):.36;
    tooth(u,half,length,false,false,11+i);
  }

  if(bite==='drool'||bite==='roar'||id==='marujo'){
    const saliva=bite==='drool'?0xb1d35b:0x76b9b0;
    const root=surface(.76,-.51,depth*.66),r=bite==='drool'?.013:.011;
    const [a,b,c]=root,fall=Math.max(.077,h*.93);
    const points=[root,[a+.010,b-.044,c+.011],[a+.017,b-fall*.78,c+.015],[a+.006,b-fall,c+.009]];
    p.tube(saliva,points,r,12);
    const end=points.at(-1);p.ball(saliva,...end,r*1.28,r*2.07,r*1.12);
    if(bite==='drool'){
      const drop=surface(-.33,-.22,.014);p.ball(saliva,...drop,.020,.025,.011);
    }
  }
};

const costumeFace=face;
face=function(p,id,d) {
  const first=p.geometries.length;
  const previousStitch=stitch, ball=p.ball.bind(p), tube=p.tube.bind(p);
  const ray=new THREE.Raycaster();
  let skin;
  function conformMark(geometries,depth,relief) {
    // The original face starts with the skull, jaw and two cheek surfaces.
    skin??=p.geometries.slice(first,first+4).map(g=>new THREE.Mesh(g));
    if(!fitMarks(geometries,depth,relief,skin,ray))throw new Error('Missing skin for facial mark on '+id);
  }
  stitch=function(model,x,y,z,dx,dy,color) {
    paintCheek(model.geometries.slice(first,first+4),x,y,z,dx,dy,color);
  };
  p.ball=(color,x,y,z,...args)=>{
    ball(color,x,y,z,...args);
    if(color===0xb18aa4||color===0xabd071||(color===d.shade&&z===.195&&y===.025)){
      conformMark([p.geometries[p.geometries.length-1]],z,.55);
    }
  };
  p.tube=(color,points,r,segments)=>{
    if(color===0xb6d855||color===0x74b8af) {
      const [x,y]=points[0];
      ray.ray.origin.set(x,y,2);
      ray.ray.direction.set(0,0,-1);
      const mouth=p.geometries.slice(first).map(g=>new THREE.Mesh(g));
      const hit=ray.intersectObjects(mouth,false)[0];
      if(!hit) throw new Error('Missing mouth for drool on '+id);
      // Seat the beginning of the strand inside the lip, leaving the drop
      // free to hang naturally below the jaw.
      points=[[x,y,hit.point.z-r*.85],...points.slice(1)];
    }
    tube(color,points,r,segments);
  };
  try {
    costumeFace(p,id,d);
  } finally {
    stitch=previousStitch;
    delete p.ball;
    delete p.tube;
  }
};

// Sweep the brow band all the way around the cloth, down to the knot at
// the back. The front trim follows the same curve as the temple panels.
ninjaCowl=function(p,d){
  const sides=32;
  const rows=[
    [.470,0,-.013,.066,.065,d.coat],
    [.453,0,-.012,.159,.137,d.coat],
    [.414,0,-.012,.248,.201,d.coat],
    [.374,0,-.011,.302,.243,0x42355d],
    [.359,0,-.010,.312,.258,0x42355d],
    [.355,0,-.010,.315,.262,d.trim],
    [.298,0,-.009,.328,.273,d.trim],
    [.294,0,-.009,.327,.271,0x42355d],
    [.270,0,-.009,.322,.265,d.coat],
    [.257,0,-.009,.305,.239,d.coat],
    [.259,0,-.009,.269,.194,d.coat],
  ];
  uniformProfile(p,rows,sides);
  const hood=p.geometries.at(-1), points=hood.attributes.position;
  for(let row=0;row<rows.length;row++){
    for(let i=0;i<sides;i++){
      const a=TAU*i/sides;
      const fall=(1-Math.cos(a))*.080*THREE.MathUtils.smoothstep(row,2,7);
      points.setY(row*sides+i,rows[row][0]-fall+Math.sin(a)*.008);
    }
  }
  points.setY(rows.length*sides+1,.179);
  hood.computeVertexNormals();
  p.gem(0xe3c1e6,0,.326,.268,.038,.027,.020);
};

const costumeHeadgear=headgear;
headgear=function(p,id,d) {
  if(id==='arqueiro'){hunterHood(p,d);return;}
  if(id==='maquinista'){engineerCap(p,d);return;}
  if(id!=='marujo'){
    if(id==='matriarca'){
      const ring=p.ring.bind(p);
      p.ring=(color,x,y,z,r,th,...args)=>{
        if(color===0xd5a4dc&&y===.366){
          // The hood is .37 wide and sits .10 behind the skull. Fit the
          // diadem to its full oval, including the back of the head.
          ring(color,0,.366,-.080,.36,.028,Math.PI/2,0,0,1.035,.785);
          return;
        }
        ring(color,x,y,z,r,th,...args);
      };
      costumeHeadgear(p,id,d);delete p.ring;
    }else costumeHeadgear(p,id,d);
    // The earrings are the final pieces of their original headgear.
    if(id==='capitao')p.geometries[p.geometries.length-1].translate(0,0,-.012);
    if(id==='matriarca'){
      // Seat the forehead jewel against the recessed diadem too.
      p.geometries.at(-3).translate(0,.010,-.068);
      for(const gem of p.geometries.slice(-2))gem.translate(0,0,-.008);
    }
    return;
  }
  // The sailor cap has a cloth crown, dark band and underside in one profile.
  // Its inner edge seats on the rounded skull rather than slicing the blue
  // head with several intersecting toruses and plates.
  uniformProfile(p,[
    [.507,0,-.018,.11,.094,0xf3e4c6],
    [.500,0,-.018,.213,.175,0xf3e4c6],
    [.480,0,-.018,.285,.228,0xf2dfb9],
    [.437,0,-.018,.332,.265,0xf2dfb9],
    [.416,0,-.018,.354,.286,0xf2dfb9],
    [.400,0,-.018,.357,.288,0x485f7a],
    [.375,0,-.018,.350,.283,0x405a76],
    [.355,0,-.018,.316,.253,0x405a76],
    [.343,0,-.018,.253,.211,0xb3a48e],
  ],28);
  p.ring(d.trim,0,.411,.269,.040,.010);
  p.rod(d.trim,[0,.383,.271],[0,.460,.266],.010,.010,8);
  p.tube(d.trim,[[-.066,.393,.269],[-.044,.367,.275],[0,.359,.277],
    [.044,.367,.275],[.066,.393,.269]],.010,7);
  p.ring(d.trim,-.343,.055,.048,.040,.012);
};

// Cut-off shirts, jackets with long sleeves and protective suits have different
// shoulder widths and hems. Their elbow shape still meets the corresponding
// forearm when it flexes.
const shortSleeves=new Set(['marujo','sprinter','roqueiro','bruto','ferreiro','bomba','cartografo','morcego']);
const longSleeves=new Set(['escudo','cuspidor','medico','mergulhador','ninja','geada',
  'mineiro','capitao','almirante','matriarca','apicultor','maquinista','ilusionista','zelador','faroleiro']);
const flaredSleeves=new Set(['geada','matriarca','capitao','almirante','ilusionista']);
const paddedSleeves=new Set(['mergulhador','escudo','apicultor','faroleiro','mineiro']);

const costumeUpperArm=upperArm;
upperArm=function(p,id,d,side) {
  if(d.robot){
    costumeUpperArm(p,id,d,side);
    p.rod(0x44505c,[side*.066,-.284,.042],[side*.13,-.27,.158],.048);
    return;
  }
  const first=p.geometries.length;
  costumeUpperArm(p,id,d,side);
  // Keep the arm's original insignia, epicaulettes and other ornaments.
  const stripedSleeves=['marujo','almirante','apicultor','maquinista','arqueiro','cartografo','ilusionista','zelador'];
  if(stripedSleeves.includes(id)) removeProfileBases(p,first+3,['marujo','maquinista'].includes(id)?2:1);
  removeProfileBases(p,first,3);
  const r=d.big?.175:.108;
  const short=shortSleeves.has(id), long=longSleeves.has(id);
  const width=(paddedSleeves.has(id)?1.37:flaredSleeves.has(id)?1.27:1.20)*r;
  const coat=d.coat, hem=clothShade(coat,.25);
  const joint=long?coat:(id==='arqueiro'?d.shade:d.skin);
  const rows=[
    [.109,-side*.015,-.004,r*.64,r*.62,coat],
    [.081,-side*.013,-.006,width*.81,width*.74,coat],
    [.055,-side*.006,-.004,width*.94,width*.88,coat],
    [.018,0,-.002,width,width*.95,coat,.025],
    [-.075,side*.006,.006,width*1.01,width*.96,coat,.045],
    [-.134,side*.012,.012,width*.91,width*.85,coat,.032],
    [-.172,side*.014,.018,r*(short?1.14:1.04),r*(short?1.05:1.00),coat,.025],
    [-.197,side*.015,.023,r*(short?1.13:1.04),r*(short?1.07:.98),short?hem:coat,.012],
    [-.207,side*.015,.024,r*(short?1.02:.99),r*(short?.97:.96),short?hem:coat],
    // End both profiles at the same joint. A deep round cap here makes
    // a second elbow when the forearm turns inward to hold a weapon.
    ...(short||id==='arqueiro' ? [[-.207,side*.015,.024,r*(short?1.02:.99),r*(short?.97:.96),joint]] : []),
    [-.222,side*.016,.027,r*.91,r*.88,joint],
    [-.246,side*.018,.033,r*.82,r*.83,joint],
    [-.270,side*.018,.036,r*.77,r*.76,joint],
    [-.295,side*.018,.036,r*.61,r*.62,joint],
    [-.310,side*.018,.036,r*.22,r*.20,joint]
  ];
  let sleeveRows=rows;
  if(stripedSleeves.includes(id)){
    const bands=id==='marujo'?[[-.125,.023,0xe5d8b6],[-.187,.023,0xe5d8b6]]:
      id==='maquinista'?[[-.130,.023,d.trim],[-.190,.019,0xb5bda8]]:[[-.130,.026,d.trim]];
    sleeveRows=stripedProfile(rows,bands);
  }
  if(id==='maquinista'){
    // End the seam on the wool, above the first rank stripe. The regular
    // full-length sleeve seam would sew right through the brass.
    uniformProfile(p,sleeveRows,24);
    const fit=garmentFitting(p.geometries.at(-1)), angle=side*1.10;
    const point=(y,a=angle)=>fit(Math.sin(a),y,Math.cos(a),.001);
    const seam=[.047,.018,-.023,-.075,-.108].map(y=>point(y));
    p.tube(clothShade(coat,.32),seam,.004,9);
    for(const y of [.021,-.030,-.081]){
      p.rod(0xb5a087,point(y-.006,angle-.043),point(y+.006,angle+.043),.0028,.0028,5);
    }
  }else uniformProfile(p,sleeveRows,24,['sleeve',side,id!=='marujo']);
};

const gloveColors={
  bruto:0xad5c45, apicultor:0xc4a986, ferreiro:0x62584e,
  zelador:0xd29c47, faroleiro:0x62584e, ilusionista:0xe5d5b5
};
const leatherGloves=new Set(['escudo','mergulhador','mineiro','ninja']);
const rightGrip=new Set(['marujo','cuspidor','bomba','medico','mergulhador','ninja','geada',
  'matriarca','mineiro','capitao','almirante','apicultor','maquinista','ferreiro','cartografo',
  'ilusionista','zelador','faroleiro']);
const leftGrip=new Set(['escudo','roqueiro','ninja','capitao','matriarca','almirante',
  'ferreiro','cartografo','ilusionista','zelador','faroleiro']);

// Bend the closed rings of a profile along the joints. The broad root sits
// inside the palm, and the last two rings round off the fingertip.
function curvedFinger(p,color,points,r){
  const path=new THREE.CatmullRomCurve3(points.map(point=>V(...point)));
  const sizes=[1.18,1.10,.99,1.02,.89,.91,.77,.43];
  const frames=path.computeFrenetFrames(sizes.length-1,false);
  const sides=7;
  uniformProfile(p,sizes.map((size,i)=>[-i,0,0,r*size,r*size,color]),sides);
  const geometry=p.geometries.at(-1), pos=geometry.attributes.position;
  for(let i=0;i<sizes.length;i++){
    const center=path.getPointAt(i/(sizes.length-1));
    for(let j=0;j<sides;j++){
      const v=i*sides+j;
      const point=center.clone().addScaledVector(frames.normals[i],pos.getZ(v))
        .addScaledVector(frames.binormals[i],-pos.getX(v));
      pos.setXYZ(v,point.x,point.y,point.z);
    }
  }
  const tip=path.getPoint(1).addScaledVector(path.getTangent(1),r*.14);
  pos.setXYZ(pos.count-2,...points[0]);
  pos.setXYZ(pos.count-1,...tip.toArray());
  geometry.computeVertexNormals();
}

function closedGrip(p,id,d,side,r,end,color) {
  const x=side*.012, shade=clothShade(color,.17);
  const vertical=side===1?['marujo','ninja','capitao','geada','matriarca','ilusionista','zelador'].includes(id):
    ['ferreiro','ninja'].includes(id);
  if(vertical){
    const handleX=id==='marujo'?.027:id==='geada'||id==='matriarca'?.014:0;
    const handleZ=id==='ferreiro'?.12:id==='ninja'?.126:
      id==='geada'||id==='matriarca'?.177:id==='ilusionista'?.117:.13;
    const width=id==='ferreiro'?.051:id==='ninja'?.037:.032;
    const at=(u,h,z)=>[handleX+side*u,end+h*r,handleZ+z];
    // Keep the heel behind the shaft and roll the outer knuckles forward.
    uniformProfile(p,[
      [end+.91*r,x,.077,r*.57,r*.55,color],
      [end+.63*r,handleX,handleZ-width-.016,r*.69,r*.45,color],
      [end+.33*r,handleX+side*r*.09,handleZ-width-.021,r*.75,r*.42,color],
      [end-.22*r,handleX+side*r*.13,handleZ-width-.021,r*.72,r*.41,color],
      [end-.61*r,handleX+side*r*.13,handleZ-width-.016,r*.60,r*.36,color],
      [end-.80*r,handleX+side*r*.12,handleZ-width-.013,r*.34,r*.22,shade]
    ],12);
    for(let i=0;i<4;i++){
      const h=[.59,.186,-.204,-.556][i], reach=width+r*(i===3?.125:.17);
      curvedFinger(p,color,[
        at(reach*.75,h-.06,-width-.014),at(reach,h,-.009),
        at(reach*.80,h+.014,reach*.72),at(.006,h,reach),
        at(-reach*.60,h-.028,reach*.84),at(-reach,h-.08,.007+i*.008)
      ],r*[.218,.224,.211,.184][i]);
    }
    curvedFinger(p,color,[at(-width,.46,-width-.015),at(-width-r*.30,.54,-.006),
      at(-width-r*.30,.43,width+.010),at(-width-r*.12,.21,width+r*.29),
      at(-.006,.09,width+r*.39)],r*.285);
    return;
  }

  // Support the receiver from below. On the chart, follow the sloping
  // wooden roller with the knuckles and turn the pads up over its edge.
  const map=id==='cartografo'&&side<0;
  const depth=id==='ferreiro'?.114:.13;
  const width=id==='ferreiro'?.139:.057;
  const bottom=end-(map?.024:.066);
  uniformProfile(p,[
    [end+.097,x,.077,r*.59,r*.54,color],
    [end+.043,x,.069,r*.70,r*.56,color],
    [end+.002,x,.072,r*.78,r*.54,color],
    [bottom+.018,x,map?.116:.083,r*.85,r*.48,color],
    [bottom-.018,x,map?.147:.109,r*.82,r*.43,color],
    [bottom-.044,x,map?.168:.123,r*.61,r*.29,shade],
    [bottom-.054,x,map?.175:.125,r*.33,r*.14,shade],
  ],12);
  for(let i=0;i<4;i++){
    const fx=side*r*(.66-i*.425);
    const y=bottom+(map?fx*.203:0);
    const reach=1-.035*i-(i===3?.08:0);
    if(map){
      curvedFinger(p,color,[
        [fx,y-.010,.138],[fx,y-.047,.169],[fx,y-.043,.212],
        [fx,y-.016,.233],[fx,y+.030*reach,.229]
      ],r*(.219-i*.01));
    }else{
      const z=depth+(.48-i*.33)*r;
      curvedFinger(p,color,[
        [x,y-.01,z-.018],[side*width*.74,y-.029,z],
        [side*(width+.012),y+.004,z],[side*(width+.016),y+.049*reach,z],
        [side*(width-.003),y+.093*reach,z+.009]
      ],r*(.224-i*.011));
    }
  }
  if(map){
    curvedFinger(p,color,[[x+.032,end+.040,.085],[.056,end+.037,.124],
      [.047,end+.048,.153],[.016,end+.062,.158],[-.017,end+.067,.162]],r*.271);
  }else{
    curvedFinger(p,color,[[x-side*r*.45,end+.046,.073],[-side*width,end+.027,.098],
      [-side*(width+.014),end+.015,depth+.014],[-side*(width+.011),end+.007,depth+.058],
      [-side*(width-.006),end+.003,depth+.086]],r*.282);
  }
}

function fittedHand(p,id,d,side,r,end,glove,grip) {
  const x=side*.012, color=gloveColors[id]??(glove?d.shoe:d.skin);
  if(grip){closedGrip(p,id,d,side,r,end,color);return;}
  const width=r*(d.big?1.08:.91);
  const shadow=clothShade(color,.17);
  uniformProfile(p,[
    [end+.093,x,.078,width*.63,r*.54,color],
    [end+.066,x,.085,width*.77,r*.60,color],
    [end+.021,x,.099,width*.94,r*.63,color],
    [end-.015,x,.112,width,r*.57,color],
    [end-.043,x,.123,width*.93,r*.48,color],
    [end-.066,x,.127,width*.75,r*.33,color],
    [end-.079,x,.127,width*.39,r*.18,shadow],
  ],12);
  // Shorter outer fingers fold further in. The index stays apart from
  // the opposing thumb so the free hand reads clearly in silhouette.
  for(let i=0;i<4;i++){
    const f=i-1.5, fx=x+side*f*width*.463;
    const y=end-.039-Math.min(i,2)*.004;
    const length=[.96,1.06,.98,.79][i]*r;
    const at=(u,h,z)=>[fx+side*u*r,y-h*length,.130+z*r];
    curvedFinger(p,color,[
      at(0,-.15,-.06),at(f*.015,.14,.012),at(f*.046,.48,.015),
      at(f*.064,.73,-.185-i*.04),at(f*.060,.82-i*.034,-.53-i*.068)
    ],width*[.25,.25,.23,.206][i]);
  }
  curvedFinger(p,color,[
    [x-side*width*.36,end+.043,.108],[x-side*width*.79,end+.015,.135],
    [x-side*width*1.10,end-.022,.143],[x-side*width*1.23,end-.056,.121],
    [x-side*width*1.14,end-.075,.087]
  ],r*.316);
  if(glove) {
    const seam=clothShade(color,.40);
    p.tube(seam,[[x-width*.70,end+.010,.104+r*.40],[x,end+.009,.104+r*.61],
      [x+width*.70,end+.010,.104+r*.40]],r*.044,6);
  }
}

// Wrist-local coordinates. The bow sits on the palm's +Z axis; the other
// hand catches the nock between the index and middle fingers on its inside.
// Keep the bracer on the forearm when the palm turns to draw the string.
function archerHand(hand,d,side){
  const bow=side<0;
  const leather=0x71513f, shadow=0x493735;
  uniformProfile(hand,[
    [.091,side*.023,.041,.032,.027,leather],
    [.065,side*.024,.034,.057,.049,leather],
    [.020,side*.021,.032,.067,.054,leather],
    [-.036,side*.023,.036,.062,.052,leather],
    [-.067,side*.022,.038,.046,.042,shadow],
    [-.084,side*.017,.045,.022,.020,shadow],
  ],14);
  for(let i=0;i<4;i++){
    const y=(bow?.061:.029)-i*.040;
    const r=.022-i*.0014, length=1-.045*i;
    const points=bow ? [
      [-.050,y,.047],[-.070,y,.092],[-.059,y,.151*length],
      [-.018,y-.003,.174*length],[.032,y-.005,.161*length],[.052,y-.007,.135*length]
    ] : [
      [.048,y,.050],[.050,y,.096],[.019,y,.130*length],
      [-.026,y,.142*length],[-.065,y-.004,.126*length],[-.077,y-.009,.093*length]
    ];
    hand.tube(leather,points.slice(0,3),r+.002,6);
    hand.tube(d.skin,points.slice(2),r,8);
    hand.ball(d.skin,...points[5],r);
  }
  const thumb=bow ?
    [[.014,.047,.034],[.055,.075,.078],[.067,.043,.126],[.047,.013,.147]] :
    [[-.008,.057,.042],[-.039,.066,.081],[-.051,.044,.116],[-.033,.028,.136]];
  hand.tube(d.skin,thumb,.026,9);
  hand.ball(d.skin,...thumb[3],.026);
}

// Three hinged fingers and an opposing thumb wrap around the knuckle rail.
// Keep the original elbow pivot so the two stages of Sucata still line up.
function mechanicalArm(p,d,side){
  const dark=0x364457, iron=0x637783, steel=0x9daea8;
  uniformProfile(p,[
    [-.268,0,.011,.112,.106,dark],
    [-.329,0,.015,.170,.156,iron],
    [-.356,0,.017,.187,.171,d.trim],
    [-.390,0,.019,.183,.169,iron],
    [-.458,0,.021,.164,.159,iron],
    [-.472,0,.021,.162,.151,dark],
    [-.499,0,.022,.130,.136,dark],
    [-.538,0,.026,.148,.142,steel],
    [-.572,0,.029,.158,.142,dark]
  ],12);
  p.cyl(0x3c4956,0,-.571,.025,.152,.16,.079,0,0,10);
  p.poly(dark,0,-.621,.062,[[-.166,.028],[-.104,.101],[.114,.095],[.165,.031],
    [.150,-.044],[.108,-.090],[-.112,-.086],[-.159,-.046]],.244,.023);
  p.rod(0x425565,[-.168,-.65,.161],[.168,-.65,.161],.054);
  for(let i=-1;i<=1;i++){
    const x=i*.111, y=-.738+Math.abs(i)*.017;
    const root=[x,-.633,.165], joint=[x,y,.178], tip=[x-side*.016,y-.057,.084];
    p.rod(steel,root,joint,.053,.050,8);
    p.rod(dark,[x-.049,y,.178],[x+.049,y,.178],.049,.049,10);
    p.rod(0x829da1,joint,tip,.048,.042,8);
    p.rod(steel,tip,[x-side*.020,y-.040,.024],.041,.029,8);
    p.cyl(d.trim,x,-.658,.218,.018,.018,.012,Math.PI/2,0,6);
  }
  for(const sign of [-1,1]){
    p.cyl(d.trim,sign*.169,-.649,.161,.039,.039,.015,0,Math.PI/2,8);
    p.cyl(dark,sign*.180,-.649,.161,.015,.015,.012,0,Math.PI/2,6);
  }
  p.ball(iron,-side*.16,-.594,.064,.066);
  p.rod(steel,[-side*.166,-.592,.063],[-side*.200,-.661,.114],.062,.055,8);
  p.rod(iron,[-side*.200,-.661,.114],[-side*.154,-.705,.18],.055,.038,8);
}
// The native weapon builder supplies fingers wrapped around the actual grip.
// Keep the chart in the cartographer's free hand and the wand/hive one-handed.
const carriedGuns=new Set(['cuspidor','mergulhador','maquinista','geada','bomba','apicultor','medico','cartografo']);
// Wrist pitch and depth of each handle in the original hand sculpture.
const angledGrips={
  capitao:     [1.12,.130],
  matriarca:   [.40,.177],
  ilusionista: [.50,.117],
  zelador:     [.44,.140],
};
lowerArm=function(p,id,d,side,hand=p) {
  if(d.robot){mechanicalArm(p,d,side);return;}
  if(id==='arqueiro'){
    const x=side*.013;
    uniformProfile(p,[
      [-.235,x,.036,.029,.028,d.shade],
      [-.270,x,.036,.079,.078,d.skin],
      [-.293,x,.040,.082,.079,d.skin],
      [-.308,x,.045,.093,.092,0x75503a],
      [-.325,x,.049,.093,.092,d.trim],
      [-.335,x,.053,.090,.085,0x77533e],
      [-.389,x,.071,.082,.079,0x613c32],
      [-.413,x,.077,.081,.078,d.trim],
      [-.424,x,.080,.073,.070,0x6a4939],
      [-.455,x,.083,.060,.061,0x5c4135],
      [-.490,x,.087,.030,.030,0x5c4135],
    ],24,['cuff',-.375]);
    archerHand(hand,d,side);
    return;
  }
  const r=d.big?.175:.108, end=d.big?-.55:-.50;
  const x=side*.018, wristX=side*.013;
  const glove=Object.hasOwn(gloveColors,id)||leatherGloves.has(id);
  const long=longSleeves.has(id), flared=flaredSleeves.has(id);
  const cuff=long||glove||['sprinter','roqueiro'].includes(id);
  const fabric=long?d.coat:d.skin;
  const cuffColor=id==='bruto'?0x584745:id==='sprinter'?0xbc4e48:
    id==='roqueiro'?0x4b3e50:long||glove?d.trim:d.coat;
  const wristColor=gloveColors[id]??(glove?d.shoe:d.skin);
  const cuffY=end+.13;
  if(id==='mergulhador'){
    // The two metal seals sit on a continuous neoprene sleeve. Keep the
    // original elbow and the socket where the gun rig supplies the glove.
    uniformProfile(p,[
      [-.234,x,.036,.026,.026,fabric],
      [-.256,x,.036,.070,.069,fabric],
      [-.276,x,.038,.084,.082,fabric],
      [-.302,x,.051,.089,.088,fabric,.022],
      [-.320,wristX,.061,.091,.090,fabric,.018],
      [-.3315,wristX,.063,.099,.098,fabric],
      [-.332,wristX,.063,.100,.099,wristColor],
      [-.337,wristX,.064,.101,.100,wristColor],
      [-.340,wristX,.065,.107,.106,cuffColor],
      [-.350,wristX,.066,.107,.106,cuffColor],
      [-.353,wristX,.067,.101,.100,wristColor],
      [-.378,wristX,.069,.097,.096,wristColor],
      [-.381,wristX,.070,.104,.103,cuffColor],
      [-.391,wristX,.071,.104,.103,cuffColor],
      [-.394,wristX,.072,.096,.095,wristColor],
      [-.400,wristX,.073,.093,.092,wristColor],
      [end+.084,wristX,.078,r*.59,r*.59,wristColor],
      [end+.064,wristX,.085,r*.49,r*.49,wristColor]
    ],28);
    return;
  }
  const forearm=[
    [-.234,x,.036,r*.24,r*.24,fabric],
    [-.256,x,.036,r*.65,r*.64,fabric],
    [-.276,x,.038,r*.78,r*.76,fabric],
    [d.big?-.319:-.302,x,.051,r*.82,r*.82,fabric,long?.018:.01],
    [cuffY+.050,wristX,.061,r*(flared?.96:.84),r*(flared?1.04:.83),fabric,long?.022:0],
  ];
  if(cuff){
    // A shallow bevel at each lip finishes the hardware. Move the thread
    // onto the fabric above the band, beyond the bevel and its highlight.
    const width=r*(flared?1.06:id==='roqueiro'?1.02:.94);
    const edge=clothShade(cuffColor,.06);
    forearm.push(
      [cuffY+.019,wristX,.065,width-.010,width-.011,fabric],
      [cuffY+.019,wristX,.065,width-.010,width-.011,edge],
      [cuffY+.019,wristX,.065,width-.005,width-.006,edge],
      [cuffY+.014,wristX,.066,width,width-.001,cuffColor],
      [cuffY-.013,wristX,.070,width,width-.001,cuffColor],
      [cuffY-.018,wristX,.071,width-.005,width-.006,edge],
      [cuffY-.018,wristX,.071,r*.695,r*.685,edge],
      [cuffY-.018,wristX,.071,r*.695,r*.685,wristColor]
    );
  }
  forearm.push(
    [end+.084,wristX,.078,r*.67,r*.68,wristColor],
    [end+.045,wristX,.085,r*.68,r*.71,wristColor]
  );
  uniformProfile(p,forearm,24,long&&!flared?['cuff',cuffY+.034]:null);
  if(carriedGuns.has(id)&&(side>0||!['geada','apicultor','cartografo'].includes(id)))return;
  const handStart=p.geometries.length;
  if(id!=='roqueiro') fittedHand(p,id,d,side,r,end,glove,(side===1?rightGrip:leftGrip).has(id));
  if(id==='roqueiro') {
    const front=facing(p.geometries.at(-1));
    for(let i=-1;i<=1;i++){
      const x=wristX+i*r*.56;
      p.gem(STEEL,x,cuffY,front(x,cuffY)+.011,.024,.023,.024);
    }
  } else if(id==='almirante') {
    p.cyl(0x524471,wristX,cuffY-.044,.070,r*1.12,r*1.14,.028);
  }
  if(paddedSleeves.has(id)||id==='ferreiro') {
    p.tube(clothShade(d.coat,.27),[[side*r*.68,-.290,.073],
      [side*r*.80,-.326,.084],[side*r*.78,cuffY+.033,.094]],.008,5);
  }
  if(id==='roqueiro')return;
  if(side===-1){
    leftWeapon(p,id,d,end);
    return;
  }
  rightWeapon(p,id,d,end);
  // A vertical shaft pointing back along the forearm cuts through the cuff
  // even with an extended elbow. Turn the fist and all fittings together
  // about the grip, keeping the wrist seated in the end of the sleeve.
  const grip=angledGrips[id];
  if(grip){
    const [angle,z]=grip;
    for(const geometry of p.geometries.slice(handStart)){
      geometry.translate(0,-end,-z).rotateX(angle).translate(0,end-.042,z+.025);
    }
  }
};

function fretboard(p,d,y){
  // One basis for the board, bridge, strings and tuning pegs.
  const angle=Math.atan2(.41,.43),sx=Math.sin(angle),sy=Math.cos(angle);
  const point=(length,side,z)=>[.22+length*sx+side*sy,y+.16+length*sy-side*sx,z];
  p.box(0x503e4b,...point(.292,0,.297),.096,.612,.040,-angle);
  p.box(d.trim,...point(.637,0,.267),.144,.154,.085,-angle);
  p.box(INK,...point(-.065,0,.295),.132,.048,.067,-angle);
  for(const k of [.048,.121,.205,.300,.409,.535]){
    p.rod(STEEL,point(k,-.046,.319),point(k,.046,.319),.006);
  }
  for(const i of [-1,0,1]){
    const pin=point(.628+i*.027,i*.035,.325);
    p.cyl(GOLD,...point(.628+i*.027,i*.035,.311),.012,.012,.036,Math.PI/2);
    p.rod(BONE,point(-.065,i*.029,.327),pin,.0028,.0028,6);
  }
  p.cyl(STEEL,.305,y+.016,.288,.022,.021,.043,Math.PI/2);
}

// Riff's fretting fingers curl over the neck from underneath. The picking
// hand pinches a plectrum and reaches the strings from above the soundboard.
function riffHand(p,d,side){
  const skin=d.skin;
  if(side<0){
    uniformProfile(p,[
      [.071,0,.040,.049,.029,skin],
      [.044,.001,.036,.075,.040,skin],
      [.010,.003,.020,.071,.044,skin],
      [-.028,.003,.010,.057,.041,skin],
      [-.055,0,0,.038,.035,skin]
    ],12);
    for(let i=0;i<4;i++){
      const x=(i-1.5)*.036, r=.0195-i*.0012;
      const arch=[.124,.136,.129,.117][i];
      const string=[.058,.083,.084,.061][i];
      curvedFinger(p,skin,[[x,.037,.034],[x,.028,.073],
        [x,.034,arch-.023],[x,.053,arch],[x,.082,arch+.002],
        [x+.003,string,.112]],r);
    }
    curvedFinger(p,skin,[[.042,.019,.012],[.068,.057,.011],[.063,.105,.022],
      [.045,.132,.041],[.023,.129,.056]],.026);
  }else{
    uniformProfile(p,[
      [.035,0,0,.033,.033,skin],
      [.004,0,0,.044,.037,skin],
      [-.043,-.008,.011,.066,.040,skin],
      [-.087,-.015,.019,.073,.042,skin],
      [-.109,-.021,.016,.066,.033,skin],
      [-.123,-.023,.014,.039,.021,skin]
    ],12);
    for(let i=0;i<4;i++){
      const x=.033-i*.035;
      const length=[.158,.169,.154,.136][i];
      curvedFinger(p,skin,[[x,-.088,.018],[x-.010,-.115,.035],
        [x-.013,-length+.013,.027],[x-.010,-length,.007],[i===0?-.016:x-.004,-length+.004,-.009]],
        .0205-i*.0013);
    }
    curvedFinger(p,skin,[[.031,-.042,.001],[.059,-.083,.003],
      [.047,-.124,-.008],[.021,-.150,-.021],[-.006,-.164,-.024]],.026);
    p.poly(d.trim,-.027,-.174,-.024,[[-.020,.019],[.018,.017],[0,-.016]],.012,.003);
  }
}

// Mirror the old equipment across the actor's vertical plane. Winding
// must follow the reflected normals so the sculpted faces remain outward.
function mirrorRiff(geometry){
  geometry.scale(-1,1,1);
  const index=geometry.index;
  for(let i=0;i<index.count;i+=3){
    const a=index.getX(i+1), b=index.getX(i+2);
    index.setX(i+1,b); index.setX(i+2,a);
  }
  return geometry;
}

const costumeSculpt=sculpt;
sculpt=function(id,d){
  const pieces=costumeSculpt(id,d);
  if(id!=='roqueiro')return pieces;
  for(const side of [-1,1]){
    const name=side<0?'left':'right', fore=pieces[name+'Fore'];
    const wrist=[side*.013,-.445,.082];
    const hand=new Sculpture();
    // Actors face +Z: the +X joint named "right" is the physical left.
    riffHand(hand,d,-side);
    pieces[name+'Hand']={geometry:mirrorRiff(hand.finish()),
      position:wrist.map((x,i)=>x-fore.position[i]),parent:name+'Fore'};
  }
  // Keep the original wood, body shape and strings. Rebase at the bridge
  // and align the neck with +X so both wrist targets can use that frame.
  const guitar=new Sculpture();
  leftWeapon(guitar,id,d,0);
  const shape=guitar.finish();
  const angle=Math.atan2(.41,.43);
  shape.translate(-(.22-.065*Math.sin(angle)),-(.16-.065*Math.cos(angle)),-.327);
  shape.rotateZ(Math.PI/2+angle);
  pieces['npc-guitar']={geometry:mirrorRiff(shape),position:[-.23,.245,.377],parent:'upper'};
  return pieces;
};

const costumeLeg=leg;
leg=function(p,id,d,side,lower,foot) {
  if(d.robot){costumeLeg(p,id,d,side,lower,foot);return;}
  const r=d.big?.17:.116, knee=id==='sprinter'?-.27:-.35;
  const pants=trousersColor(id,d);
  if(id==='geada'){
    // The unadorned leggings fit inside the robe during the casting crouch.
    // Retain the articulated knee and overlap the boot opening at the ankle.
    uniformProfile(p,[
      [.04,0,0,.048,.044,pants],
      [-.06,side*.004,0,.082,.078,pants],
      [knee+.07,side*.012,.012,.074,.071,pants],
      [knee,side*.014,.015,.068,.068,pants],
      [knee-.05,side*.014,.015,.040,.042,pants]
    ],12);
    uniformProfile(lower,[
      [knee+.04,side*.014,.015,.045,.044,pants],
      [knee,side*.014,.015,.067,.067,pants],
      [-.495,side*.016,.004,.069,.068,pants],
      [-.58,side*.015,.021,.065,.065,pants],
      [-.65,side*.015,.025,.053,.054,pants],
      [-.675,side*.015,.025,.032,.034,pants]
    ],12);
    fitBoot(foot,id,d,side,r);
    return;
  }
  const bare=id==='sprinter'||id==='morcego';
  const soft=clothShade(pants,.26);
  const padded=['escudo','mergulhador','mineiro','bruto','ferreiro','faroleiro'].includes(id);
  uniformProfile(p,[
    [.105,0,0,r*.74,r*.79,pants],
    [.045,0,-.002,r*1.15,r*1.12,pants,.025],
    [-.053,side*.004,-.002,r*1.17,r*1.13,pants,.036],
    [knee*.46,side*.009,.006,r*1.07,r*1.05,pants,.035],
    [knee+.075,side*.012,.013,r*.98,r*.96,pants,.050],
    [knee+.039,side*.013,.015,r*(bare?1.08:.96),r*(bare?1.06:.97),bare?soft:pants,.018],
    [knee+.019,side*.013,.016,r*(bare?1.00:.93),r*(bare?1.00:.95),bare?soft:pants],
    [knee-.005,side*.014,.015,r*.91,r*.92,bare?d.skin:pants],
    [knee-.047,side*.014,.015,r*.77,r*.79,bare?d.skin:pants],
    [knee-.083,side*.014,.015,r*.47,r*.48,bare?d.skin:pants],
    [knee-.095,side*.014,.015,r*.12,r*.13,bare?d.skin:pants],
  ]);
  const shin=bare?d.skin:pants;
  uniformProfile(lower,[
    [knee+.073,side*.014,.015,r*.38,r*.40,shin],
    [knee+.027,side*.014,.017,r*.78,r*.79,shin],
    [knee,side*.014,.018,r*.88,r*.91,shin],
    [knee-.046,side*.015,.009,r*(padded?.94:.88),r*.91,shin,bare?0:.03],
    [(knee-.63)*.50,side*.016,-.003,r*(padded?1.05:.91),r*1.00,shin,bare?0:.035],
    [-.535,side*.018,.012,r*.82,r*.80,shin,bare?0:.025],
    [-.574,side*.020,.021,r*.74,r*.72,bare?d.trim:pants],
    [-.591,side*.020,.023,r*(bare?.78:.76),r*(bare?.78:.75),bare?d.trim:soft],
    [-.612,side*.019,.024,r*.74,r*.72,bare?d.trim:soft],
    [-.646,side*.015,.025,r*.62,r*.63,bare?d.skin:pants],
    [-.678,side*.015,.025,r*.36,r*.37,bare?d.skin:pants],
  ]);
  if(padded) {
    const color=id==='bruto'?0x4a5865:id==='ferreiro'?0x51515a:0x677987;
    lower.poly(color,side*.015,-.393,r*.66+.016,
      [[-r*.80,.075],[-r*.48,.105],[r*.45,.103],[r*.77,.061],[r*.67,-.070],
        [0,-.104],[-r*.73,-.064]],r*.37,.017,.13);
    // Lay the stripe on the bevelled face, parallel to the tilted plate.
    const face=r*.37/2+.017;
    lower.tube(d.trim,[[-r*.55,.013,face],[0,.025,face+.003],[r*.52,.013,face]],.009,5);
    lower.geometries.at(-1).rotateX(.13).translate(side*.015,-.393,r*.66+.016);
  } else if(!bare&&['marujo','maquinista','zelador','apicultor','cartografo'].includes(id)) {
    const seam=clothShade(pants,.25);
    p.tube(seam,[[side*r*1.1,.020,.015],[side*r*1.17,-.058,.030],
      [side*r*.98,knee+.071,.044]],.008,5);
    lower.tube(seam,[[side*r*.81,knee-.022,.048],[side*r*.95,knee-.12,.040],
      [side*r*.77,-.575,.055]],.008,5);
  }
  fitBoot(foot,id,d,side,r);
};

function fitBoot(foot,id,d,side,r) {
  const shoe=d.shoe, sole=id==='sprinter'?0xe9c4a1:0x303b47;
  const highBoot=['ninja','capitao','almirante','mergulhador','faroleiro','mineiro'].includes(id);
  const bootTop=id==='geada'?-.586:highBoot?-.515:-.552;
  const bootStart=foot.geometries.length;
  uniformProfile(foot,[
    [bootTop,side*.012,.025,r*.66,r*.65,shoe],
    [bootTop-.017,side*.010,.025,r*.91,r*.89,clothShade(shoe,.17)],
    [bootTop-.040,side*.008,.031,r*.95,r*.92,shoe,.028],
    [-.632,side*.006,.049,r*.96,.110,shoe,.022],
    [-.667,side*.006,.091,r*1.09,.170,shoe,.016],
    [-.709,side*.005,.116,r*1.21,.200,shoe],
    [-.748,side*.004,.116,r*1.25,.205,shoe],
    [-.759,side*.004,.117,r*1.29,.209,sole],
    [-.782,side*.004,.117,r*1.27,.202,sole],
    [-.8,side*.004,.117,r*1.13,.178,sole],
  ],16);
  if(['marujo','roqueiro','maquinista','cartografo','apicultor','arqueiro','ilusionista','zelador'].includes(id))
    laceBoot(foot,d,foot.geometries[bootStart],r);
  if(id==='sprinter') {
    foot.tube(0xe87851,[[-r*.92,-.671,.137],[-r*.80,-.655,.184],[0,-.65,.237],
      [r*.80,-.655,.184],[r*.92,-.671,.137]],.015,7);
    foot.tube(0xffe2a6,[[-r*.76,-.695,.259],[0,-.687,.290],[r*.76,-.695,.259]],.013,7);
    for(let i=0;i<3;i++) foot.rod(0xece1b3,[-r*.38,-.619-i*.016,.124+i*.043],
      [r*.38,-.617-i*.016,.124+i*.043],.009,.009,6);
  } else if(id==='mergulhador') {
    // Lift the leading edge as the heel rocks forward. The ribs follow
    // the same plane so they cannot appear as prongs above the pavement.
    const lift=.24, toe=(x,t)=>[x,-.696+t*Math.sin(lift),.275+t*Math.cos(lift)];
    foot.poly(0x536f70,0,-.723,.28,[[-r,-.105],[r,-.105],[r*1.31,.111],
      [r*1.13,.135],[0,.114],[-r*1.13,.135],[-r*1.31,.111]],.034,.009,Math.PI/2-lift);
    for(const i of [-1,0,1]){
      foot.rod(0x819796,toe(i*.071,-.046),toe(i*.116,.102),.014,.007,7);
    }
  } else if(['mineiro','bruto','ferreiro','faroleiro','capitao','almirante','escudo'].includes(id)){
    const front=facing(foot.geometries[bootStart]);
    const band=[-1,-.5,0,.5,1].map(t=>{
      const x=side*.006+t*r*.79,y=-.623+.002*t;
      return [x,y,front(x,y)+(Math.abs(t)===1?-.023:.006)];
    });
    foot.tube(0x98704e,band,.022,10);
    foot.box(d.trim,side*.006,-.623,band[2][2]+.018,r*.46,.038,.016,0,-.65);
  }
};

// Markings fitted to the garment triangles retain their contact when the
// torso swings or the boot bends. These paths use the actual profile mesh,
// independent of the palette and other equipment in the same sculpture.
function garmentFitting(geometry){
  const surface=new THREE.Mesh(geometry), ray=new THREE.Raycaster();
  return (x,y,z,lift=.003)=>{
    markRay(ray,x,y,z);
    const hit=ray.intersectObject(surface,false)[0];
    return hit?.point.addScaledVector(ray.ray.direction,-lift).toArray();
  };
}
// The ice-blue centre is dyed directly into the skirt. A separate flat
// overlay can cut through its folds or cast diagonal shadows across the hem.
function frostInlay(p,d,rows,geometry,sides,inlay){
  const colors=geometry.attributes.color;
  const base=new THREE.Color(d.coat), paint=new THREE.Color(inlay.color);
  for(let row=0;row<rows.length;row++){
    const y=rows[row][0];
    if(y>.99||y<.35)continue;
    for(let i=-3;i<=3;i++){
      const j=row*sides+(i+sides)%sides;
      const tone=colors.getZ(j)/base.b;
      colors.setXYZ(j,paint.r*tone,paint.g*tone,paint.b*tone);
    }
  }
  // Follow the actual facets between the clasp and the hem. Half of the
  // braid's section sits under the dress surface to keep it firmly seated.
  const front=facing(geometry);
  const arch=new THREE.CatmullRomCurve3(inlay.braid.map(([x,y])=>V(x,y,0)));
  const points=arch.getPoints(20).map(({x,y})=>[x,y,front(x,y)+.009]);
  p.tube(d.trim,points,.019,24);
}

function finishGarment(p,id,d,rows,geometry,beltY){
  const fit=garmentFitting(geometry),shade=clothShade(d.coat,.23);
  const point=(y,a,lift)=>fit(Math.sin(a),y,Math.cos(a),lift);
  const path=(color,locations,r=.005)=>{
    const points=locations.map(([y,a,lift])=>point(y,a,lift));
    if(points.every(Boolean))p.tube(color,points,r,Math.max(4,points.length*2));
  };
  if(d.robe){
    const thread=new THREE.Color(d.trim).lerp(new THREE.Color(d.coat),.54);
    // The low border curves with the skirt and follows the sweep of the hem.
    const hem=rows.at(-1)[0];
    for(const [y,color] of [[hem+.033,shade],[hem+.063,thread]]){
      const points=Array.from({length:29},(_,i)=>[y,i*TAU/28,.004]);
      path(color,points,.005);
    }
    return;
  }
  if(id==='bomba')return; // the wooden keg covers the entire vest
  const keepers=id==='ninja'?[]:[-2.24,-.87,.87,2.24];
  for(const a of keepers){
    // These woven belt keepers bridge the leather belt into both pieces of
    // cloth. Two fine edge lines meet the sewn ends.
    const loops=Array.from({length:6},(_,i)=>[beltY+.060-i*.025,a,.007]);
    path(shade,loops,.016);
    for(const sign of [-1,1])path(clothShade(d.coat,.35),loops.map(([y,t,lift])=>[y,t+sign*.034,lift+.010]),.0034);
  }
  if(['marujo','escudo','bruto','medico','roqueiro','ninja','mineiro','zelador'].includes(id)){
    const yoke=Array.from({length:13},(_,i)=>[1.30-.028*Math.sin(i*Math.PI/12),2.04+i*.185,.003]);
    path(shade,yoke,.006);
    const seam=Array.from({length:7},(_,i)=>[1.265-i*(1.265-beltY-.11)/6,Math.PI,.003]);
    path(shade,seam,.005);
  }
}
function laceBoot(p,d,geometry,r){
  const fit=garmentFitting(geometry),lace=new THREE.Color(d.shoe).lerp(new THREE.Color(0xd3af78),.53);
  const y0=-.600,spacing=.018;
  const eye=(side,i)=>fit(side*r*(.36+.033*i),y0-i*spacing,.21,.004);
  for(let i=0;i<4;i++){
    const left=eye(-1,i),right=eye(1,i);
    if(!left||!right)continue;
    // Two rows of punched holes. The crossed cord sits just above the vamp.
    for(const point of [left,right])p.ball(0x4d4a46,...point,.009,.007,.005);
    if(i===3)continue;
    const nextLeft=eye(-1,i+1),nextRight=eye(1,i+1);
    if(!nextLeft||!nextRight)continue;
    for(const [a,b] of [[left,nextRight],[right,nextLeft]]){
      const mid=fit(0,(a[1]+b[1])/2,.21,.010);
      if(mid)p.tube(lace,[a,mid,b],.005,5);
    }
  }
}

// Plates and mechanical fittings retain flat faces but no longer meet along
// a razor edge. A small chamfer leaves the measured bounding box untouched.
const costumeBox=Sculpture.prototype.box;
Sculpture.prototype.box=function(c,x,y,z,sx,sy,sz,rz=0,rx=0,ry=0){
  const min=Math.min(sx,sy,sz);
  if(min<.048||Math.max(sx,sy,sz)<.15){
    costumeBox.call(this,c,x,y,z,sx,sy,sz,rz,rx,ry);
    return;
  }
  const bevel=Math.min(.012,min*.13);
  const w=sx/2-bevel,h=sy/2-bevel;
  const shape=new THREE.Shape();
  shape.moveTo(-w,-h);shape.lineTo(w,-h);shape.lineTo(w,h);shape.lineTo(-w,h);shape.closePath();
  const depth=sz-2*bevel;
  const g=new THREE.ExtrudeGeometry(shape,{depth,bevelSize:bevel,bevelThickness:bevel,
    bevelSegments:2,steps:1,curveSegments:1});
  g.translate(0,0,-depth/2);
  this.add(g,c,x,y,z,rx,ry,rz);
};
