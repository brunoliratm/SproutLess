/* Desktop sculpting pass. Keep the original articulated coordinates and the
 * silhouettes of the roster, with finer curves and deliberately different
 * surface finishes. These patches run after the articulation patches. */
export function finishPlants(code, patch) {
  const change = (before, after) => { code = patch(code, before, after); };
  change('new THREE.SphereGeometry(1, 18, 12)', 'new THREE.SphereGeometry(1, 24, 16)');
  change('new THREE.SphereGeometry(1, 10, 8)', 'new THREE.SphereGeometry(1, 12, 8)');
  change('new THREE.CylinderGeometry(1, 1, 1, 16)', 'new THREE.CylinderGeometry(1, 1, 1, 20)');
  change('new THREE.CylinderGeometry(endRadius,r,1,16)', 'new THREE.CylinderGeometry(endRadius,r,1,20)');
  change('new THREE.TorusGeometry(1, .12, 8, 24)', 'new THREE.TorusGeometry(1, .12, 10, 32)');
  change('const segments=26, sides=18;', 'const segments=30, sides=20;');
  // A leaf sheath narrows into the stem at both sockets. Form the pale
  // lip and darker scar in the same rings, preserving the first and last.
  change('const a=l/sides*2*PI, rr=r*(1+rib*Math.cos(a*5));',
    `const a=l/sides*2*PI;
      const flare=stalk?stemSheath(a,t):0;
      const rr=r*(1+rib*Math.cos(a*5)+.047*flare);`);
  change('function growth(m,points,radii,c,material=',`function stemSheath(a,t){
  const joint=.19+.057*Math.cos(2*a+.74)+.03*Math.sin(3*a);
  return Math.exp(-(((t-joint)/.032)**2))*Math.sin(PI*t);
}
function growth(m,points,radii,c,material=`);
  change('const frames=line.computeFrenetFrames(segments,false);',`const frames=line.computeFrenetFrames(segments,false);
  const tint=color(c),green=tint.g>tint.r*.88&&tint.g>tint.b*.90;
  const stalk=m.plantId&&green&&material==='skin'&&rib>=.035&&Math.max(...radii)>.05;`);
  change('const positions=[],uv=[],indices=[],sides=24;', 'const positions=[],uv=[],indices=[],sides=pigment?48:32;');
  change('const sides=24,rings=5,positions=[],uv=[],indices=[];', 'const sides=32,rings=6,positions=[],uv=[],indices=[];');

  // Every primitive supplies a material number before batching. Existing
  // colored meshes retain their painted patterns; plain fruit receives a
  // shallow mottled tone across the rind, without random face-scale noise.
  change('    geometry.setAttribute(\'color\', new THREE.BufferAttribute(colors, 3));', `
    const surface = g.userData.surface ?? (material==='glass'?6:material==='skin'?2:material==='matte'?7:0);
    if(!baked && surface!==6 && surface!==0) {
      const p=g.attributes.position;
      for(let i=0;i<count;i++){
        const x=p.getX(i),y=p.getY(i),z=p.getZ(i);
        const vertical=g.type==='SphereGeometry' ? y : Math.sin(y*3.4);
        const tint=1+.10*vertical+.045*Math.sin(x*7+y*5+z*3)+.035*Math.sin(z*9-x*4);
        colors[i*3]*=tint;
        colors[i*3+1]*=tint*(1+.028*vertical);
        colors[i*3+2]*=tint*(1-.045*vertical);
      }
    }
    geometry.setAttribute('color', new THREE.BufferAttribute(colors, 3));
    geometry.setAttribute('surface', new THREE.BufferAttribute(new Uint8Array(count).fill(surface),1));`);
  change('  m.add(g,c,V(0,0,0),V(1,1,1),quat(),material);\n  g.dispose();\n}\n// A fleshy leaf',
    '  g.userData.surface=material===\'skin\'?1:undefined;\n  m.add(g,c,V(0,0,0),V(1,1,1),quat(),material);\n  g.dispose();\n}\n// A fleshy leaf');

  // Let foliage on a moving branch bend independently of the branch.
  change('build(branch);branch.finish();', 'branch.wind=true;build(branch);branch.finish();');
  change('      growth(b,[[x*.09,1.25,z*.08]', `      anchored(b,'wind-leaf',[x*.09,1.25,z*.08],[x*.42,2.09+(i===0?.12:0),z*.26],
        blade=>growth(blade,[[x*.09,1.25,z*.08]`);
  change("'#5eae77':'#84c489','skin',.025);", "'#5eae77':'#84c489','skin',.025));");
  const start = code.indexOf('function leaf(');
  const end = code.indexOf('function diamond(',start);
  if(start<0 || end<0) throw new Error('Missing leaf constructor');
  change(code.slice(start,end), String.raw`
// A closed, cambered blade with a tapered edge, fine vascular ridges and
// a waxy upper side. The contour still follows the original growth axis.
function leaf(m,a,b,width,c,curve=.15,thickness=.17,normal=[0,0,1],material='skin',vein=false,serration=0,smoothFace=false,near=false,inlay=null){
  const start=V(...a), end=V(...b), axis=end.clone().sub(start), len=axis.length();
  if(len<.001)return;
  const y=axis.clone().normalize(),x=y.clone().cross(V(...normal)).normalize();
  if(x.lengthSq()<.001)x.copy(y).cross(V(1,0,0)).normalize();
  const z=x.clone().cross(y).normalize();
  const large=len>.22&&width>.065, n=near?54:serration?26:large?20:12;
  const positions=[],indices=[],uv=[],colors=[];
  const base=color(c), green=base.g>base.r*.85&&base.g>base.b*.86;
  if(m.wind&&large&&green&&!smoothFace){
    anchored(m,'wind-leaf',a,b,blade=>leaf(blade,a,b,width,c,curve,thickness,normal,material,vein,serration,smoothFace));
    return;
  }
  const light=base.clone().lerp(color(green?'#d1e997':'#ffe4c1'),green?.54:.34);
  const shade=base.clone().lerp(color(green?'#244c40':'#674159'),.52);
  // A face-bearing leaf has its own split midrib. Leave the blade last
  // in the skin batch so the eyes and mouth are fitted to the blade itself.
  const vascular=vein||green&&large;
  // The veins share edges with the blade itself, including at the tips.
  // Sample more densely around the centre on the front of the leaf.
  const face=vascular&&!near?[1,.866,.66,.44,.28,.072,0,-.072,-.28,-.44,-.66,-.866,-1]:null;
  const sides=face?face.length+5:near?32:12;
  const stripe=inlay&&color(inlay);
  const ink=base.clone().lerp(color(green?'#d5e7a1':'#b86f89'),green?.58:.50);
  const profile=t=>Math.pow(Math.sin(PI*t),.8)*(.84+.35*(1-t));
  const silhouette=t=>profile(t)*(1-serration*.5*(1+Math.cos(t*PI*18)))+.006;
  function surface(t,lateral,up){
    const outline=smoothFace?THREE.MathUtils.lerp(profile(t)+.006,silhouette(t),lateral**4):silhouette(t);
    const cross=Math.sqrt(Math.max(0,1-lateral*lateral));
    const spine=vascular ? .028*cross**12 : 0;
    const ripple=vascular?.022*Math.cos(PI*(t*6-lateral*1.1))*Math.abs(lateral)**2:0;
    const curl=(.072+ripple)*lateral*lateral*Math.sin(PI*t);
    return start.clone().addScaledVector(y,t*len)
      .addScaledVector(x,lateral*width*outline)
      .addScaledVector(z,Math.sin(PI*t)*curve*len+width*outline*(up*thickness*(smoothFace?.77:.58)*cross+spine+curl));
  }
  for(let i=0;i<=n;i++){
    const t=i/n;
    for(let j=0;j<sides;j++){
      const u=face?(j-face.length+1)*PI/6+PI:j/sides*2*PI;
      const column=face?.[j]??Math.cos(u),up=face?(j<face.length?1:-1):Math.sin(u)>0?1:-1;
      const lateral=near?column*Math.abs(column)**.72:column;
      const v=Math.abs(lateral),fan=Math.sin(PI*t);
      // Menta's midrib tapers away under the moving eyes and mouth.
      const opening=smoothFace?THREE.MathUtils.smoothstep(Math.abs(t-.452),.15,.235):1;
      const midrib=face&&up>0&&v<.001?opening*fan**.44:0;
      const branches=face&&large&&up>0?
        Math.pow(.5+.5*Math.cos(PI*9.5*(t-.18*v-.24)),6)*fan*v*(1-v)*opening:0;
      const band=stripe&&up>0?THREE.MathUtils.smoothstep(.65-t,0,.09)*(1-THREE.MathUtils.smoothstep(v,.075,.33)):0;
      const point=surface(t,lateral,up).addScaledVector(z,width*(.023*midrib+.024*branches+.037*band*fan));
      positions.push(...point.toArray());uv.push(j/sides,t);
      // Keep the rim a little warmer and the underside deeper. A brighter
      // band along the raised midrib stays in contact during flutter.
      const edge=Math.pow(Math.abs(lateral),7);
      const mid=vascular&&up>0?Math.pow(1-Math.abs(lateral),9)*Math.sin(t*PI):0;
      const top=up>0?.11:.01;
      const side=.055*Math.sin(lateral*2.1+t*PI*1.4);
      const pigment=vascular&&up>0?.047*Math.sin(t*PI*5-Math.abs(lateral)*1.7)*Math.abs(lateral):0;
      const tint=base.clone().lerp(light,top+.22*t+edge*.23+mid*.14+side+pigment)
        .lerp(shade,(up<0?.36:.065)+.26*(1-t)**2);
      if(band)tint.lerp(stripe,band*.93);
      if(face){
        // The lower arc has just five interior columns. Keep the rib visible
        // from behind while fading each secondary vein into the thin edge.
        const underside=up<0&&large;
        const spine=underside&&v<.001?fan**.44:midrib;
        const fork=underside?(.5+.5*Math.cos(PI*9.5*(t-.18*v-.24)))**4*fan*v*(1-v):branches;
        const socket=(1-t)**5;
        tint.lerp(shade,.36*socket+.29*fan*Math.exp(-(((v-.27)/.15)**2)))
          .lerp(ink,(underside?.39:.69)*spine+(underside?1.26:1.92)*fork+.13*edge*fan);
      }
      if(near){
        const midrib=Math.exp(-((v/.053)**2))*fan**.42;
        const branches=Math.pow(.5+.5*Math.cos(PI*12*(t-.17*v)),9)*fan*v*(1-v);
        tint.lerp(light,.79*midrib+.86*branches+.22*edge)
          .lerp(shade,.32*Math.exp(-(((v-.14)/.075)**2))*fan+.21*(1-t));
      }
      colors.push(...tint.toArray());
      if(i<n){const a=i*sides+j,b=i*sides+(j+1)%sides;indices.push(a,a+sides,b,b,a+sides,b+sides);}
    }
  }
  for(const endRing of [0,n]){
    const center=positions.length/3,t=endRing/n;
    positions.push(...start.clone().addScaledVector(y,t*len).toArray());
    uv.push(.5,t);colors.push(...base.toArray());
    for(let j=0;j<sides;j++){
      const a=endRing*sides+j,b=endRing*sides+(j+1)%sides;
      if(endRing===0)indices.push(center,a,b);else indices.push(center,b,a);
    }
  }
  const g=new THREE.BufferGeometry();
  g.setAttribute('position',new THREE.Float32BufferAttribute(positions,3));
  // Colors are absolute linear albedo, so this mesh is added with white.
  g.setAttribute('color',new THREE.Float32BufferAttribute(colors,3));
  g.setAttribute('uv',new THREE.Float32BufferAttribute(uv,2));
  g.setIndex(indices);g.computeVertexNormals();g.userData.surface=1;
  m.add(g,'#ffffff',V(0,0,0),V(1,1,1),quat(),material);g.dispose();
}
`);
  // The leaf constructor now draws its own secondary veins from the same
  // cross-section. Suppress the legacy, independently approximated branches.
  const foliageStart = code.indexOf('function foliage(');
  const foliageEnd = code.indexOf('// Sample the front',foliageStart);
  if(foliageStart<0||foliageEnd<0)throw new Error('Missing foliage constructor');
  change(code.slice(foliageStart,foliageEnd), `function foliage(m,p,a,b,w=.13,serration=.12,c=p.light,normal=[0,0,1]){
  leaf(m,a,b,w,c,.17,.22,normal,'skin',true,serration);
}\n`);
  // Grain follows the actual sweep frame instead of a separate white
  // tube. Roots, stalks and pedicels share a tapered matte shoulder.
  change("  g.setIndex(indices);g.computeVertexNormals();\n  m.add(g,c,V(0,0,0),V(1,1,1),quat(),material);g.dispose();\n}\nfunction stem", `
  g.setIndex(indices);g.computeVertexNormals();
  if(green||material==='matte'||material==='skin'&&rib>=.05){
    const rgb=[],light=tint.clone().lerp(color(green?'#b7cf79':material==='matte'?'#bc946a':'#ffe2a1'),green?.34:.22);
    const dark=tint.clone().lerp(color(green?'#214f36':material==='matte'?'#4a382e':'#783b43'),.24);
    for(let i=0;i<positions.length/3;i++){
      const t=uv[i*2+1],a=uv[i*2]*2*PI;
      const fibre=Math.pow(.5+.5*Math.cos(a*5+.35*t),3);
      const grain=Math.pow(.5+.5*Math.cos(a*10+.64*t),4);
      const pigment=light.clone().lerp(tint,.57+.20*Math.cos(a+t*.8))
        .lerp(dark,.21*(1-t)+(green?.13:.26)*(1-fibre));
      pigment.lerp(light,(green?.18:.32)*fibre+.11*grain);
      if(stalk){
        const sheath=stemSheath(a,t);
        const groove=.5-.5*Math.cos(5*a);
        pigment.lerp(dark,.52*stemSheath(a,t+.049)+.36*groove**3+.38*(1-t)**6)
          .lerp(light,.76*sheath+.27*fibre*(1-t));
      }
      rgb.push(...pigment.toArray());
    }
    g.setAttribute('color',new THREE.Float32BufferAttribute(rgb,3));
    c='#ffffff';
  }
  g.userData.surface=material==='glow'?0:material==='matte'?7:green?1:2;
  m.add(g,c,V(0,0,0),V(1,1,1),quat(),material);g.dispose();
}
function stem`);
  change(`  growth(m,points,radii,p.leaf,'skin',.07);
  if(details) {
    const lightPoints=points.map((pt,i)=>[pt[0]-.014,pt[1],pt[2]+radii[Math.min(i,radii.length-1)]*.74]);
    pipe(m,lightPoints,.012,p.light,'skin');
  }`, `  growth(m,points,radii,p.leaf,'skin',details?.077:.032,true);`);
  change("  ball(m,0,.098,0,.255,.10,.235,green.dark,'skin');",
    `  growth(m,[[0,.008,0],[0,.067,0],[.006,.116,-.007],[0,.198,0]],
      [.14,.239,.173,.082],green.dark,'skin',.09,true);`);

  // Fit each plant to its own barrel. The stem rides the same joint as
  // the fruit, while the two free leaves flex from their actual roots.
  change("p=palettes[name],root=new THREE.Group();","p={...palettes[name],species:name},root=new THREE.Group();");
  code = `import {pineappleRind,pineappleCrown,pineappleScutes} from '${new URL('./abacaxi.mjs',import.meta.url).href}';\n` + code;
  code = `import {plantGrip} from '${new URL('./calice.mjs',import.meta.url).href}';\n` + code;
  const gripStart=code.indexOf('function fpsStem(');
  const gripEnd=code.indexOf('function seedFlower(',gripStart);
  if(gripStart<0||gripEnd<0)throw new Error('Missing weapon stalk');
  change(code.slice(gripStart,gripEnd),String.raw`
function fpsStem(m,p){
  const {geometry,curve}=plantGrip(p);
  m.add(geometry,'#ffffff',V(0,0,0),V(1,1,1),quat(),'skin');
  geometry.dispose();
  if(p.species==='milho')return; // Its four husks have their own hinges.
  const broad=['melancia','coco','cebola','cacau','maracuja'].includes(p.species);
  for(const side of [-1,1]){
    const a=curve.getPoint(side>0?.46:.42).toArray();
    const b=[a[0]+side*(broad?.16:.134),a[1]-.037,a[2]-(broad?.174:.203)];
    anchored(m,'weapon-leaf',a,b,l=>leaf(l,a,b,broad?.042:.033,
      side<0?p.leaf:p.light,.066,.20,[side,.8,0],'skin',true,.022,false,true));
  }
}
`);
  // Fruit barrels keep their openings but carry the relief in the skin
  // itself, so the rind has no disjoint blocks or floating highlights.
  change(`  ball(m,0,.030,-.065,.131,.126,.205,'#db9832','skin');
  for(let row=0;row<7;row++){
    const z=.09-row*.050, rr=Math.sqrt(Math.max(.12,1-Math.pow((z+.075)/.224,2)));
    for(let i=0;i<10;i++){
      const a=(i+.5*(row%2))/10*PI*2,x=.131*rr*Math.sin(a),y=.03+.125*rr*Math.cos(a);
      m.add(scaleGeometry,['#fbc84e','#eba336','#f0b441'][(row+i)%3],V(x,y,z),V(.041,.035,.038),new THREE.Quaternion().setFromUnitVectors(Z,V(Math.sin(a),Math.cos(a),0)),'skin');
      ball(m,x*1.08,.03+(y-.03)*1.08,z-.007,.009,.009,.01,'#91622f','skin',quat(),true);
    }
  }`,`  for(const geometry of [pineappleRind(),pineappleCrown()]){
    m.add(geometry,'#ffffff',V(0,0,0),V(1,1,1),quat(),'skin');
    geometry.dispose();
  }`);
  change("  for(const s of [-1,1]) foliage(m,p,[s*.05,.09,.095],[s*.16,.145,-.05],.055,.24,p.dark,[s,1,0]);","");
  change("  growth(m,[[0,.03,-.19],[0,.032,-.28],[0,.037,-.391]],[.091,.079,.057],p.leaf,'skin',.14);",
    "  growth(m,[[0,.03,-.213],[0,.032,-.307],[0,.036,-.403]],[.069,.057,.043],p.dark,'skin',.05,true);");
  // One smooth culm, with leaf scars formed by the same wall of tissue.
  change(`  const sections=[.16,.045,-.075,-.195,-.315,-.425];
  for(let i=0;i<sections.length-1;i++){
    const a=sections[i], b=sections[i+1],r=.070-i*.006;
    growth(m,[[0,.031,a],[0,.031,(a+b)*.5],[0,.031,b]],[r,r*.93,r],i%2?'#a6c85d':p.body,'skin');
    torus(m,0,.031,b,r*1.12,p.dark,'skin');
    torus(m,0,.031,b-.018,r*1.06,p.light,'skin');
    for(const s of [-1,1]) pipe(m,[[s*r,.032,a],[s*r*.93,.03,(a+b)*.5],[s*r,.032,b]],.007,p.light,'skin');
  }`,String.raw`  const sections=[.16,.045,-.075,-.195,-.315,-.425];
  const pos=[],rgb=[],uv=[],indices=[],n=85,sides=32;
  const bark=color('#83b74a'),light=color('#c4d872'),shade=color('#456b37');
  for(let i=0;i<=n;i++){
    const t=i/n,z=THREE.MathUtils.lerp(sections[0],sections.at(-1),t);
    const radius=.069-.020*t;
    for(let j=0;j<sides;j++){
      const a=j/sides*2*PI;
      const node=sections.reduce((closest,section)=>Math.abs(z-section)<Math.abs(z-closest)?section:closest,sections[0]);
      const seam=z-node-.002*Math.cos(a);
      const lip=Math.exp(-(((seam+.004)/.010)**2));
      const scar=Math.exp(-(((seam-.012)/.007)**2));
      const fibre=Math.pow(.5+.5*Math.cos(a*8+.24*t),4);
      const r=radius*(.975+.13*lip+.025*fibre);
      pos.push(r*Math.sin(a),.031+r*Math.cos(a),z);uv.push(j/sides,t);
      const c=bark.clone().lerp(light,.23+.18*fibre+.30*lip)
        .lerp(shade,.47*scar+.09*(1-fibre)).multiplyScalar(.94+.07*Math.cos(a));
      rgb.push(...c.toArray());
      if(i<n){const a=i*sides+j,b=i*sides+(j+1)%sides;indices.push(a,b,a+sides,b,b+sides,a+sides);}
    }
  }
  const g=new THREE.BufferGeometry();
  for(const [name,data,size] of [['position',pos,3],['color',rgb,3],['uv',uv,2]])
    g.setAttribute(name,new THREE.Float32BufferAttribute(data,size));
  g.setIndex(indices);g.computeVertexNormals();g.userData.surface=1;
  m.add(g,'#ffffff',V(0,0,0),V(1,1,1),quat(),'skin');g.dispose();`);
  change("  growth(m,[[0,.108,.10],[0,.135,-.02],[0,.135,-.19]],[.039,.035,.032],p.leaf,'skin',.08);",
    `  growth(m,[[0,.062,.098],[0,.099,.096],[0,.131,.054]],[.021,.031,.028],p.leaf,'skin',.06,true);
  growth(m,[[0,.073,-.184],[0,.112,-.186],[0,.135,-.19]],[.022,.025,.024],p.leaf,'skin',.06,true);
  growth(m,[[0,.108,.10],[0,.135,-.02],[0,.135,-.19]],[.039,.035,.032],p.leaf,'skin',.08,true);`);
  // Follow the curved rind with vines rather than a broad loop of tubing.
  change("[[s*.06,-.018,.13],[s*.18,-.03,.04],[s*.165,-.026,-.20],[s*.107,.014,-.30]],[.021,.024,.022,.011]",
    "[[s*.044,-.018,.13],[s*.128,-.03,.04],[s*.143,-.026,-.20],[s*.107,.014,-.30]],[.017,.023,.018,.009]");
  // Pepper and cocoa ridges are longitudinal pigmentation and continuous
  // ribbing in the swept fruit, with the existing tips still articulated.
  change(`    growth(m,[[s*.05,.04,.14],[s*.12,.05,.065],[s*.11,.07,-.11],[s*.045,.081,-.28]],[.02,.028,.026,.007],'#f47c41','skin');
`,'');
  change("[.067,.141,.128,.082,.054],p.body,'skin',.04);",
    "[.067,.141,.128,.082,.054],p.body,'skin',.083,true);");
  change(`  for(let i=0;i<8;i++){
    const a=i*PI*2/8,x=Math.sin(a),y=Math.cos(a);
    pipe(m,[[x*.069,.016+y*.069,.142],[x*.138,.019+y*.138,.02],[x*.129,.028+y*.129,-.13],[x*.105,.03+y*.105,-.22]],.021,i%2?'#d39654':'#815036','skin');
  }`,'');
  change("[.093,.145,.128,.104],'#ad7042','skin',.12);",
    "[.093,.145,.128,.104],'#ad7042','skin',.16,true);");
  change(`    pipe(m,[[x*.058,.02+y*.058,.127],[x*.133,.029+y*.133,.035],[x*.124,.036+y*.124,-.12],[x*.075,.038+y*.075,-.23]],.010,'#79528f','skin');
`,'');
  change("[.064,.143,.132,.083,.054],p.body,'skin',.025);",
    "[.064,.143,.132,.083,.054],p.body,'skin',.075,true);");
  // Retain the bore and radius of each socket. Round its lip into the
  // throat with one connected surface and progressively dark tissue.
  const socketStart=code.indexOf('function socket(');
  const socketEnd=code.indexOf('function fpsStem(',socketStart);
  if(socketStart<0||socketEnd<0)throw new Error('Missing seed socket');
  change(code.slice(socketStart,socketEnd),String.raw`
function socket(m,x,y,z,r,outer,inside){
  const rows=[[.81,.024,inside],[.99,.010,outer],[1.08,-.006,outer],[1.02,-.025,outer],
    [.87,-.039,outer],[.71,-.047,inside],[.58,-.044,inside],[.46,-.042,'#253f31'],[.005,-.041,'#253f31']];
  const positions=[],uv=[],rgb=[],indices=[],sides=32;
  for(let i=0;i<rows.length;i++){
    const [radius,depth,paint]=rows[i];
    for(let j=0;j<sides;j++){
      const a=j/sides*PI*2,rr=r*radius*(1+.024*Math.cos(a*6));
      positions.push(x+rr*Math.cos(a),y+rr*Math.sin(a),z+depth);
      uv.push(j/sides,i/(rows.length-1));
      rgb.push(...color(paint).multiplyScalar(.88+.12*Math.cos(a+.4)**2).toArray());
      if(i<rows.length-1){const a=i*sides+j,b=i*sides+(j+1)%sides;indices.push(a,a+sides,b,b,a+sides,b+sides);}
    }
  }
  const g=new THREE.BufferGeometry();
  for(const [name,data,size] of [['position',positions,3],['color',rgb,3],['uv',uv,2]])
    g.setAttribute(name,new THREE.Float32BufferAttribute(data,size));
  g.setIndex(indices);g.computeVertexNormals();g.userData.surface=2;
  m.add(g,'#ffffff',V(0,0,0),V(1,1,1),quat(),'skin');g.dispose();
}
`);
  // Fruit profiles also build elongated stems and tree trunks. Preserve
  // outward normals for both possible row directions.
  change(`  const geometry=new THREE.BufferGeometry();
  geometry.setAttribute('position',new THREE.Float32BufferAttribute(positions,3));
  geometry.setAttribute('uv',new THREE.Float32BufferAttribute(uv,2));
  geometry.setIndex(indices);geometry.computeVertexNormals();
  m.add(geometry,c,V(0,0,0),V(1,1,1),quat(),'skin');geometry.dispose();
}
function facePath`, `  if(rows[0][0]<rows.at(-1)[0])for(let i=0;i<indices.length;i+=3)[indices[i+1],indices[i+2]]=[indices[i+2],indices[i+1]];
  const geometry=new THREE.BufferGeometry();
  geometry.setAttribute('position',new THREE.Float32BufferAttribute(positions,3));
  geometry.setAttribute('uv',new THREE.Float32BufferAttribute(uv,2));
  geometry.setIndex(indices);geometry.computeVertexNormals();
  if(pigment||rows.some(row=>row.length>5)){
    const colors=[],base=color(c);
    const leaf=base.g>base.r*.88&&base.g>base.b*.9;
    for(const [i,row] of rows.entries())for(let j=0;j<sides;j++){
      const a=j/sides*2*PI,t=i/(rows.length-1);
      const paint=pigment?pigment(a,t):color(row[5]??c).multiplyScalar(1+.10*Math.cos(a*5+i*.52));
      if(leaf){
        // Raised midrib and paired veins on the reverse of the trap crown.
        const back=Math.max(0,-Math.cos(a)),dist=Math.abs(Math.sin(a));
        const midrib=back**50;
        const vein=(.5+.5*Math.cos(PI*10*(t-.22*dist)))**4*back*dist*Math.sin(PI*t);
        paint.lerp(color('#d5ea79'),.41*midrib+.48*vein)
          .lerp(color('#25735b'),.28*(1-back)*dist);
      }
      colors.push(...paint.toArray());
    }
    colors.push(...colors.slice(0,3),...colors.slice(-3));
    geometry.setAttribute('color',new THREE.Float32BufferAttribute(colors,3));
    geometry.userData.surface=pigment?2:leaf?1:7;
    c='#ffffff';
  }
  m.add(geometry,c,V(0,0,0),V(1,1,1),quat(),'skin');geometry.dispose();
}
function facePath`);
  return code;
}

