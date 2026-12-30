/* Original additions to Broto Bravo's plant sculpture vocabulary.
 * This source is appended by export.mjs; shared petals, fruit skin, roots,
 * veins and stem constructors are supplied by plants.js.
 */
Object.assign(palettes, {
  maracuja:   {body:'#eeb648',leaf:'#458c45',light:'#acd267',dark:'#6e4c9b',trim:'#bd83d5',eye:'#493157',base:{leaf:'#438448',light:'#84b857',dark:'#306443'}},
  coco:       {body:'#a37248',leaf:'#327f48',light:'#8fd367',dark:'#5e4937',trim:'#e5d6aa',eye:'#382a23',base:{leaf:'#43894b',light:'#78b95e',dark:'#355c3a'}},
  lavanda:    {body:'#ae91d3',leaf:'#739c84',light:'#d2d6ef',dark:'#584a8c',trim:'#8d79ba',eye:'#43335d',base:{leaf:'#709b81',light:'#b4c7ac',dark:'#526e64'}},
  vitoria:    {body:'#e8c5de',leaf:'#308755',light:'#a4d998',dark:'#3c624c',trim:'#e9a3c8',eye:'#58405a',base:{leaf:'#559853',light:'#8bc76a',dark:'#395c48'}},
  bananeira:  {body:'#f1ca48',leaf:'#438c45',light:'#a2c950',dark:'#756336',trim:'#f5e5a5',eye:'#56432b',base:{leaf:'#509448',light:'#9bc764',dark:'#3c673f'}},
});

// SphereGeometry duplicates the UV cut and poles. Share their normals
// after the rind has been sculpted to avoid a bright line down the side.
function rindNormals(g){
  g.computeVertexNormals();
  const {widthSegments:width,heightSegments:height}=g.parameters;
  const normals=g.attributes.normal;
  for(let i=0;i<=height;i++){
    const first=i*(width+1),last=first+width;
    if(i===0||i===height){
      for(let j=first;j<=last;j++)normals.setXYZ(j,0,i===0?1:-1,0);
    }else{
      const n=V().fromBufferAttribute(normals,first).add(V().fromBufferAttribute(normals,last)).normalize();
      normals.setXYZ(first,n.x,n.y,n.z);
      normals.setXYZ(last,n.x,n.y,n.z);
    }
  }
}

// Radial folds converge inside the calyx. The front has a quiet disc
// for the expression, while the reverse of the flower carries the full fan.
function flowerCentre(m,x,y,z,sx,sy,sz,base,light,dark,lobes){
  const g=new THREE.SphereGeometry(1,lobes*6,20),pos=g.attributes.position,rgb=[];
  const paint=color(base),sun=color(light),shade=color(dark);
  for(let i=0;i<pos.count;i++){
    const vx=pos.getX(i),vy=pos.getY(i),vz=pos.getZ(i);
    const phase=lobes*Math.atan2(vx,vy)+.32*vz;
    const span=1-vz*vz, fold=(.5+.5*Math.cos(phase))**3;
    const relief=span*(1-THREE.MathUtils.smoothstep(vz,.12,.72));
    const r=1+.023*(fold-.4)*relief;
    pos.setXYZ(i,vx*r,vy*r,vz);
    const dye=paint.clone().lerp(shade,.23*(1-vy)+.29*relief*(1-fold))
      .lerp(sun,.31*Math.max(0,vy)+.25*relief*fold);
    rgb.push(...dye.toArray());
  }
  g.setAttribute('color',new THREE.Float32BufferAttribute(rgb,3));
  rindNormals(g);g.userData.surface=2;
  m.add(g,'#ffffff',V(x,y,z),V(sx,sy,sz),quat(),'skin');g.dispose();
}

// Continuous fruit skins with a darker blossom scar and gentle variation.
// The shape, the highlights and the longitudinal fibres share one surface.
function botanicalBerry(m,x,y,z,sx,sy,sz,base,light,dark,rib=0,q=quat(),scar=.23){
  const small=Math.max(sx,sy,sz)<.13;
  const g=new THREE.SphereGeometry(1,small?16:48,small?11:28),pos=g.attributes.position,rgb=[];
  const paint=color(base),sun=color(light),shade=color(dark);
  for(let i=0;i<pos.count;i++){
    const x=pos.getX(i),y=pos.getY(i),z=pos.getZ(i),a=Math.atan2(z,x);
    const grain=Math.cos(a*8+.42*y);
    const fibre=Math.pow(Math.max(0,grain),5);
    const polar=Math.pow(Math.max(0,y),18);
    const meridian=(.5-.5*Math.cos(8*a+.42*y))**4*(1-y*y);
    const cheek=THREE.MathUtils.smoothstep(z,.60,.91);
    const stemEnd=Math.max(0,-y)**6;
    const mottling=Math.sin(a*9+4*y)*Math.sin(7*y-a*2);
    const r=1+rib*(grain*(1-y*y)-.68*meridian*(1-cheek))-.045*polar;
    pos.setXYZ(i,x*r,y*(1-.027*polar),z*r);
    const c=paint.clone().lerp(sun,.12+.19*Math.max(0,y)+.045*mottling+rib*.9*fibre)
      .lerp(shade,scar*polar+.035*(1+Math.sin(a*16-y*5))+.23*rib*(1-grain));
    c.lerp(shade,(.22*meridian+.26*stemEnd)*(1-.87*cheek))
      .lerp(sun,.12*fibre*(1-y*y)*(1-cheek));
    rgb.push(...c.toArray());
  }
  g.setAttribute('color',new THREE.Float32BufferAttribute(rgb,3));
  rindNormals(g);g.userData.surface=2;
  m.add(g,'#ffffff',V(x,y,z),V(sx,sy,sz),q,'skin');g.dispose();
}
// Parametric shells for the held fruits. Each closed cross-section shares
// normals and vertex pigment; the relief remains part of the same rind.
function weaponSurface(m,steps,sides,point,paint,reverse=false,surface=0){
  const positions=[],colors=[],uv=[],indices=[];
  for(let i=0;i<=steps;i++){
    const t=i/steps;
    for(let j=0;j<sides;j++){
      const a=j/sides*2*PI;
      positions.push(...point(t,a));uv.push(j/sides,t);
      colors.push(...paint(t,a).toArray());
      if(i<steps){
        const x=i*sides+j,y=i*sides+(j+1)%sides;
        const tri=reverse?[x,x+sides,y,y,x+sides,y+sides]:[x,y,x+sides,y,y+sides,x+sides];
        indices.push(...tri);
      }
    }
  }
  for(const end of [0,steps]){
    const first=end*sides,center=positions.length/3,avg=V(0,0,0),rgb=V(0,0,0);
    for(let i=0;i<sides;i++){
      const k=(first+i)*3;
      avg.addScaledVector(V(...positions.slice(k,k+3)),1/sides);
      rgb.addScaledVector(V(...colors.slice(k,k+3)),1/sides);
    }
    positions.push(...avg.toArray());colors.push(...rgb.toArray());uv.push(.5,end/steps);
    for(let i=0;i<sides;i++){
      const a=first+i,b=first+(i+1)%sides;
      if((end===0)!==reverse)indices.push(center,b,a);else indices.push(center,a,b);
    }
  }
  const g=new THREE.BufferGeometry();
  for(const [name,data,stride] of [['position',positions,3],['color',colors,3],['uv',uv,2]])
    g.setAttribute(name,new THREE.Float32BufferAttribute(data,stride));
  g.setIndex(indices);g.computeVertexNormals();g.userData.surface=surface;
  m.add(g,'#ffffff',V(0,0,0),V(1,1,1),quat(),'skin');g.dispose();
}

function weaponPolar(a,r,y,z){
  return [Math.sin(a)*r,y+Math.cos(a)*r,z];
}

// Curved shell strips have pale inner edges and a denser colored exterior.
function weaponRindStrip(m,a,cy,z0,z1,shape,width,depth,colors,grain=0){
  const [base,light,inner]=colors.map(color);
  function outline(t,u){
    const span=width*(.10+.90*Math.sin(PI*t)**.48);
    return a+span*u+.024*Math.sin(4*PI*t);
  }
  weaponSurface(m,30,24,(t,v)=>{
    const u=Math.cos(v),h=Math.sin(v),angle=outline(t,u);
    const ribs=Math.pow(.5+.5*Math.cos(18*angle+.44*t),5);
    const r=shape(t)+(h*.5-.5)*depth+.008*u*u*Math.sin(PI*t)+grain*ribs;
    return weaponPolar(angle,r,cy,THREE.MathUtils.lerp(z0,z1,t));
  },(t,v)=>{
    const u=Math.cos(v),h=Math.sin(v),angle=outline(t,u);
    const fibre=Math.pow(.5+.5*Math.cos(18*angle+.44*t),5);
    const fleck=Math.pow(.5+.5*Math.sin(angle*43+t*12)*Math.cos(t*37-angle*8),8);
    return base.clone().lerp(light,.13+.24*t+.20*Math.abs(u)**6+(grain>0?.25*fibre:0))
      .lerp(inner,.86*(1-THREE.MathUtils.smoothstep(h,-.15,.60)))
      .multiplyScalar(.97-(grain>0?.17:.10)*fleck);
  },true,0);
}

