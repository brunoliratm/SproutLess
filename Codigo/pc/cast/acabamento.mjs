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
  change('const positions=[],uv=[],indices=[],sides=24;', 'const positions=[],uv=[],indices=[],sides=32;');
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
function leaf(m,a,b,width,c,curve=.15,thickness=.17,normal=[0,0,1],material='skin',vein=false,serration=0,smoothFace=false){
  const start=V(...a), end=V(...b), axis=end.clone().sub(start), len=axis.length();
  if(len<.001)return;
  const y=axis.clone().normalize(),x=y.clone().cross(V(...normal)).normalize();
  if(x.lengthSq()<.001)x.copy(y).cross(V(1,0,0)).normalize();
  const z=x.clone().cross(y).normalize();
  const large=len>.22&&width>.065, n=serration?26:large?20:12, sides=12;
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
  const vascular=!smoothFace&&(vein||green&&large);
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
      const u=j/sides*2*PI, lateral=Math.cos(u),up=Math.sin(u)>0?1:-1;
      positions.push(...surface(t,lateral,up).toArray());uv.push(j/sides,t);
      // Keep the rim a little warmer and the underside deeper. A brighter
      // band along the raised midrib stays in contact during flutter.
      const edge=Math.pow(Math.abs(lateral),7);
      const mid=vascular&&up>0?Math.pow(1-Math.abs(lateral),9)*Math.sin(t*PI):0;
      const top=up>0?.11:.01;
      const side=.055*Math.sin(lateral*2.1+t*PI*1.4);
      const pigment=vascular&&up>0?.047*Math.sin(t*PI*5-Math.abs(lateral)*1.7)*Math.abs(lateral):0;
      const tint=base.clone().lerp(light,top+.22*t+edge*.23+mid*.14+side+pigment)
        .lerp(shade,(up<0?.36:.065)+.26*(1-t)**2);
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
  if(vascular){
    // Sample the actual triangulated face, including the serrations. This
    // keeps the vascular ridges continuous over a bent or curled leaf.
    function at(t,lateral){
      const r=THREE.MathUtils.clamp(t*n,0,n-.00001),i=Math.floor(r),f=r-i;
      const theta=Math.acos(THREE.MathUtils.clamp(lateral,-.999,.999))*sides/(2*PI);
      const j=Math.floor(theta),v=theta-j;
      const point=(row,col)=>V(...positions.slice((row*sides+col)*3,(row*sides+col)*3+3));
      const a=point(i,j),b=point(i,j+1),c=point(i+1,j),d=point(i+1,j+1);
      return f+v<=1 ? a.multiplyScalar(1-f-v).addScaledVector(c,f).addScaledVector(b,v) :
        d.multiplyScalar(f+v-1).addScaledVector(b,1-f).addScaledVector(c,1-v);
    }
    const luminance=.2126*base.r+.7152*base.g+.0722*base.b;
    const ink=base.clone().lerp(color(green?(luminance>.39?'#497d3d':'#d5e7a1'):
      luminance>.46?'#b86f89':'#ffd5d0'),green?.58:.50);
    // A narrow colored ridge has a broad central highlight and darker
    // shoulders. Its geometry follows the same mesh under each pivot.
    function ridge(from,to,spread,half,segments){
      const coords=[],tex=[],rgb=[],faces=[];
      for(let i=0;i<=segments;i++){
        const q=i/segments,t=THREE.MathUtils.lerp(from,to,q),lateral=spread*q**1.22;
        const taper=.18+.82*(1-q)**.55;
        for(const across of [-1,0,1]){
          const p=at(t,lateral+across*half*taper);
          p.addScaledVector(z,Math.max(.0016,width*(across===0?.024:.009))*taper+.0010);
          coords.push(...p.toArray());tex.push((across+1)/2,q);
          const paint=ink.clone().lerp(across===0?light:shade,across===0?.13:.20);
          rgb.push(...paint.toArray());
        }
        if(i<segments){const k=i*3;faces.push(k,k+1,k+3,k+1,k+4,k+3,k+1,k+2,k+4,k+2,k+5,k+4);}
      }
      const rib=new THREE.BufferGeometry();
      rib.setAttribute('position',new THREE.Float32BufferAttribute(coords,3));
      rib.setAttribute('color',new THREE.Float32BufferAttribute(rgb,3));
      rib.setAttribute('uv',new THREE.Float32BufferAttribute(tex,2));
      rib.setIndex(faces);rib.computeVertexNormals();rib.userData.surface=1;
      m.add(rib,'#ffffff',V(0,0,0),V(1,1,1),quat(),'skin');rib.dispose();
    }
    ridge(.055,.96,0,large?.067:.058,n);
    if(large)for(const root of [.24,.45,.66])for(const sign of [-1,1]){
      const reach=.19*(1.21-root*.49);
      ridge(root,root+reach,sign*.79,.032,7);
    }
  }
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
  const tint=color(c),green=tint.g>tint.r*.88&&tint.g>tint.b*.90;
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

  // The grip and its travelling sheath form a stalk with flutes and a
  // leaf scar. A fixed collar overlaps it as it bends during recoil.
  change("p=palettes[name],root=new THREE.Group();","p={...palettes[name],species:name},root=new THREE.Group();");
  const gripStart=code.indexOf('function fpsStem(');
  const gripEnd=code.indexOf('function seedFlower(',gripStart);
  if(gripStart<0||gripEnd<0)throw new Error('Missing weapon stalk');
  change(code.slice(gripStart,gripEnd),String.raw`
function weaponStalk(m,p,r,collar=false){
  const id=p.species;
  const twig=['cacau','coco'].includes(id);
  const tips=['orquidea','lavanda','lirio','hortela'].includes(id);
  const points=collar?[[.021,-.044,.173],[.013,-.008,.16],[.003,.016,.119],[0,.021,.047]]:
    [[.055,-.337,.332],[.032,-.163,.227],[.023,-.061,.184],[.013,-.009,.157]];
  const line=new THREE.CatmullRomCurve3(points.map(v=>V(...v)));
  const n=30,sides=40,frames=line.computeFrenetFrames(n,false);
  const pos=[],uv=[],rgb=[],idx=[];
  const base=color(p.leaf).lerp(color(twig?'#ad7541':tips?'#38958f':'#588822'),twig?.65:.24);
  const shade=base.clone().lerp(color(twig?'#4b332d':'#123d32'),.74);
  const light=color(twig?'#ffd575':tips?'#bcf7c3':'#d4f165');
  const blend=base.clone().lerp(light,twig?.18:.16);
  for(let i=0;i<=n;i++){
    const t=i/n,center=line.getPointAt(t);
    const radius=r*(collar?.40+.21*Math.sin(t*PI):.56+.061*Math.cos(t*PI*2.6)-.081*t);
    for(let j=0;j<sides;j++){
      const a=j/sides*2*PI,w=a+.21*t;
      const flute=Math.pow(.5+.5*Math.cos(w*6),3);
      const fibre=Math.pow(.5+.5*Math.cos(w*12),4);
      const seam=t-(collar?.34:.51)-.053*Math.cos(a+.8);
      const fold=Math.exp(-(seam*seam)/.0028);
      const crease=Math.exp(-((seam+.085)**2)/.002);
      const rr=radius*(.98+.082*flute+.027*fibre+.115*fold);
      const q=center.clone().addScaledVector(frames.normals[i],rr*Math.cos(a))
        .addScaledVector(frames.binormals[i],rr*Math.sin(a));
      pos.push(...q.toArray());uv.push(j/sides,t);
      const paint=shade.clone().lerp(blend,.23+.19*t+.40*flute+.19*fibre)
        .lerp(light,.43*fold+.09*flute).multiplyScalar(1-.35*crease-.15*Math.pow(Math.max(0,-Math.cos(w*6)),5));
      rgb.push(...paint.toArray());
      if(i<n){const k=i*sides+j,l=i*sides+(j+1)%sides;idx.push(k,l,k+sides,l,l+sides,k+sides);}
    }
  }
  for(const end of [0,n]){
    const center=pos.length/3,first=end*sides;
    pos.push(...line.getPointAt(end/n).toArray());uv.push(.5,end/n);
    rgb.push(...base.toArray());
    for(let i=0;i<sides;i++){
      const a=first+i,b=first+(i+1)%sides;
      if(end===0)idx.push(center,b,a);else idx.push(center,a,b);
    }
  }
  const g=new THREE.BufferGeometry();
  for(const [name,data,size] of [['position',pos,3],['color',rgb,3],['uv',uv,2]])
    g.setAttribute(name,new THREE.Float32BufferAttribute(data,size));
  g.setIndex(idx);g.computeVertexNormals();g.userData.surface=1;
  m.add(g,'#ffffff',V(0,0,0),V(1,1,1),quat(),'skin');g.dispose();
}
function fpsStem(m,p,r=.077){
  const id=p.species;
  const cold=['lirio','hortela','lavanda','orquidea'].includes(id);
  const broad=['melancia','coco','cebola','cacau'].includes(id);
  const twig=['cacau','coco'].includes(id);
  const slim=['lirio','bambu','lavanda','hortela','orquidea'].includes(id);
  anchored(m,'weapon-stock',[0,0,0],[0,0,.20],b=>{
    weaponStalk(b,p,r);
    // The underside fans out from two successive growth nodes, leaving
    // space between the leaves. Stalk motion carries both blades with it.
    for(const s of [-1,1]){
      const a=[.023+s*r*.08,-.069,.187], tip=[s*(broad?.189:.141),s>0?-.111:-.159,slim?-.104:.025];
      anchored(b,'weapon-leaf',a,tip,m=>leaf(m,a,tip,slim?.026:.041,
        s<0?p.leaf:p.light,.14,.17,[s,.95,0],'skin',true,slim?.014:.066));
    }
  });
  weaponStalk(m,p,r,true);
  // Sepals wrap the rear of each bud. The inner rim, folded midrib and
  // coloured underside remain visible to the first-person camera.
  const collars={
    abacaxi:[6,.138,.063,.171],pimenta:[5,.139,.050,.166],
    melancia:[5,.148,.057,.140],lirio:[3,.087,.040,.162],
    orquidea:[3,.096,.043,.122],
    hortela:[4,.081,.038,.112],cebola:[3,.125,.051,.128],
    maracuja:[5,.110,.056,.141],
    coco:[3,.119,.056,.143],lavanda:[3,.085,.034,.125],
    bananeira:[3,.117,.057,.142],cacau:[5,.125,.051,.147]
  };
  if(!collars[id])return;
  const [count,wrap,width,length]=collars[id];
  const root=twig?'#54412a':cold?'#215257':'#234731';
  const rim=cold?'#a5ede1':twig?'#dfc371':'#c2db5e';
  for(let i=0;i<count;i++){
    const a=2*PI*i/count+(id==='abacaxi'?.21:slim?.36:.06);
    const tip=length*(1.0+.12*Math.cos(a*2.3));
    const blade=color(p.leaf).lerp(color(cold?'#4da79c':twig?'#849138':'#76ae33'),.38+.16*Math.sin(a*2.6));
    const end=wrap*(1.01+.05*Math.sin(a*2.8));
    const rows=[[.163,r*.22,.006],[.154,r*.64,width*.58],[.134,wrap*.68,width],
      [.163-tip*.58,wrap*.93,width*.78],[.163-tip*.83,end,width*.45],[.163-tip,end+.014,.0005]];
    budBlade(m,a,.019,rows,{base:blade,root,back:root,edge:rim,vein:rim,compact:true,
      texture:'sepal',surface:1,cup:-.017,thick:.0046,relief:.0045,ruffle:.14,fixed:true});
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
  }`,`  pineappleRind(m);`);
  change("  for(const s of [-1,1]) foliage(m,p,[s*.05,.09,.095],[s*.16,.145,-.05],.055,.24,p.dark,[s,1,0]);","");
  change('function pineappleBud(m,p) {',String.raw`
function pineappleRind(m){
  const xyz=[],uv=[],rgb=[],indices=[],n=112,sides=140;
  const gold=color('#faac22'),yellow=color('#ffe58a'),crease=color('#925023');
  const wrap=a=>a-Math.round(a);
  for(let i=0;i<=n;i++){
    const t=i/n,row=t*8-.5,z=.14-.41*t;
    const swell=.012+.988*Math.sin(PI*t)**.60;
    for(let j=0;j<sides;j++){
      const a=j/sides*2*PI,u=j/sides*10;
      let distance=Infinity,du=0,dv=0,cx=0,cy=0;
      for(const r of [Math.floor(row),Math.ceil(row)]){
        const x=wrap(u-r*.5),v=row-r,d=Math.abs(x)*2+Math.abs(v);
        if(d<distance){distance=d;du=x;dv=v;cx=Math.round(u-r*.5);cy=r;}
      }
      const smoothDistance=Math.sqrt(4*du*du+.0036)+Math.sqrt(dv*dv+.0036)-.12;
      const rim=THREE.MathUtils.smoothstep(smoothDistance,.66,.925);
      const pore=Math.exp(-((du/.10)**2+((dv-.05)/.18)**2));
      const lip=Math.exp(-((du/.17)**2+((dv+.19)/.15)**2));
      const raised=(.010*(1-rim)-.0045*pore+.005*lip-.0015*rim)*swell;
      xyz.push(Math.sin(a)*(.127*swell+raised),.03+Math.cos(a)*(.122*swell+raised),z);
      uv.push(j/sides,t);
      const tint=gold.clone().lerp(yellow,.11+.19*(1-rim)+.08*Math.sin(cx*3.1+cy*2.2))
        .lerp(crease,.66*rim+.82*pore).lerp(yellow,.57*lip).multiplyScalar(.89+.092*Math.sin(PI*t));
      rgb.push(...tint.toArray());
      if(i<n){const a=i*sides+j,b=i*sides+(j+1)%sides;indices.push(a,b,a+sides,b,b+sides,a+sides);}
    }
  }
  const g=new THREE.BufferGeometry();
  for(const [name,data,size] of [['position',xyz,3],['color',rgb,3],['uv',uv,2]])
    g.setAttribute(name,new THREE.Float32BufferAttribute(data,size));
  g.setIndex(indices);g.computeVertexNormals();g.userData.surface=2;
  m.add(g,'#ffffff',V(0,0,0),V(1,1,1),quat(),'skin');g.dispose();
}
function pineappleBud(m,p) {`);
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
  const socketEnd=code.indexOf('function weaponStalk(',socketStart);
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
  if(rows.some(row=>row.length>5)){
    const colors=[];
    for(const [i,row] of rows.entries())for(let j=0;j<sides;j++){
      const a=j/sides*2*PI,paint=color(row[5]??c).multiplyScalar(1+.10*Math.cos(a*5+i*.52));
      colors.push(...paint.toArray());
    }
    colors.push(...color(rows[0][5]??c).toArray(),...color(rows.at(-1)[5]??c).toArray());
    geometry.setAttribute('color',new THREE.Float32BufferAttribute(colors,3));
    const base=color(c);
    geometry.userData.surface=base.g>base.r*.88&&base.g>base.b*.9?1:7;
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
  change('uniformProfile(p,sleeveRows);', "uniformProfile(p,sleeveRows,18,['sleeve',side]);");
  change(`      [-.490,x,.087,.030,.030,0x5c4135],
    ]);`, `      [-.490,x,.087,.030,.030,0x5c4135],
    ],18,['cuff',-.386]);`);
  change(`    [end+.045,wristX,.085,r*.68,r*.71,wristColor],
  ]);`, `    [end+.045,wristX,.085,r*.68,r*.71,wristColor],
  ],18,cuff?['cuff',cuffY]:null);`);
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
  const [kind,param]=finish;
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
    strip(y,y,a0,a1,.007,0,Math.max(8,Math.ceil(Math.abs(a1-a0)*5)));
    for(let i=0;i<count;i++){
      const a=THREE.MathUtils.lerp(a0,a1,(i+.5)/count);
      strip(y-.001,y+.001,a-.038,a+.038,.0035,0,1,true,.0050);
    }
  }
  if(kind==='torso'){
    for(const sign of [-1,1])vertical(1.32,param+.086,sign*1.15,7);
    horizontal(param+.018,-Math.PI,Math.PI,22);
    horizontal(param-.032,-Math.PI,Math.PI,22);
  }else if(kind==='sleeve'){
    vertical(.047,-.169,param*1.10,4);
    horizontal(-.187,-Math.PI,Math.PI,12);
  }else if(kind==='cuff'){
    horizontal(param-.014,-Math.PI,Math.PI,12);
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
  code=patch(code,'profile.map(([r,d])=>new THREE.Vector2(r,d)),24','profile.map(([r,d])=>new THREE.Vector2(r,d)),32');
  return code+`\nexport function desktopPalette(id){ return appearance[id]; }\n`;
}