export function finishZombies(code, patch) {
  const change=(before,after)=>{code=patch(code,before,after);};
  // Refine only medium and large spheres: buttons and nails retain the cheap
  // tessellation. Hard-edged armor and teeth keep their bevel silhouettes.
  change('new THREE.SphereGeometry(1, 12, 8)', 'new THREE.SphereGeometry(1,Math.max(sx,sy,sz)>.12?20:14,Math.max(sx,sy,sz)>.12?12:9)');
  change('function uniformProfile(p, rows, sides=14)', 'function uniformProfile(p, rows, sides=18, finish=null)');
  change('const radius=1+fold*(Math.cos(angle*3+.8)+.28*Math.sin(angle*5+row*.3));',
    'const radius=1+fold*(1.28*Math.cos(angle*3+.8+row*.27)+.52*Math.sin(angle*5+row*.48));');
  change('    for(let i=0;i<sides;i++) colors.setXYZ(row*sides+i,c.r,c.g,c.b);', `
    for(let i=0;i<sides;i++){
      const a=i*TAU/sides,fold=rows[row][6]||0;
      const light=1+.06*Math.cos(a-.75)+fold*(2.30*Math.cos(a*3+.8+row*.27)+.77*Math.sin(a*5+row*.48));
      colors.setXYZ(row*sides+i,c.r*light,c.g*light,c.b*light);
    }`);
  change('  colors.setXYZ(rows.length*sides+1,last.r,last.g,last.b);', `  colors.setXYZ(rows.length*sides+1,last.r,last.g,last.b);
  if(finish) detailProfile(p,geometry,rows,sides,finish);`);
  change('uniformProfile(p,stripes,20);', "uniformProfile(p,stripes,20,['torso',beltY]);");
  change('uniformProfile(p,rows,18);', "uniformProfile(p,rows,18,['torso',beltY]);");
  change(`    [knee-.095,side*.014,.015,r*.12,r*.13,bare?d.skin:pants],
  ]);`, `    [knee-.095,side*.014,.015,r*.12,r*.13,bare?d.skin:pants],
  ],18,['trouser',side]);`);
  change(`    [-.678,side*.015,.025,r*.36,r*.37,bare?d.skin:pants],
  ]);`, `    [-.678,side*.015,.025,r*.36,r*.37,bare?d.skin:pants],
  ],18,bare?null:['trouser',side]);`);
  change(`    [-.748,side*.004,.116,r*1.25,.205,shoe],
    [-.759,side*.004,.117,r*1.29,.209,sole],
    [-.782,side*.004,.117,r*1.27,.202,sole],
    [-.8,side*.004,.117,r*1.13,.178,sole],
  ],16);`, `    [-.742,side*.004,.116,r*1.24,.204,shoe],
    [-.752,side*.004,.116,r*1.26,.207,clothShade(shoe,.28)],
    [-.759,side*.004,.117,r*1.29,.209,sole],
    [-.765,side*.004,.117,r*1.29,.209,clothShade(sole,.30)],
    [-.782,side*.004,.117,r*1.27,.202,sole],
    [-.8,side*.004,.117,r*1.13,.178,sole],
  ],20,['boot',bootTop]);`);
  change('if(d.robot){costumeLeg(p,id,d,side,lower,foot);return;}', `if(d.robot){
    costumeLeg(p,id,d,side,lower,foot);
    // Sucata's cast foot has an attached, segmented traction pad.
    for(const sign of [-1,1]){
      for(const z of [-.076,.023,.122,.221])foot.box(0x4d5967,sign*.216,-.755,z,.028,.061,.056);
      foot.box(0xa6b4b8,sign*.194,-.661,.117,.023,.043,.160);
      for(const z of [.055,.182])foot.cyl(0x5d666a,sign*.207,-.662,z,.018,.018,.013,0,Math.PI/2,6);
    }
    return;
  }`);
  change('p.rod(STEEL,[.05,-.095,.276],[.11,-.095,.276],.012);',
    'p.rod(STEEL,[.343,.035,.009],[.343,.035,.057],.012); p.ball(STEEL,.343,.035,.058,.016);');
  // Set the softer cheek accents into the jaw. The sculpted scars still use
  // the basic face surfaces and are projected onto the refined skin.
  change('ca(d.shade,-.19,-.020,.139,.096,.073,.082,.3);',
    'ca(new THREE.Color(d.skin).lerp(new THREE.Color(d.shade),.42),-.185,-.020,.127,.096,.073,.080,.3);');
  change('ca(d.skin,.178,-.006,.147,.108,.086,.105,-.4);',
    'ca(d.skin,.168,-.006,.116,.113,.091,.103,-.4);');
  change('ca(d.skin,-.017,jawY,.055,id===\'bruto\'?.29:.25,long?.18:.154,.208,-.08);',
    'ca(d.skin,-.017,jawY+.008,.036,id===\'bruto\'?.30:.266,long?.192:.168,.226,-.08);');
  // Join skull and jaw into one profile. The expressions and cheek scars
  // still occupy their original coordinates, over a continuous skin contour.
  change(`  ca(d.skin,0,.17,0,skull,.285,.248);
  ca(d.skin,-.017,jawY+.008,.036,id==='bruto'?.30:.266,long?.192:.168,.226,-.08);`, `
  const jaw=id==='bruto'?.30:.266, chin=jawY-(long?.192:.168)+.008;
  uniformProfile(p,[
    [.455,0,-.020,skull*s*.11,.036,d.skin],
    [.426,0,-.011,skull*s*.52,.130,d.skin],
    [.364,0,-.004,skull*s*.80,.188,d.skin],
    [.281,0,0,skull*s*.96,.229,d.skin],
    [.175,0,.005,skull*s,.245,d.skin],
    [.084,-.008*s,.016,Math.max(jaw,skull*.93)*s,.238,d.skin],
    [jawY+.012,-.014*s,.035,jaw*s,.223,d.skin],
    [chin+.085,-.021*s,.044,jaw*s*.81,.187,d.skin],
    [chin+.026,-.026*s,.046,jaw*s*.49,.113,d.skin],
    [chin,-.028*s,.045,jaw*s*.16,.041,d.skin],
  ],28);`);
  change('p.geometries.slice(first,first+4).map(g=>new THREE.Mesh(g))',
    'p.geometries.slice(first,first+3).map(g=>new THREE.Mesh(g))');
  change('model.geometries.slice(first,first+4)', 'model.geometries.slice(first,first+3)');
  change('p.ball(d.shade,x,y,z,rx*1.22,ry*1.37,.065,tilt);',
    'p.ball(new THREE.Color(d.skin).lerp(new THREE.Color(d.shade),.76),x,y,z-.014,rx*1.19,ry*1.26,.053,tilt);');
  change('p.ball(pale,x,y,z+.044,rx,ry,.052,tilt);',
    'p.ball(pale,x,y,z+.030,rx,ry,.045,tilt);');
  change('p.ball(0xf2b738,x+look,y-.006,z+.079,rx*.44,ry*.63,.023);',
    'p.ball(0xd58f39,x+look,y-.006,z+.062,rx*.47,ry*.67,.020);\n  p.ball(0xf2b738,x+look,y-.006,z+.067,rx*.40,ry*.58,.017);');
  change('p.ball(INK,x+look,y-.004,z+.096,rx*(slit?.20:.27),ry*.49,.014);',
    'p.ball(INK,x+look,y-.004,z+.080,rx*(slit?.20:.27),ry*.49,.012);');
  change('p.ball(0xfff8db,x+look-.012,y+ry*.22,z+.104,rx*.17,ry*.21,.009);',
    'p.ball(0xfff8db,x+look-.012,y+ry*.22,z+.091,rx*.145,ry*.17,.005);\n  p.ball(0xb3e1dc,x+look+.014,y-ry*.26,z+.089,rx*.07,ry*.075,.003);');
  change('    const c = new THREE.Color(color);\n    const colors = new Float32Array(geometry.attributes.position.count * 3);', `
    const c = new THREE.Color(color);
    const colors = new Float32Array(geometry.attributes.position.count * 3);
    const pos=geometry.attributes.position;`);
  change('      colors[i] = c.r; colors[i+1] = c.g; colors[i+2] = c.b;', `
      const v=i/3,px=pos.getX(v)-x,py=pos.getY(v)-y,pz=pos.getZ(v)-z;
      const contour=geometry.type==='SphereGeometry'&&Math.max(sx,sy,sz)>.08;
      const tone=contour ? 1+.075*Math.tanh(py*6)+.035*Math.sin(px*13+pz*8) : 1;
      colors[i] = c.r*tone; colors[i+1] = c.g*tone; colors[i+2] = c.b*tone;`);
  return code+String.raw`
// Raised seams and thread are fitted to the very triangles of the garment.
// The original profile remains intact, and the details inherit its joint.
function detailProfile(p,geometry,rows,sides,finish){
  const pos=geometry.attributes.position,norm=geometry.attributes.normal,paint=geometry.attributes.color;
  const positions=[],normals=[],uv=[],colors=[],indices=[];
  const [kind,param,hem]=finish;
  const sleeve=kind==='sleeve'||kind==='cuff';
  function atRow(y){
    if(y>=rows[0][0])return 0;
    for(let i=1;i<rows.length;i++)if(y>=rows[i][0])return i-1+(rows[i-1][0]-y)/(rows[i-1][0]-rows[i][0]);
    return rows.length-1;
  }
  function sample(y,angle){
    const r=Math.min(rows.length-1-.00001,atRow(y)),row=Math.floor(r),u=r-row;
    const a=((angle/TAU)%1+1)%1*sides,col=Math.floor(a),v=a-col;
    const ia=row*sides+col,ib=row*sides+(col+1)%sides,ic=ia+sides,id=ib+sides;
    const tri=u+v<=1?[[ia,1-u-v],[ic,u],[ib,v]]:[[id,u+v-1],[ib,1-u],[ic,1-v]];
    const point=V(0,0,0),normal=V(0,0,0),rgb=new THREE.Color(0,0,0);
    for(const [index,weight] of tri){
      point.addScaledVector(new THREE.Vector3().fromBufferAttribute(pos,index),weight);
      normal.addScaledVector(new THREE.Vector3().fromBufferAttribute(norm,index),weight);
      rgb.r+=weight*paint.getX(index);rgb.g+=weight*paint.getY(index);rgb.b+=weight*paint.getZ(index);
    }
    return {point,normal:normal.normalize(),rgb};
  }
  // Build the two sides of a shallow band with the interpolated surface
  // normal. Winding is checked against that normal for every small face.
  function strip(y0,y1,a0,a1,dy,da,steps,thread=false,lift=.0027){
    const first=positions.length/3;
    for(let i=0;i<=steps;i++){
      const t=i/steps,y=THREE.MathUtils.lerp(y0,y1,t),a=THREE.MathUtils.lerp(a0,a1,t);
      for(const across of [-1,0,1]){
        const {point,normal,rgb}=sample(y+dy*across,a+da*across);
        // The outer edges enter the fabric or leather. Only the ridge
        // rises, so a large boss retains real contact after scaling too.
        point.addScaledVector(normal,across===0?lift:-.0012);
        positions.push(...point.toArray()); normals.push(...normal.toArray()); uv.push(i/steps,(across+1)/2);
        const c=thread ? rgb.lerp(new THREE.Color(0xe0bc8e),across===0?.56:.34) : rgb.multiplyScalar(across===0?.56:.78);
        colors.push(...c.toArray());
      }
      if(i<steps){const j=first+i*3;indices.push(j,j+1,j+3,j+1,j+4,j+3,j+1,j+2,j+4,j+2,j+5,j+4);}
    }
  }
  function vertical(y0,y1,a,count){
    strip(y0,y1,a,a,0,.080,Math.max(8,rows.length-1));
    for(let i=0;i<count;i++){
      const y=THREE.MathUtils.lerp(y0,y1,(i+.5)/count);
      strip(y-.007,y+.007,a-.055,a+.055,.0028,-.017,1,true,.0050);
    }
  }
  function horizontal(y,a0,a1,count){
    // Match the cuff facets so the thread never cuts across a corner.
    const steps=sleeve?sides:Math.max(8,Math.ceil(Math.abs(a1-a0)*5));
    strip(y,y,a0,a1,sleeve?.005:.007,0,steps,false,sleeve?.0018:.0027);
    for(let i=0;i<count;i++){
      const a=THREE.MathUtils.lerp(a0,a1,(i+.5)/count);
      strip(y-.001,y+.001,a-.038,a+.038,.0035,0,1,true,sleeve?.0034:.0050);
    }
  }
  if(kind==='torso'){
    for(const sign of [-1,1])vertical(1.32,param+.086,sign*1.15,7);
    horizontal(param+.018,-Math.PI,Math.PI,22);
    horizontal(param-.032,-Math.PI,Math.PI,22);
  }else if(kind==='sleeve'){
    vertical(.047,-.169,param*1.10,4);
    if(hem)horizontal(-.185,-Math.PI,Math.PI,12);
  }else if(kind==='cuff'){
    horizontal(param,-Math.PI,Math.PI,12);
  }else if(kind==='trouser'){
    vertical(rows[1][0],rows[rows.length-4][0],param*1.12,5);
    strip(rows[4][0],rows[4][0],-.86,.86,.006,0,10);
  }else if(kind==='boot'){
    horizontal(-.744,-Math.PI,Math.PI,22);
    horizontal(param-.026,-Math.PI,Math.PI,13);
    horizontal(-.695,-1.40,1.40,9);
    vertical(param-.036,-.729,Math.PI,6);
    for(let i=0;i<12;i++){
      const a=i*TAU/12;
      strip(-.772,-.790,a,a,0,.115,2,false,.0045);
    }
  }
  for(let i=0;i<indices.length;i+=3){
    const [a,b,c]=indices.slice(i,i+3),point=j=>V(...positions.slice(j*3,j*3+3));
    if(point(b).sub(point(a)).cross(point(c).sub(point(a))).dot(V(...normals.slice(a*3,a*3+3)))<0)
      [indices[i+1],indices[i+2]]=[indices[i+2],indices[i+1]];
  }
  if(!indices.length)return;
  const seam=new THREE.BufferGeometry();
  for(const [name,data,size] of [['position',positions,3],['normal',normals,3],['uv',uv,2]])
    seam.setAttribute(name,new THREE.Float32BufferAttribute(data,size));
  seam.setIndex(indices);p.add(seam,0xffffff);
  seam.setAttribute('color',new THREE.Float32BufferAttribute(colors,3));
}
export function desktopPalette(id){ return roster[id]; }
`;
}

export function finishUndeadWeapons(code,patch) {
  code=patch(code,'new THREE.SphereGeometry(1,16,10)','new THREE.SphereGeometry(1,Math.max(sx,sy,sz)>.07?20:14,Math.max(sx,sy,sz)>.07?12:9)');
  code=patch(code,"profile,kind='metal',segments=24","profile,kind='metal',segments=32");
  return code+`\nexport function desktopPalette(id){ return appearance[id]; }\n`;
}