// The flower's outer petals are thin vascular tissue, not separate tubes.
function weaponPetal(m,a,cy,z0,z1,r0,r1,width,bend,colors){
  const [base,tip,rib]=colors.map(color);
  const small=width<.025;
  weaponSurface(m,small?12:22,small?12:16,(t,v)=>{
    const u=Math.cos(v),h=Math.sin(v),span=.014+.986*Math.sin(PI*t)**.67;
    const r=THREE.MathUtils.lerp(r0,r1,t)+bend*Math.sin(PI*t)
      +width*span*(.17*h+.13*u*u+.028*Math.cos(t*PI*9)*u*u);
    const w=u*width*span;
    return [Math.sin(a)*r+Math.cos(a)*w,cy+Math.cos(a)*r-Math.sin(a)*w,THREE.MathUtils.lerp(z0,z1,t)];
  },(t,v)=>{
    const u=Math.cos(v),h=Math.sin(v),mid=Math.pow(1-Math.abs(u),9)*Math.sin(PI*t);
    const vein=Math.pow(.5+.5*Math.cos(PI*(t*7-Math.abs(u)*2)),9);
    return base.clone().lerp(tip,.08+.63*t+.13*Math.abs(u)+.07*h)
      .lerp(rib,.29*mid+.12*vein*(1-Math.abs(u))).multiplyScalar(h<0?.86:1);
  },true,1);
}

// The polished seeds and cherries have a shallow blossom indentation and
// internal highlights baked into the tissue. Tiny fruits use 12 rings.
function weaponBerry(m,center,size,a,colors,facets=0,shine=false){
  const [base,light,dark]=colors.map(color);
  const small=Math.max(...size)<.037;
  const g=new THREE.SphereGeometry(1,small?12:16,small?8:11),pos=g.attributes.position,rgb=[];
  for(let i=0;i<pos.count;i++){
    const x=pos.getX(i),y=pos.getY(i),z=pos.getZ(i),theta=Math.atan2(z,x);
    const groove=Math.cos(theta*5),spot=Math.pow(Math.max(0,y),22);
    const r=1+facets*groove*(1-y*y);
    pos.setXYZ(i,x*r,y*(1-.06*spot),z*r);
    const glint=Math.exp(-(((x+.34)/.37)**2+((y-.25)/.44)**2+((z-.67)/.53)**2));
    const tint=base.clone().lerp(light,.12+.37*glint+.15*Math.max(0,y))
      .lerp(dark,.17*(1-y)*.5+.58*spot+.06*Math.max(0,-groove));
    rgb.push(...tint.toArray());
  }
  g.setAttribute('color',new THREE.Float32BufferAttribute(rgb,3));
  g.computeVertexNormals();g.userData.surface=shine?6:0;
  m.add(g,'#ffffff',V(...center),V(...size),quat(0,0,-a),'skin');g.dispose();
}

function weaponFiber(m,points,radii,paint){
  const line=new THREE.CatmullRomCurve3(points.map(p=>V(...p)));
  const n=Math.max(6,points.length*3),sides=10,frames=line.computeFrenetFrames(n,false);
  const base=color(paint),highlight=base.clone().lerp(color('#e1ecab'),.23);
  weaponSurface(m,n,sides,(t,a)=>{
    const j=Math.round(t*n),k=t*(radii.length-1),i=Math.min(Math.floor(k),radii.length-2);
    const r=THREE.MathUtils.lerp(radii[i],radii[i+1],k-i);
    return line.getPointAt(t).addScaledVector(frames.normals[j],r*Math.cos(a))
      .addScaledVector(frames.binormals[j],r*Math.sin(a)).toArray();
  },(t,a)=>base.clone().lerp(highlight,.18+.35*t+.12*Math.cos(a*3)),false,0);
}


function passionBloom(m,cx,cy,cz,scale,front=true){
  const r=scale;
  for(let i=0;i<10;i++){
    const a=i*PI/5, x=Math.sin(a),y=Math.cos(a);
    leaf(m,[cx+x*.11*r,cy+y*.11*r,cz],[cx+x*.56*r,cy+y*.56*r,cz-.06*r],.153*r,i%2?'#f4e2ec':'#dcd5da',-.15,.20,[0,0,1],'skin',true);
  }
  for(let i=0;i<32;i++){
    const a=i*2*PI/32, x=Math.sin(a),y=Math.cos(a);
    growth(m,[[cx+x*.19*r,cy+y*.19*r,cz+.06*r],[cx+x*.31*r,cy+y*.31*r,cz+.125*r],
      [cx+x*.43*r,cy+y*.43*r,cz+.055*r]],[.015*r,.014*r,.004*r],i%3?'#8b4fc7':'#b896e0','skin');
    ball(m,cx+x*.42*r,cy+y*.42*r,cz+.06*r,.015*r,.015*r,.019*r,'#efe7ed','skin',quat(),true);
  }
  ball(m,cx,cy,cz+.085*r,.22*r,.21*r,.12*r,'#adbc57','skin');
  for(let i=0;i<5;i++){
    const a=i*2*PI/5+.2, x=Math.sin(a),y=Math.cos(a);
    rod(m,[cx+x*.09*r,cy+y*.09*r,cz+.18*r],[cx+x*.23*r,cy+y*.23*r,cz+.25*r],.021*r,'#87a247','skin');
    ball(m,cx+x*.245*r,cy+y*.245*r,cz+.27*r,.069*r,.034*r,.028*r,'#e2bb3a','skin',quat(0,0,-a));
  }
}
function maracujaActor(m,p) {
  roots(m,p,.5,.42,8);rosette(m,p,.77,.60,.15,7,.30,.18);
  stem(m,[[0,.17,-.04],[-.13,.45,-.04],[-.17,.66,-.035],[-.11,1.06,-.06]],[.134,.112,.085,.054],p);
  botanicalBerry(m,0,1.17,.04,.44,.52,.40,'#efb845','#ffdf7b','#b37736',.013);
  const fit=plantSurface(m,.424);
  organicFace(m,p,1.29,.424,.32,.085,.118,'dreamy',0,0,false,fit);
  mouth(m,p,0,1.093,.446,.08,'purse',fit);
  for(let i=0;i<15;i++){
    const a=i*2.399,yy=(i%5-2)*.142;
    const rad=Math.sqrt(1-Math.pow(yy/.52,2));
    if(Math.cos(a)<.55) ball(m,.437*rad*Math.sin(a),1.17+yy,.04+.396*rad*Math.cos(a),.014,.012,.009,'#f5d776','skin',quat(),true);
  }
  // The entire coronet moves from the socket in the rind, so a gust
  // cannot open a gap between the stem, sepals, stamens or petals.
  flutter(m,[.044,1.60,.015],b=>{
    growth(b,[[.044,1.58,.015],[.099,1.73,-.016],[.176,1.935,.065],[.177,1.986,.155]],
      [.044,.042,.045,.063],'#53834b','skin',0,true);
    ball(b,.177,1.988,.180,.109,.092,.10,'#82ad4c','skin');
    for(let i=0;i<5;i++){
      const a=i*PI*.4;
      leaf(b,[.177,1.988,.157],[.177+Math.sin(a)*.266,1.988+Math.cos(a)*.266,.115],.067,
        i%2?'#6da641':'#589343',.04,.22,[0,0,1],'skin',true);
    }
    passionBloom(b,.177,1.988,.257,.624);
  },.058,1.8);
  for(const side of [-1,1]){
    const joint=[-.11,.41,-.04];
    const fork=[side*.44,.525,.132],bud=[side*.63,.73,.278];
    // A paired bract grows across the fork and tucks under each pedicel.
    leaf(m,[-.094,.345,.018],[-.102+side*.174,.495,.074],.050,
      p.light,.09,.22,[0,0,1],'skin',true);
    growth(m,[joint,[side*.26,.461,-.008],fork,[side*.614,.655,.246]],[.074,.052,.043,.033],p.leaf,'skin',.048,true);
    ball(m,...bud,.175,.203,.16,side>0?'#aa74bf':'#f1bb43','skin');
    const calyx=V(side*.53,.59,.194);
    const axis=V(side*.614,.655,.246).sub(V(...fork)).normalize();
    const across=V(0,1,0).cross(axis).normalize(), up=axis.clone().cross(across).normalize();
    for(let j=0;j<4;j++){
      const a=j*PI/2+.8;
      const radial=across.clone().multiplyScalar(Math.sin(a)).addScaledVector(up,Math.cos(a));
      const tip=calyx.clone().addScaledVector(axis,.025).addScaledVector(radial,.145);
      leaf(m,calyx.toArray(),tip.toArray(),.043,'#5e9b49',.08,.25,radial.toArray(),'skin');
    }
    const leafJoint=[side*.36,.81,-.27];
    growth(m,[[-.163,.646,-.032],[side*.13,.69,-.11],leafJoint],[.033,.027,.018],p.leaf,'skin',0,true);
    flutter(m,leafJoint,b=>{
      // The three petioles fan out from a shared moving socket. Give the
      // blades distinct attachment points before their broad edges unfold.
      for(const [angle,length,width,paint] of [[2,.44,.077,p.light],[44,.53,.086,p.leaf],[86,.55,.077,p.light]]){
        const a=angle*PI/180;
        const at=t=>[side*(.36+t*Math.cos(a)),.81+t*Math.sin(a),-.27-.11*t];
        const root=at(.104);
        growth(b,[leafJoint,at(.052),root],[.015,.011,.008],p.leaf,'skin',0,true);
        foliage(b,p,root,at(length),width,.16,paint,[0,0,-1]);
      }
      const spiral=[];
      for(let i=0;i<17;i++){
        const a=i/16*2.3*PI,rr=.12*(1-i*.043);
        spiral.push([side*(.66+Math.cos(a)*rr),.93+Math.sin(a)*rr,.03]);
      }
      pipe(b,[leafJoint,[side*.45,.83,-.075],...spiral],.014,p.leaf,'skin');
    },.07,1.6);
  }
}
// Actors face +Z and the player looks down -Z. Keep the yellow fruit on
// the plant's own right, mirroring X exactly once between cameras.
function twinBuds(id) {
  const root=new THREE.Group();
  root.name='fps';
  let muzzle;
  for(const side of [-1,1]){
    const m=new Model(),p=palettes[id];
    const end=buds[id](m,p,side);
    m.finish();
    m.root.name=side<0?'pod-a':'pod-b';
    const tip=new THREE.Object3D();
    tip.name=side<0?'tip-a':'tip-b';
    tip.position.set(...end);m.root.add(tip);
    if(side<0)muzzle=tip;
    plantFuel(m.root,id,p,end);
    root.add(m.root);
  }
  return {root,muzzle};
}

function budArm(m,side,green){
  const c=green?['#22624a','#4a9645','#86b34c']:['#714687','#ab7eca','#dab0dd'];
  const s=budSection;
  budLoft(m,[s(.432,.053,.064,-.446,c[0],-side*.111),
    s(.345,.058,.074,-.205,c[1],-side*.066),s(.248,.054,.062,-.064,c[1],-side*.023),
    s(.175,.049,.05,-.014,c[2]),s(.090,.044,.048,.006,c[0])],
    (a,t,z,paint)=>{
      const rib=(.5+.5*Math.cos(a*7+.4*t))**4;
      paint.multiplyScalar(.92+.18*rib+.038*Math.sin(36*a+t*3));
      return {radius:1+.043*rib};
    },60,9);
}
function maracujaBud(m,p,side){
  budArm(m,side,true);
  const s=budSection, violet=side>0;
  const base=violet?'#9f63b7':'#f5b436', lit=violet?'#d39bd3':'#ffe471';
  const shade=color(violet?'#602e72':'#ac511a');
  // Rounded passionfruit with a speckled skin and small, cupped sepals.
  budLoft(m,[s(.149,.039,.035,-.01,'#80a647'),s(.118,.085,.086,.008,base),
    s(.061,.122,.13,.019,base),s(-.033,.14,.156,.029,base),
    s(-.126,.13,.145,.037,lit),s(-.207,.09,.097,.042,base),
    s(-.24,.042,.044,.042,'#99b24f')], (a,t,z,paint)=>{
      const freckle=Math.pow(.5+.5*Math.cos(a*39+t*18)*Math.sin(t*78-a*13),7);
      const lobe=.5+.5*Math.cos(6*a+t*.3);
      paint.lerp(shade,.32*freckle+.105*lobe*lobe+.15*(1-t)**3)
        .multiplyScalar(1+.052*Math.sin(a*12+t*.44));
      return {radius:1+.013*lobe-.018*freckle};
    },92,9);
  for(let i=0;i<5;i++){
    budBlade(m,i*PI*.4+.24,.02,[[.154,.032,.004],[.116,.098,.045],
      [.078,.126,.041],[.026,.157,.024],[-.036,.174,.001]],
      {base:'#6b9e39',edge:'#abd45b',root:'#25603c',vein:'#cade81',back:'#437a46',
       texture:'leaf',compact:true,thick:.005,cup:.009});
  }
  budThroat(m,0,.042,-.273,.053,'#618c4b','#e8dc92','#614033',6);
  return [0,.042,-.273];
}

function palmFrond(m,p,a,b,width,arch=.22){
  // Flex the entire midrib, carrying even its smallest leaflets along.
  anchored(m,'wind-leaf',a,b,blade=>palmBlade(blade,p,a,b,width,arch));
}
function palmBlade(m,p,a,b,width,arch){
  const start=V(...a),end=V(...b),axis=end.clone().sub(start),flat=V(axis.x,0,axis.z).normalize(),side=V(flat.z,0,-flat.x);
  const points=[];
  const spine=t=>start.clone().addScaledVector(axis,t).add(V(0,Math.sin(PI*t)*arch,0));
  for(let i=0;i<=8;i++) points.push(spine(i/8).toArray());
  pipe(m,points,.022,p.light,'skin');
  for(let i=0;i<9;i++){
    const t=.10+i*.092,central=spine(t),spread=width*(.42+.64*Math.sin(PI*t));
    for(const s of [-1,1]){
      const tip=central.clone().addScaledVector(flat,.17).addScaledVector(side,spread*s).add(V(0,-.24*Math.sin(PI*t)-.08,0));
      leaf(m,central.toArray(),tip.toArray(),width*.23,i%2===0?p.light:p.leaf,.13,.20,[0,1,0],'skin',true);
    }
  }
}
function cocoActor(m,p){
  roots(m,p,.6,.47,10);rosette(m,p,.72,.57,.16,7,.31,.038);
  // Raised leaf scars follow each section of the curved trunk. There are
  // no separate rings, including at the narrow end of the palm.
  const trunk=[];
  for(let i=0;i<=9;i++){
    const t=i/9, y=.13+t*1.70,x=.274*Math.sin(t*PI*.95)+.08*t, z=-.09-.12*t;
    const r=.122+.11*(1-t)**3+.048*t**7;
    trunk.push([y,x,z,r,r*.93,i%2?'#8c6439':'#906136'],[y+.021,x,z,r*.99,r*.92,'#c19257'],
      [y+.055,x,z,r*.951,r*.91,'#9a693c']);
    if(i<9)trunk.push([y+.144,x+.034*Math.cos(t*PI),z-.01,r*.863,r*.82,'#aa7d47']);
  }
  fruitProfile(m,trunk,'#ac7842',.018);
  growth(m,[[.124,1.82,-.203],[-.09,1.866,.073],[-.124,1.66,.218]],
    [.093,.067,.073],'#698b34','skin',.03,true);
  // A single large, textured nut below the canopy. Smaller green fruit
  // grow together from a branch at the back, well above the cheeks.
  const cx=-.12,cy=1.254,cz=.246;
  fruitProfile(m,[
    [.801,-.092,.247,.052,.063],[.823,-.094,.246,.159,.158],[.898,-.114,.247,.287,.254],
    [1.004,cx,cz,.38,.336],[1.153,cx,cz,.438,.386],[1.307,cx,cz,.444,.398],
    [1.455,cx,cz,.398,.372],[1.589,cx,cz,.304,.286],[1.672,cx,cz,.181,.182],[1.70,cx,cz,.08,.088]
  ],'#99562e',.019,(a,t)=>{
    // Dense coir follows the husk ribs. Long dark fibres break up towards
    // both ends, where the shell meets the flower scar and the stem.
    const strand=(.5+.5*Math.cos(14*a+.75*Math.sin(5*t+a)))**3;
    const seam=(.5-.5*Math.cos(3*a+.23*Math.sin(t*3)))**8;
    const cheek=THREE.MathUtils.smoothstep(Math.cos(a),.47,.84);
    const grain=(1-.86*cheek)*Math.sin(PI*t);
    return color('#99562e').lerp(color('#572913'),.44*(1-grain)*Math.abs(2*t-1)+.63*seam*grain)
      .lerp(color('#e19755'),.43*strand*grain+.11*t);
  });
  const fit=plantSurface(m,.58);
  const eyes={...p,light:'#d19357',eye:'#3c221e',dark:'#49241d',body:'#98522e'};
  organicFace(m,eyes,1.31,.6,.327,.104,.117,'gruff',cx,0,true,fit);
  mouth(m,eyes,cx,1.124,.616,.103,'gruff',fit);
  for(let i=0;i<11;i++){
    const dx=-.324+.0648*i, hi=1.512+.103*Math.cos(dx*4.1);
    const lo=1.01-.108*Math.cos(dx*4.1);
    for(const [y,dir] of [[hi,-1],[lo,1]]){
      const path=[];
      for(let j=0;j<5;j++){
        const v=y+dir*(.054+.044*(.5+.5*Math.sin(i*2.9)))*j/4;
        const x=cx+dx*(1-.38*Math.abs(v-cy)*1.85)+.004*Math.sin(j*.6+i);
        path.push([x,v]);
      }
      pipe(m,facePath(fit,path,-.002),.0065,i%2?'#723920':'#c98549','skin');
    }
  }
  for(const s of [-1,1])for(let k=0;k<3;k++){
    const x=cx+s*(.26+.034*k), y=1.162+.035*Math.sin(k*3.5+.4);
    plantEyeDome(m,fit,x,y,.014,.011,'#e6a563',.24,.002,.004,'skin');
  }
  for(let i=0;i<6;i++){
    const a=i*PI/3,x=Math.sin(a),z=Math.cos(a);
    const back=i===3, seat=back?.115:.055;
    leaf(m,[cx+x*seat,back?1.692:1.705,cz+z*seat],
      [cx+x*.25,1.665,cz+z*.25],.093,
      i%2?'#83b742':'#54792b',.08,.27,[x,.5,z],'skin',true);
  }
  const root=[.124,1.825,-.205];
  for(const [i,[x,y,z,r]] of [[.498,1.562,-.202,.166],[.338,1.64,.004,.124],[.61,1.721,-.322,.115]].entries()){
    flutter(m,root,b=>{
      growth(b,[root,[x-.085,1.845,z],[x,y+r*.71,z]],[.044,.032,.021],'#91ad3a','skin',.016,true);
      ball(b,x,y,z,r,r*1.18,r*.93,i?'#9ab638':'#74a536','skin',quat(0,0,.32));
      ball(b,x+.039,y-r*1.07,z+.012,r*.195,r*.12,r*.16,'#78602b','matte',quat(0,0,.25));
    },.037,1.64+i*.14);
  }
  const canopy=[.124,1.99,-.205];
  growth(m,[root,[.124,1.91,-.205],canopy],[.09,.075,.055],p.leaf,'skin',0,true);
  for(let i=0;i<8;i++){
    const a=(i+.58)*PI/4,x=Math.sin(a),z=Math.cos(a);
    const len=.85+.092*Math.sin(i*1.52);
    const aboveFruit=i===2;
    flutter(m,canopy,b=>palmFrond(b,p,canopy,
      [.12+x*len,1.99+.18*z+.099*(i%2)+(aboveFruit?.12:0),-.21+z*len],.162,aboveFruit?.35:.22),.049,1.28+i*.078);
  }
}
function cocoBud(m,p){
  fpsStem(m,p,.113);
  const cy=.025;
  // Fibers and the major three husk seams are sculpted across the whole nut.
  const radius=t=>.069+.098*Math.sin(PI*t)**.62;
  weaponSurface(m,58,96,(t,a)=>{
    const shell=Math.cos(a*3+.25),grain=Math.pow(.5+.5*Math.cos(a*24+.65*t),5);
    const r=radius(t)*(1+.055*shell)+.0045*grain*Math.sin(PI*t);
    return weaponPolar(a,r,cy,.143-.432*t);
  },(t,a)=>{
    const rib=Math.pow(.5+.5*Math.cos(a*3+.25),3);
    const fibre=Math.pow(.5+.5*Math.cos(a*24+.65*t),4);
    const crease=Math.pow(.5-.5*Math.cos(a*24+.65*t),7);
    const hair=Math.pow(.5+.5*Math.cos(a*48+.83*t+Math.sin(t*14)*.24),7);
    const knot=.5+.5*Math.sin(t*23+3*Math.sin(a*8));
    return color('#523a2e').lerp(color('#d0a76e'),.12+.23*rib+.38*fibre+.10*knot+.14*hair)
      .lerp(color('#4d3024'),.37*crease).multiplyScalar(.88+.17*Math.sin(PI*t));
  },false,7);
  // The three opened husk lips expose the straw-colored inner fibers at the front.
  for(let i=0;i<6;i++){
    const a=i*2*PI/6,root=weaponPolar(a,.119,cy,-.132),end=weaponPolar(a,.151,cy,-.37);
    anchored(m,'weapon-petal',root,end,b=>{
      weaponRindStrip(b,a,cy,-.132,-.385,t=>.117+.034*Math.sin(PI*t)+.028*t,.39,.024,
        i%2?['#86653c','#d6b47d','#e9d5a1']:['#a57e45','#edca87','#ead5a5'],.0045);
    });
  }
  ball(m,0,cy,-.28,.132,.126,.046,'#e6d4aa','skin');
  // Three germination eyes merge into the dark firing throat.
  for(let i=0;i<3;i++){
    const a=i*PI*2/3;
    const eye=weaponPolar(a,.111,cy,-.324);
    weaponBerry(m,eye,[.028,.026,.013],a,['#594332','#8a6e4d','#382a29'],.02);
  }
  socket(m,0,.025,-.34,.103,'#b59b61','#5a4933');
  return [0,.025,-.43];
}

function lavenderSpike(m,p,x,base,z,height,lean=0){
  // Lavender blooms in whorls. Each floret grows from the same centre
  // line as its stem and flares into five pale lobes around a shaded cup.
  const stalk=[[x,base,z],[x+lean*.4,base+height*.56,z],[x+lean,base+height,z]];
  const line=new THREE.CatmullRomCurve3(stalk.map(point=>V(...point)));
  stem(m,stalk,[.029,.024,.008],p,false);
  const xyz=[],uv=[],rgb=[],indices=[], count=height<1 ? 4:7, sides=10;
  const rings=[[0,.006,'#796d9a'],[.27,.030,'#675395'],[.60,.039,'#8864be'],
     [.78,.035,'#bb89e2'],[.96,.043,'#dcaff1'],[1,.034,'#e2c5f9'],
     [.87,.021,'#ac77d0'],[.78,.001,'#643973']];
  for(let j=0;j<count;j++) {
    const t=j/(count-1), n=j===count-1?3:5;
    for(let i=0;i<n;i++) {
      const angle=i*2*PI/n+j*2.39+x*8,dx=Math.sin(angle),dz=Math.cos(angle);
      const at=line.getPointAt(.46+.475*t+.011*Math.sin(2*angle));
      const reach=(.096-.041*t)*(1+.09*Math.cos(angle+0.9));
      const delta=V(dx*reach+lean*.039,.106-.013*t,dz*reach);
      const tangent=V(dz,0,-dx), plane=tangent.clone().cross(delta).normalize();
      const scale=(.94-.21*t)*(1+.079*Math.sin(i+j*5));
      for(let row=0;row<rings.length;row++){
        const [h,r,paint]=rings[row];
        for(let k=0;k<sides;k++){
          const a=2*PI*k/sides, lip=k%2&&row>=4&&row<=5;
          const v=at.clone().addScaledVector(delta,lip?h-.134:h)
            .addScaledVector(tangent,r*scale*Math.cos(a))
            .addScaledVector(plane,r*scale*Math.sin(a));
          xyz.push(...v.toArray());uv.push(k/sides,h);
          rgb.push(...color(paint).multiplyScalar(scale+.22*t).toArray());
          if(row>0){
            const c=xyz.length/3-1,d=k===sides-1?c-sides+1:c+1;
            indices.push(c-sides,c,d-sides,d-sides,c,d);
          }
        }
      }
    }
  }
  const g=new THREE.BufferGeometry();
  g.setAttribute('position',new THREE.Float32BufferAttribute(xyz,3));
  g.setAttribute('color',new THREE.Float32BufferAttribute(rgb,3));
  g.setAttribute('uv',new THREE.Float32BufferAttribute(uv,2));
  g.setIndex(indices);g.computeVertexNormals();g.userData.surface=1;
  m.add(g,'#ffffff',V(0,0,0),V(1,1,1),quat(),'skin');g.dispose();
  return line;
}
function lavandaActor(m,p){
  roots(m,p,.48,.38,8);
  rosette(m,p,.61,.47,.12,9,.23,.02);
  for(const s of [-1,1])for(let j=0;j<3;j++){
    const z=-.22+j*.135,x=s*(.10+j*.047),lean=s*(.218+j*.104),height=1.72-j*.291;
    flutter(m,[x,.156,z],b=>{
      const stalk=lavenderSpike(b,p,x,.156,z,height,lean);
      for(let n=0;n<3;n++){
        const y=.372+n*.136, joint=stalk.getPointAt((y-.156)/height);
        leaf(b,joint.toArray(),
          [joint.x+s*(.18+n*.02),joint.y+.109,joint.z+.074],.034,n%2?p.leaf:'#9cb6a0',.04,.20,[0,1,1],'skin',true);
      }
    },.041,1.94+j*.105);
  }
  stem(m,[[0,.16,0],[-.045,.58,.025],[0,1.18,.07]],[.087,.068,.11],p);
  flowerCentre(m,0,1.26,.09,.29,.35,.248,'#b19cda','#ead6ff','#604393',6);
  const fit=plantSurface(m,.335);
  organicFace(m,p,1.32,.338,.231,.064,.088,'serene',0,0,false,fit);
  mouth(m,p,0,1.16,.353,.065,'calm',fit);
  flutter(m,[0,1.54,.08],b=>lavenderSpike(b,p,0,1.53,.08,.65,-.08),.11,1.7);
}
// Lavender's tiny tubes end in lobed lips with a recessed center. The
// corolla and its dark cup are one continuous surface along each calyx.
function weaponFloret(m,root,tip,r,variant){
  const start=V(...root),axis=V(...tip).sub(start),length=axis.length(),y=axis.clone().normalize();
  const x=y.clone().cross(V(0,0,1)).normalize(),z=x.clone().cross(y).normalize();
  const rows=[[0,.14,'#6d668f'],[.16,.58,'#74668e'],[.40,.75,'#7052a0'],
    [.66,.77,'#8b67c4'],[.89,1,'#bf9ce8'],[1,.98,'#e4c2ef'],[.87,.58,'#ad79d5'],[.72,.06,'#674183']];
  const positions=[],colors=[],uv=[],indices=[],sides=15;
  for(let i=0;i<rows.length;i++){
    const [t,width,paint]=rows[i];
    for(let j=0;j<sides;j++){
      const a=j/sides*2*PI,lip=(i===4||i===5)?.085*Math.cos(a*5):0;
      const q=start.clone().addScaledVector(y,(t+lip)*length)
        .addScaledVector(x,r*width*Math.cos(a)).addScaledVector(z,r*width*Math.sin(a));
      positions.push(...q.toArray());uv.push(j/sides,t);
      const c=color(paint).lerp(color(variant?'#a497dd':'#c394e4'),.17+.08*Math.cos(a*5));
      colors.push(...c.toArray());
      if(i<rows.length-1){
        const a=i*sides+j,b=i*sides+(j+1)%sides;
        indices.push(a,a+sides,b,b,a+sides,b+sides);
      }
    }
  }
  const g=new THREE.BufferGeometry();
  for(const [name,data,stride] of [['position',positions,3],['color',colors,3],['uv',uv,2]])
    g.setAttribute(name,new THREE.Float32BufferAttribute(data,stride));
  g.setIndex(indices);g.computeVertexNormals();g.userData.surface=0;
  m.add(g,'#ffffff',V(0,0,0),V(1,1,1),quat(),'skin');g.dispose();
}
function lavandaBud(m,p){
  fpsStem(m,p,.071);
  const cy=.04;
  growth(m,[[0,.019,.116],[0,.026,.024],[0,cy,-.18],[0,cy,-.38]],
    [.052,.062,.046,.036],'#789a79','skin',.08,true);
  for(let i=0;i<6;i++){
    const a=i*PI/3;
    const root=weaponPolar(a,.044,cy,.071),end=weaponPolar(a,.102,cy,-.36);
    anchored(m,'weapon-petal',root,end,b=>{
      // Each side spike branches from the central stem and then carries
      // staggered pairs of lavender flowers right along the visible shaft.
      growth(b,[root,weaponPolar(a,.079,cy,-.04),weaponPolar(a,.087,cy,-.22),
        weaponPolar(a,.078,cy,-.377)],[.019,.015,.012,.004],'#72886f','skin',.06,true);
      weaponPetal(b,a,cy,.071,-.134,.043,.113,.027,.017,['#4e806f','#a1bea2','#b9c7a7']);
      for(let j=0;j<5;j++){
        const z=.016-j*.079,r=.076+.013*Math.sin(PI*j/4);
        for(const side of [-1,1]){
          const ang=a+side*.17;
          const base=weaponPolar(ang,r-.010,cy,z);
          const tip=weaponPolar(ang,r+.041-j*.0025,cy,z-.064+.003*side);
          weaponPetal(b,ang,cy,z+.014,z-.039,r-.009,r+.023,.019,.004,['#61846f','#9fafa1','#b6c8ae']);
          weaponFloret(b,base,tip,.021-.001*j,(i+j+side)%2===0);
        }
      }
    });
  }
  seedFlower(m,0,.04,-.37,.062,'#cba5e9','#e6c6ed',6,.07);
  socket(m,0,.04,-.43,.045,'#d4cae6','#806aa7');
  return [0,.04,-.48];
}


// Five continuous fleshy ridges form the fruit's star cross-section.

// A single surface covers the leaf, its raised lip and the underside. All
// ribs follow that surface, including the slightly curled tips at the notch.
function lilyDisk(m,x,y,z,rx,rz) {
  const pos=[],colors=[],uv=[],indices=[],n=64;
  const profile=[[.01,0],[.33,.008],[.62,.004],[.84,.013],[.92,.025],
    [.955,.053],[.97,.107],[.978,.145],[.99,.156],[1,.148],
    [1,.109],[.991,.05],[.97,.006],[.93,-.022],[.65,-.04],[.32,-.072],[.01,-.09]];
  const point=(a,t,h)=> {
    const r=t*(1+.013*Math.sin(8*a)+.007*Math.cos(13*a));
    return [x+rx*r*Math.sin(a),y+h+.017*Math.cos(3*a)*t+.009*Math.sin(9*a)*t*t,z+rz*r*Math.cos(a)];
  };
  for(let k=0;k<profile.length;k++) for(let j=0;j<=n;j++) {
    const a=.155+j/n*(2*PI-.31),[r,h]=profile[k];
    pos.push(...point(a,r,h));
    const tint=k<6?color('#237461').lerp(color('#85c94b'),r*.8 + .07*Math.cos(a*14)):
      k<11?color('#7eb94c').lerp(color('#dbed88'),Math.max(0,1-Math.abs(k-8)*.37)):
      color('#385347').lerp(color('#7d5052'),.35+.23*Math.cos(16*a));
    colors.push(tint.r,tint.g,tint.b);uv.push(j/n,k/profile.length);
    if(k<profile.length-1&&j<n){const i=k*(n+1)+j;indices.push(i,i+n+1,i+1,i+1,i+n+1,i+n+2);}
  }
  for(const j of [0,n]) {
    const edge=k=>k*(n+1)+j;
    for(let k=0;k<8;k++) {
      const tri=[edge(k),edge(k+1),edge(16-k),edge(k+1),edge(15-k),edge(16-k)];
      if(j===n)tri.reverse();
      indices.push(...tri);
    }
  }
  const g=new THREE.BufferGeometry();
  for(const [key,buffer,stride] of [['position',pos,3],['color',colors,3],['uv',uv,2]])
    g.setAttribute(key,new THREE.Float32BufferAttribute(buffer,stride));
  g.setIndex(indices);g.computeVertexNormals();
  g.userData.surface=1; m.add(g,'#ffffff',V(0,0,0),V(1,1,1),quat(),'skin');g.dispose();
  for(let i=0;i<14;i++){
    const a=.17+i*(2*PI-.34)/13;
    pipe(m,[point(a,.035,.01),point(a,.33,.012),point(a,.64,.009),point(a,.84,.016),point(a,.94,.04)],.009,'#abd95a','skin');
    pipe(m,[point(a,.07,-.084),point(a,.32,-.069),point(a,.65,-.042),point(a,.925,-.023)],.015,'#905e52','skin');
    for(const sign of [-1,1])if(i+sign>=0 && i+sign<14){
      pipe(m,[point(a,.43,.01),point(a+.094*sign,.54,.008),point(a+.206*sign,.68,.011)],.005,'#93c851','skin');
    }
  }
  for(const [a,r,s] of [[.77,.6,.058],[.61,.67,.025],[-1.1,.78,.043],[2.8,.67,.032]]){
    const [u,v,w]=point(a,r,.014);
    ball(m,u,v+s*.23,w,s,s*.76,s,'#62cdac','glass');
    ball(m,u-s*.36,v+s*.84,w+s*.4,.24*s,.17*s,.20*s,'#e3fff3','glass',quat(),true);
  }
}

// Petals grow from the same cup. Their rounded cross-sections are folded
// towards its centre. A lower, shorter row in front keeps the face clear.
function waterPetal(m,a,ring) {
  const x=Math.sin(a), z=Math.cos(a), front=(1+z)*.5;
  const opening=ring===0?0:Math.min(1,1+z);
  // Seat each whorl at a different radius and height in the cup.
  const reach=[.81,.618,.445][ring]*(1-.23*front**4)+.05*opening;
  const h=[.58,.91,1.11][ring]*(1-.92*front**(ring===0?2.9:2.4));
  const foot=[.729,.898,1.002][ring], socket=[.158,.122,.068][ring];
  const width=[.19,.171,.126][ring], slope=[.20,.24,.214][ring];
  const root=[x*socket,foot,z*socket], end=[reach*x,foot+h,reach*z];
  anchored(m,'rosette-leaf',root,end,b=>{
    const pos=[],uv=[],colors=[],indices=[],uCount=16,vCount=14;
    const dark=color(['#b34080','#dc5a9d','#ed88a7'][ring]);
    const light=color(['#ffafce','#ffe1ee','#fff3db'][ring]);
    for(let i=0;i<=uCount;i++)for(let j=0;j<vCount;j++){
      const t=i/uCount, b=j*2*PI/vCount, s=Math.sin(b), w=Math.cos(b);
      const profile=.012+Math.sin(t*PI)**.77*(.89+.22*t);
      const ang=a+.038*t*(1-t)*4;
      const fold=(.043*w*w+.018*s)*profile;
      const arch=[.038,.105,.111][ring]*opening*Math.sin(PI*t)**.8;
      const r=socket+(reach-socket)*t + (.093-.038*front)*Math.sin(t*PI)+arch-fold*h;
      // Leave lateral clearance for independent twist and bending.
      const across=Math.min(width*profile,r*slope)*w;
      pos.push(Math.sin(ang)*r+Math.cos(ang)*across,foot+h*(.28*t+.72*t*t)+fold*reach+.034*Math.sin(PI*t),Math.cos(ang)*r-Math.sin(ang)*across);
      const vein=Math.cos(6*PI*w+.46*Math.sin(PI*t));
      const shade=THREE.MathUtils.clamp(.06+.83*t+.18*w*w+.07*s+.084*vein*profile,0,1);
      const rgb=dark.clone().lerp(light,shade**1.58);
      colors.push(rgb.r,rgb.g,rgb.b);uv.push(t,j/vCount);
      if(i<uCount){
        const u=i*vCount+j,v=i*vCount+(j+1)%vCount;
        indices.push(u,u+vCount,v,v,u+vCount,v+vCount);
      }
    }
    for(const row of [0,uCount]){
      const first=row*vCount;
      for(let j=1;j<vCount-1;j++){
        if(row===0)indices.push(first,first+j,first+j+1);
        else indices.push(first,first+j+1,first+j);
      }
    }
    const g=new THREE.BufferGeometry();
    for(const [key,buffer,stride] of [['position',pos,3],['color',colors,3],['uv',uv,2]])
      g.setAttribute(key,new THREE.Float32BufferAttribute(buffer,stride));
    g.setIndex(indices);g.computeVertexNormals();
    g.userData.surface=1; b.add(g,'#ffffff',V(0,0,0),V(1,1,1),quat(),'skin');g.dispose();
  });
}
function vitoriaActor(m,p){
  roots(m,p,.51,.44,9);
  base(m,b=>flutter(b,[0,.167,0],pad=>lilyDisk(pad,0,.167,0,.845,.71),.018,1.28));
  stem(m,[[0,.08,0],[-.07,.33,-.015],[-.062,.54,-.02],[0,.72,.02],[0,.895,.038]],[.177,.129,.094,.145,.216],p);
  ball(m,0,.82,.026,.251,.175,.235,'#4f9955','skin');
  for(let i=0;i<8;i++){
    const a=i*PI/4, x=Math.sin(a), z=Math.cos(a);
    leaf(m,[x*.066,.676,z*.064],[x*.46,.665-.025*z,z*.428],.126,i%2?'#32875a':'#65ae5e',.10,.36,[x,-1,z],'skin',false);
  }
  for(let i=0;i<12;i++) waterPetal(m,(i+.5)*PI/6,0);
  for(let i=1;i<10;i++) waterPetal(m,i*PI/5,1);
  for(let i=0;i<6;i++) waterPetal(m,1.29+i*(2*PI-2.58)/5,2);
  const skin='#ffe4bb', eyes={...p,body:skin,light:'#e58b76',eye:'#512b49'};
  // Face and cheek details share the convex flower centre.
  const surface=(x,y)=>.097+.335*Math.sqrt(Math.max(0,1-(x/.396)**2-((y-1.15)/.375)**2));
  flowerCentre(m,0,1.15,.097,.396,.375,.335,skin,'#fff7cb','#e87968',10);
  organicFace(m,eyes,1.195,surface(.156,1.195)-.008,.312,.086,.111,'serene',0,0,false,plantSurface(m,.39));
  mouth(m,eyes,0,1.052,0,.102,'smile',plantSurface(m,.39));
  for(const sign of [-1,1]){
    const x=.238*sign;
    ball(m,x,1.075,surface(x,1.075)-.003,.057,.028,.015,'#f89987','skin',quat(.14,.585*sign,.14*sign));
    for(let i=0;i<2;i++){
      const fx=sign*(.263+i*.032),fy=1.138+i*.033;
      ball(m,fx,fy,surface(fx,fy)+.001,.012,.011,.01,'#ffa08b','skin',quat(),true);
    }
  }
  flutter(m,[0,1.422,.04],b=>{
    for(let i=-2;i<=2;i++){
      const dx=i*.078, y=1.68-.039*Math.abs(i);
      const p0=[dx*.54,1.378,.03],tip=[dx,y,.067+Math.abs(dx)*.42];
      growth(b,[p0,[dx*.74,1.505,.07],tip],[.026,.018,.015],'#d88b37','skin');
      ball(b,...tip,.037,.055,.031,'#ffbf36','skin',quat(0,0,-dx*2.5));
      ball(b,dx-.01,y+.015,tip[2]+.021,.015,.025,.01,'#ffe779','skin');
    }
  },.038,1.46);
  for(const s of [-1,1]){
    const tip=[s*.42,.51,.04+s*.16];
    growth(m,[[0,.185,0],[s*.19,.23,.075],tip],[.056,.045,.019],'#428354','skin');
    flutter(m,tip,b=>{
      const [x,y,z]=tip;
      for(let i=-1;i<=1;i++) leaf(b,[x,y+.043,z],[x+s*(.133-.064*i),y+.19-i*.061,z+i*.083],.063,i?'#72c568':'#abbf57',.15,.27,[0,0,1],'skin');
      ball(b,x,y,z,.055,.072,.052,'#488940','skin');
    },.064,1.61);
    if(s>0){
      // The outer bud on Iara's free hand follows the wrist, even in Surge.
      const socket=new THREE.Group();
      socket.name='shield-bud';
      socket.position.set(.012,.029,.024);
      m.motion[m.motion.length-1].root.add(socket);
    }
  }
}
function vitoriaBud(m,p){
  fpsStem(m,p,.082);
  growth(m,[[0,.027,.095],[0,.034,.013],[0,.037,-.14],[0,.04,-.32]],[.085,.105,.080,.049],p.leaf,'skin',.07);
  for(let i=0;i<6;i++){
    const a=i*PI/3,x=Math.sin(a),y=Math.cos(a);
    anchored(m,'weapon-petal',[x*.07,.04+y*.07,-.075],[x*.17,.04+y*.17,-.375],b=>{
      leaf(b,[x*.07,.04+y*.07,-.075],[x*.17,.04+y*.17,-.38],.092,i%2?'#abd694':'#6fba79',.13,.18,[x,y,0],'skin',true);
      leaf(b,[x*.086,.04+y*.086,-.19],[x*.115,.04+y*.115,-.43],.049,'#f0cadd',.11,.22,[x,y,0],'skin',true);
    });
  }
  ball(m,0,.04,-.34,.105,.105,.051,'#e7da82','skin');
  socket(m,0,.04,-.39,.061,'#c2d56f','#729954');
  return [0,.04,-.44];
}
// The fruit is swept along its curved centre line. It has five soft ribs,
// a continuous peel and a blunt flower scar. Only the front fruit bears a face.
function ripeBanana(m,points,radii,yellow){
  const path=new THREE.CatmullRomCurve3(points.map(p=>V(...p)));
  const positions=[],colors=[],indices=[],uv=[],slices=30,bands=48;
  const edge=color('#cb762c'), sun=color('#fff1a1'), flesh=color(yellow);
  const stem=color('#7cac39'),scarPaint=color('#874421');
  for(let i=0;i<=bands;i++){
    const t=i/bands, at=path.getPoint(t), tangent=path.getTangent(t);
    const n=V(-tangent.y,tangent.x,0).normalize(),binormal=tangent.clone().cross(n).normalize();
    const k=t*(radii.length-1),j=Math.min(Math.floor(k),radii.length-2);
    const radius=THREE.MathUtils.lerp(radii[j],radii[j+1],k-j);
    for(let l=0;l<slices;l++){
      const a=2*PI*l/slices,rib=Math.cos(5*a+.14);
      const r=radius*(1+.032*rib);
      const pt=at.clone().addScaledVector(n,r*Math.cos(a)).addScaledVector(binormal,r*.86*Math.sin(a));
      positions.push(...pt.toArray());uv.push(l/slices,t);
      const c=flesh.clone().lerp(edge,.14*(1-Math.cos(a))+.26*Math.pow(Math.max(0,-rib),7))
        .lerp(sun,.29*Math.pow(Math.max(0,rib),5))
        .lerp(stem,.65*(1-THREE.MathUtils.smoothstep(t,.01,.17)))
        .lerp(scarPaint,.49*THREE.MathUtils.smoothstep(t,.87+.035*rib,1));
      colors.push(c.r,c.g,c.b);
      if(i<bands){
        const a=i*slices+l,b=i*slices+(l+1)%slices;
        indices.push(a,b,a+slices,b,b+slices,a+slices);
      }
    }
  }
  const g=new THREE.BufferGeometry();
  for(const [attr,data,dims] of [['position',positions,3],['uv',uv,2],['color',colors,3]])g.setAttribute(attr,new THREE.Float32BufferAttribute(data,dims));
  g.setIndex(indices);g.computeVertexNormals();m.add(g,'#ffffff',V(0,0,0),V(1,1,1),quat(),'skin');g.dispose();
  const front=plantSurface(m,points[2][2]+radii[2]*.84);
  const end=path.getPoint(1),tip=path.getTangent(1);
  const scar=new THREE.Quaternion().setFromUnitVectors(Y,tip);
  const r=radii.at(-1)*1.08;
  ball(m,...end.toArray(),r,r*.58,r*.86,'#69432b','matte',scar);
  return front;
}
function bananaActor(m,p){
  roots(m,p,.58,.48,9);rosette(m,p,.76,.61,.16,6,.33,.015);
  // Broad paddle leaves and leaf sheaths emerge from a living pseudostem.
  growth(m,[[0,.13,-.09],[.12,.48,-.19],[.13,1.14,-.23],[.06,1.61,-.19],[.025,1.86,-.15]],
    [.215,.171,.124,.131,.056],'#5f9941','skin',.038,true);
  for(const s of [-1,1]){
    leaf(m,[.03,.20,-.12],[.11+s*.23,.78,-.22],.127,s>0?'#88b948':'#88bf5c',.11,.22,[s,.1,.67],'skin',true);
  }
  for(const [i,[x,y,z,w,c]] of [
    [-.85,1.94,-.22,.215,'#4c9d49'],[.85,1.84,-.25,.255,'#74b437'],
    [-.47,2.22,-.32,.217,'#70b53f'],[.49,2.20,-.47,.203,'#358d50'],
    [.05,2.28,.16,.15,'#a7ce46']
  ].entries()){
    const anchor=[.035,1.84,-.155];
    flutter(m,anchor,b=>{
      leaf(b,anchor,[x,y,z],w,c,i<2?.245:.10,.12,[0,i<2?1:.38,i<2?0:1],'skin',true,.028);
    },.053,1.75+i*.12);
  }
  // The bunch hangs forward, separated from the trunk. Each secondary
  // banana grows from the common stem behind the face, out towards one side.
  growth(m,[[.04,1.69,-.19],[-.03,1.83,.036],[-.14,1.78,.23],[-.17,1.63,.29]],
    [.09,.084,.071,.084],'#89b834','skin',.028,true);
  for(const side of [-1,1]){
    const hub=[-.07,1.74,.135];
    const row=[hub,[side*.29,1.58,.105],[side*.45,1.34,.055],[side*.56,1.21,.035],[side*.71,1.27,.05],[side*.775,1.46,.07]];
    flutter(m,hub,b=>ripeBanana(b,row,[.056,.124,.15,.118,.088,.033],side<0?'#f8c548':'#efb538'),.032,1.91);
  }
  const fit=ripeBanana(m,[[-.16,1.68,.294],[-.23,1.53,.329],[-.255,1.31,.36],[-.144,1.036,.366],
    [.123,.898,.365],[.396,.944,.35],[.554,1.101,.323]],[.079,.193,.283,.259,.184,.105,.044],'#ffda4a');
  const face={...p,light:'#da8e2e',eye:'#4d3027',body:'#ffd957'};
  organicFace(m,face,1.295,.54,.224,.069,.09,'amused',-.229,.018,false,fit);
  mouth(m,face,-.196,1.155,.54,.068,'smile',fit);
  for(const [x,y,w] of [[-.423,1.19,.019],[-.387,1.164,.011],[-.408,1.135,.013],[-.029,1.206,.014],[-.007,1.173,.012],[.206,.835,.016],[.256,.851,.009]]){
    plantEyeDome(m,fit,x,y,w,w*.82,'#b67432',.32,.002,.003,'skin');
  }
  // A pendent purple banana heart counterbalances the upward curl.
  const heart=[-.07,1.74,.12];
  flutter(m,heart,b=>{
    growth(b,[heart,[.195,1.48,.15],[.33,1.18,.146],[.31,.677,.17]],[.045,.036,.029,.023],'#869735','skin',0,true);
    fruitProfile(b,[[.363,.315,.195,.005,.006],[.438,.32,.188,.056,.055],[.548,.32,.184,.108,.103],
      [.621,.314,.18,.097,.096],[.682,.31,.168,.039,.043]],'#973e70',.04);
    for(let j=0;j<5;j++){
      const a=j*PI*.4;
      leaf(b,[.31,.656,.17],[.31+.094*Math.sin(a),.472,.17+.102*Math.cos(a)],.06,j%2?'#d55a75':'#ac4167',.25,.19,[Math.sin(a),0,Math.cos(a)],'skin',true);
    }
  },.025,1.75);
}
// The weapon wears a hand of three curved fruits. Longitudinal ridges and
// the darker flower scar continue across the yellow peel without loose strips.
function weaponBanana(m,points,radii,base){
  const path=new THREE.CatmullRomCurve3(points.map(p=>V(...p)));
  const n=44,sides=40,frames=path.computeFrenetFrames(n,false);
  weaponSurface(m,n,sides,(t,a)=>{
    const j=Math.round(t*n),at=path.getPointAt(t);
    const k=t*(radii.length-1),i=Math.min(Math.floor(k),radii.length-2);
    const r=THREE.MathUtils.lerp(radii[i],radii[i+1],k-i);
    const ridge=Math.cos(a*5+.14);
    at.addScaledVector(frames.normals[j],r*(1+.075*ridge)*Math.cos(a));
    at.addScaledVector(frames.binormals[j],r*.92*(1+.075*ridge)*Math.sin(a));
    return at.toArray();
  },(t,a)=>{
    const ridge=Math.cos(a*5+.14),edge=Math.pow(Math.max(0,-ridge),9);
    const scar=THREE.MathUtils.smoothstep(t,.94,1),root=1-THREE.MathUtils.smoothstep(t,.03,.16);
    const fleck=Math.pow(.5+.5*Math.sin(a*23+t*48)*Math.cos(t*38+a*14),12);
    return color(base).lerp(color('#fff2a4'),.13+.26*Math.max(0,ridge)+.16*Math.sin(t*PI))
      .lerp(color('#be712f'),.64*edge+.34*fleck).lerp(color('#90a340'),.70*root)
      .lerp(color('#7c4f37'),.65*scar);
  },false,0);
}
function bananaBud(m,p){
  fpsStem(m,p,.092);
  const cy=.075;
  growth(m,[[0,.008,.154],[0,.024,.103],[0,.025,.04]],[.069,.077,.061],'#809947','skin',.07,true);
  for(let i=0;i<3;i++){
    const side=i-1,x=side*.087;
    const mid=side===0?.129:.009;
    const bend=x*1.57;
    const points=[[x*.32,.027,.139],[x*.73,.029,.047],[bend,mid*.69,-.113],
      [bend*.98,mid+.022,-.257],[x*1.16,.102,-.351],[x*.83,cy,-.414]];
    weaponBanana(m,points,[.037,.056,.067,.066,.050,.034],side===1?'#edb23a':'#f5c43c');
    socket(m,x*.83,.075,-.416,.037,'#d7be50','#a47a31');
  }
  // Seat the two hinges in the calyx and open into the gaps between fruits.
  for(const a of [.82,-.82]){
    const root=weaponPolar(a,.092,.022,.12),tip=weaponPolar(a,.17,.022,-.118);
    anchored(m,'weapon-petal',root,tip,b=>{
      weaponPetal(b,a,.022,.12,-.118,.092,.17,.028,.02,['#618542','#c4cf61','#e3d884']);
    });
  }
  return [0,.075,-.47];
}

// rounded wedge of a row, so neither the ribs nor the grains pierce the husks.
function cobRadius(z) { return .14-.024*((z+.042)/.25)**2; }
function cobKernels(m){
  const n=12, rowStep=.041;
  for(let row=0;row<8;row++){
    const z0=.062-row*rowStep;
    const g=lowSphereGeometry.clone(),pos=g.attributes.position,colors=[];
    const soft=x=>Math.sign(x)*Math.pow(Math.abs(x),.65);
    for(let j=0;j<pos.count;j++){
      const a=soft(pos.getX(j))*PI/n*.994;
      const h=soft(pos.getY(j));
      const z=z0+soft(pos.getZ(j))*rowStep*.496;
      const r=cobRadius(z)-.025*(1-h);
      pos.setXYZ(j,r*Math.sin(a),r*Math.cos(a),z);
      const k=.71+.29*Math.max(0,h);
      colors.push(k,k*k,k);
    }
    g.setAttribute('color',new THREE.Float32BufferAttribute(colors,3));
    g.computeVertexNormals();
    for(let i=0;i<n;i++){
      const tint=['#ffcb44','#ffdd62','#ffcd42','#ffd456','#ffda5c'][(i+row*3)%5];
      m.add(g,tint,V(0,.032,0),V(1,1,1),quat(0,0,2*PI*i/n+.015*row),'skin');
    }
    g.dispose();
  }
}
// Draw the closed, ribbed blade on either the actor's vertical ear
// or the horizontal first-person launcher. Both faces use the same spine.
function huskSurface(b,point,tint){
  const positions=[],colors=[],indices=[],uv=[];
  const n=36,sides=96;
  for(let i=0;i<=n;i++)for(let j=0;j<sides;j++){
    const t=i/n,u=j*2*PI/sides;
    positions.push(...point(t,u)); uv.push(t,j/sides);
    const s=Math.cos(u), x=Math.abs(s), peak=Math.sin(PI*t);
    const midrib=Math.exp(-Math.pow(s/.067,2));
    const edge=THREE.MathUtils.smoothstep(x,.947,1.);
    // The subsidiary veins follow the midrib out to the narrowing lip.
    const arc=s*(1+.09*peak)+.022*Math.sin(5*t+3*s);
    const fibre=Math.pow(.5+.5*Math.cos(arc*10*PI),4);
    const vein=Math.pow(.5+.5*Math.cos(2*PI*(t*4.7-1.5*x)),6)*peak*(1-x);
    const c=color(tint).lerp(color('#a6d844'),.04+.24*t+.08*peak+.042*fibre);
    c.multiplyScalar(.61+.32*THREE.MathUtils.smoothstep(t,0,.68)+.085*Math.cos(arc*5*PI));
    c.lerp(color('#e0ed81'),.50*midrib+.07*vein+.24*edge);
    c.multiplyScalar(.995+.022*Math.sin(42*t+10*s));
    colors.push(c.r,c.g,c.b);
    if(i<n){
      const l=i*sides+j, r=i*sides+(j+1)%sides;
      indices.push(l,l+sides,r,r,l+sides,r+sides);
    }
  }
  const g=new THREE.BufferGeometry();
  g.setAttribute('position',new THREE.Float32BufferAttribute(positions,3));
  g.setAttribute('uv',new THREE.Float32BufferAttribute(uv,2));
  g.setAttribute('color',new THREE.Float32BufferAttribute(colors,3));
  g.setIndex(indices); g.computeVertexNormals();
  g.userData.surface=1; b.add(g,'#ffffff',V(0,0,0),V(1,1,1),quat(),'skin');g.dispose();
}
// The actor's cob is tilted. Follow its widening kernel rows before
// curling the tip outward. Keep each blade within its own sixth of a turn.
function cobLeaf(m,a,tip,tint){
  const point=(t,u)=>{
    const side=Math.cos(u), face=Math.sin(u);
    const y=.425+(tip-.425)*t;
    const arc=a+side*.51*(1-t**2.35)**.82+Math.sign(a)*.19*t**3;
    const seat=THREE.MathUtils.smoothstep(y,.425,.548);
    const row=Math.min(0,(y-1.16+.07)/.68);
    const hull=.352*Math.sqrt(Math.max(0,1-row*row))+.108;
    const fold=.012*face+.007*Math.cos(PI*side)+.0025*Math.cos(PI*side*5)+.0038*Math.exp(-((side/.071)**2));
    const r=THREE.MathUtils.lerp(.063,hull,seat)+fold*(1-t**3)+.105*t**5;
    const x=.045+.075*(y-1.16);
    return [x+r*Math.sin(arc),y,r*Math.cos(arc)/1.15];
  };
  const pivot=[-.01+.055*Math.sin(a),.425,.048*Math.cos(a)];
  anchored(m,'cob-leaf',pivot,point(1,0),b=>huskSurface(b,point,tint));
}
function cornHusk(m,a,length,width,tint){
  const point=(t,u)=>{
    const wave=Math.sin(PI*t), s=Math.cos(u), v=Math.sin(u);
    const z=.146-t*length;
    const arc=a-.11*t+.042*wave+width*s*(.46+.53*Math.sin(PI*Math.pow(t,.8)))*Math.pow(1-t,.38);
    const seat=THREE.MathUtils.smoothstep(t*length,0,.058);
    const r=THREE.MathUtils.lerp(.086,cobRadius(z)+.015,seat)
      +.006*wave+.022*t**5+(.005*v+.003*Math.cos(PI*s)+.0012*Math.cos(5*PI*s)+.0024*Math.exp(-((s/.07)**2)))*(1-t**4);
    return [Math.sin(arc)*r,.032+Math.cos(arc)*r,z];
  };
  // Open from the midrib, not one edge, to keep the two sides symmetric.
  const start=[Math.sin(a)*.086,.032+Math.cos(a)*.086,.146],end=point(1,0);
  anchored(m,'corn-husk',start,end,b=>huskSurface(b,point,tint));
}
function popcornBud(m,p){
  growth(m,[[0,.032,.117],[0,.032,-.072],[0,.032,-.27]],
    [.097,.112,.095],'#c77b24','matte',0,true);
  cobKernels(m);
  fpsStem(m,p);
  for(const s of [-1,1]){
    cornHusk(m,s*1.12,s<0?.328:.284,.56,s<0?'#378642':'#58a63d');
    cornHusk(m,s*2.45,s<0?.39:.364,.61,'#398844');
  }
  for(let i=0;i<3;i++){
    const a=i*PI*2/3+PI/2,x=.059*Math.cos(a),y=.039+.057*Math.sin(a);
    growth(m,[[x*.7,y,-.22],[x,y,-.29],[x,y,-.39]],[.043,.048,.044],'#e0a034','skin');
    torus(m,x,y,-.336,.045,'#ffcf50','skin');
    socket(m,x,y,-.405,.044,'#ffe491','#815328');
    popcorn(m,x,y,-.422,.032);
  }
  return [0,.039,-.47];
}

Object.assign(heroes,{
  maracuja:maracujaActor,coco:cocoActor,lavanda:lavandaActor,
  vitoria:vitoriaActor,bananeira:bananaActor,
});
Object.assign(buds,{
  milho:popcornBud,maracuja:maracujaBud,coco:cocoBud,lavanda:lavandaBud,
  vitoria:vitoriaBud,bananeira:bananaBud,
});

// Charged tendrils and seed crowns are actual moving meshes: each weapon's
// skill can expand its own silhouette before the world-space particles appear.
function plantFuel(root,name,p,end){
  const m=new Model();
  const r=0.075;
  const count=({abacaxi:7,pimenta:5,bambu:4,melancia:8,lirio:6,orquidea:5,cacau:6,hortela:7,pitaya:2,cebola:6,milho:6,maracuja:12,coco:5,lavanda:7,vitoria:6,bananeira:3})[name];
  const hue=({abacaxi:'#ffd459',pimenta:'#ff803c',bambu:'#cbe88b',melancia:'#ff9a8e',lirio:'#c9f7ff',orquidea:'#db9bff',cacau:'#f4ba6b',hortela:'#8efbc0',pitaya:'#ff91d7',cebola:'#d2b5ff',milho:'#fff2ba',maracuja:'#e9c5ff',coco:'#e9ce97',lavanda:'#d6baf4',vitoria:'#c2f3a8',bananeira:'#ffe479'})[name];
  for(let i=0;i<count;i++){
    const a=i*PI*2/count,x=Math.sin(a),y=Math.cos(a);
    if(['abacaxi','bambu','lirio','pitaya'].includes(name)){
      diamond(m,x*r,y*r,.015,.020,.034,.051,hue,.6,-a);
      ball(m,x*r*1.08,y*r*1.08,-.008,.012,.016,.016,hue,'glow',quat(),true);
    } else if(['pimenta','orquidea','cebola','maracuja'].includes(name)){
      growth(m,[[x*.05,y*.05,.04],[x*.095,y*.095,.006],[x*.082-y*.035,y*.082+x*.035,-.038]],
        [.009,.014,.002],hue,'glow',.04);
    } else if(['hortela','lavanda','vitoria','bananeira'].includes(name)){
      leaf(m,[x*.043,y*.043,.025],[x*.114,y*.114,-.027],.025,hue,.18,.30,[x,y,0],'glow',false);
    } else {
      ball(m,x*r,y*r,.009,.020,.025,.022,hue,'glow',quat(0,0,a),true);
      if(name==='milho') popcorn(m,x*r*1.17,y*r*1.17,-.015,.025);
    }
  }
  m.finish();m.root.name='weapon-charge';m.root.position.set(...end);
  for(const child of m.root.children){
    if(child.isMesh&&child.material===materials.glow){
      child.material=child.material.clone();
      child.material.emissive.set(hue);
      child.material.emissiveIntensity=.65;
    }
  }
  root.add(m.root);
}
