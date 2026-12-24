/* The viewmodel is usually seen from behind. Build the rind and the floral
 * segments all the way around the axis, including the hidden side of the
 * throat. The stock and the original emission frame are owned by the rig. */
export function finishBuds(code, patch) {
  const replacements = [
    ['chilliBud', 'bambooBud', tooling + pepper],
    ['bambooBud', 'watermelonBud', bamboo],
    ['watermelonBud', 'lilyBud', watermelon],
    ['lilyBud', 'cashewBud', lily],
    ['cashewBud', 'orchidBud', cashew],
    ['orchidBud', 'cacaoBud', orchid],
    ['cacaoBud', 'mintBud', cacao],
    ['mintBud', 'pitayaBud', mint],
    ['onionBud', 'cornBud', onion],
  ];
  for (const [name, next, source] of replacements) {
    const start = code.indexOf(`function ${name}(`);
    const end = code.indexOf(`function ${next}(`, start);
    if (start < 0 || end < 0) throw new Error(`Missing bud generator: ${name}`);
    code = patch(code, code.slice(start, end), source + '\n');
  }
  return code;
}

const tooling = String.raw`
const budClamp = (v, min=0, max=1) => Math.max(min, Math.min(max, v));
const budEase = (v, low, high) => THREE.MathUtils.smoothstep(v,low,high);
const budBell = (x, scale) => Math.exp(-Math.pow(x/scale,2));
const budBlend = THREE.MathUtils.lerp;

// A shape is a sequence of sections in the actual viewmodel frame. Cubics
// connect the sections without angular shoulders; the colored skin follows
// the very same curved surface rather than separate applied strips.
function budSection(z,rx,ry,y,paint,x=0){return [z,x,y,rx,ry,paint];}
function budInterp(rows,i,f,k,smooth=true){
  const a=rows[i][k],b=rows[i+1][k];
  if(!smooth)return budBlend(a,b,f);
  const prev=rows[Math.max(0,i-1)][k],next=rows[Math.min(rows.length-1,i+2)][k];
  // Damp tangents at local extrema so small features (the mouth and the
  // tapered leaf tips) keep their designed shape and don't invert.
  const slope=(from,to)=>from*to<=0?0:2*from*to/(from+to);
  const da=i===0?b-a:slope(a-prev,b-a);
  const db=i===rows.length-2?b-a:slope(b-a,next-b);
  return a+(da+((3*(b-a)-2*da-db)+(2*(a-b)+da+db)*f)*f)*f;
}
function budGeometry(m,positions,rgb,uv,indices,surface=2,material='skin'){
  const g=new THREE.BufferGeometry();
  g.setAttribute('position',new THREE.Float32BufferAttribute(positions,3));
  g.setAttribute('color',new THREE.Float32BufferAttribute(rgb,3));
  g.setAttribute('uv',new THREE.Float32BufferAttribute(uv,2));
  g.setIndex(indices);g.computeVertexNormals();g.userData.surface=surface;
  m.add(g,'#ffffff',V(0,0,0),V(1,1,1),quat(),material);g.dispose();
}
function budLoft(m,rows,detail=null,sides=56,steps=5,surface=2,smooth=true){
  const positions=[],rgb=[],uv=[],indices=[];
  const pigments=rows.map(row=>color(row[5]));
  const n=(rows.length-1)*steps;
  for(let i=0;i<=n;i++){
    const t=i/n,k=Math.min(rows.length-2,Math.floor(i/steps)),f=i/steps-k;
    const [z,x,y,rx,ry]=Array.from({length:5},(_,j)=>budInterp(rows,k,f,j,smooth));
    for(let j=0;j<sides;j++){
      const a=j/sides*2*PI,paint=pigments[k].clone().lerp(pigments[k+1],f);
      const extra=detail?detail(a,t,z,paint,rx,ry):null;
      const r=extra?.radius??1,dz=extra?.depth??0;
      positions.push(x+rx*r*Math.sin(a),y+ry*r*Math.cos(a),z+dz);
      rgb.push(...paint.toArray());uv.push(j/sides,t);
      if(i<n){const v=i*sides+j,w=i*sides+(j+1)%sides;indices.push(v,w,v+sides,w,w+sides,v+sides);}
    }
  }
  // Close the small bases too. Visible concave parts are drawn in the same
  // winding as the outer skin by letting their last sections turn inward.
  for(const ring of [0,n]){
    const row=ring===0?rows[0]:rows.at(-1),c=positions.length/3;
    positions.push(row[1],row[2],row[0]);rgb.push(...color(row[5]).toArray());uv.push(.5,ring/n);
    for(let j=0;j<sides;j++){
      const a=ring*sides+j,b=ring*sides+(j+1)%sides;
      if(ring===0)indices.push(c,b,a);else indices.push(c,a,b);
    }
  }
  budGeometry(m,positions,rgb,uv,indices,surface);
}

// Entire lip including the shadowed funnel and its base. The latter lies
// inside the bore and supplies a point at the exact animated emission site.
function budThroat(m,x,y,z,r,outer,highlight,inside,lobes=6){
  const s=(d,k,c)=>budSection(z+d,r*k,r*k,y,c,x);
  budLoft(m,[s(.048,.66,outer),s(.038,.86,outer),s(.023,1,outer),
    s(.009,1.04,highlight),s(-.003,.96,highlight),s(-.008,.74,outer),
    s(-.003,.58,inside),s(.013,.41,inside),s(.019,.24,'#262b23'),s(0,.0005,'#202a24')],
    (a,t,depth,paint)=>{
      const fluting=Math.cos(a*lobes+.15);
      paint.multiplyScalar(1+.11*fluting*(1-budEase(t,.65,1)));
      return {radius:1+.035*fluting};
    },44,3,2,false);
}

// A petal is a double-sided closed sheet of sculpted tissue. Its radial
// profile, transverse cup and vein relief are sampled independently so a
// lanceolate lily sepal and a broad ruffled orchid lip keep distinct forms.
function budBlade(m,a,cy,rows,style){
  const radial=[Math.sin(a),Math.cos(a)],lateral=[Math.cos(a),-Math.sin(a)];
  const point=(z,r)=>[radial[0]*r,cy+radial[1]*r,z];
  const anchor=point(rows[0][0],rows[0][1]);
  const widest=rows.reduce((out,row)=>row[1]>out[1]?row:out,rows[0]);
  const tip=point(widest[0],widest[1]);
  const {base,edge,root,vein,back,texture='soft',cup=.025,thick=.007,ruffle=0,relief=.004}=style;
  const baseColor=color(base),edgeColor=color(edge),rootColor=color(root),veinColor=color(vein),backColor=color(back);
  const speckleColor=color(style.speckle??root);
  const n=style.compact?20:36,columns=style.compact?12:20,count=(n+1)*(columns+1);
  const pos=[],rgb=[],uv=[],idx=[];
  const draw=b=>{
    for(let face=0;face<2;face++)for(let i=0;i<=n;i++){
      const t=i/n,h=t*(rows.length-1),k=Math.min(rows.length-2,Math.floor(h)),f=h-k;
      const [z,r,w]=Array.from({length:3},(_,q)=>budInterp(rows,k,f,q));
      const swell=Math.sin(t*PI),spineFade=Math.min(1,t*7,(1-t)*8);
      for(let j=0;j<=columns;j++){
        const u=j/columns*2-1,v=Math.abs(u),cross=Math.sqrt(Math.max(0,1-u*u));
        const scallop=texture==='leaf'?1-.10*(.5+.5*Math.cos(t*PI*23))**2:1;
        const width=w*scallop*(1+ruffle*.05*Math.sin(t*PI*15)*v**4);
        const branch=budBell(Math.sin((t-v*.17)*PI*5),.18)*budEase(v,.08,.22)*(1-v);
        const midrib=budBell(u,.12);
        const fibre=budBell(Math.sin((u*5+t*.8)*PI),.28)*(1-v);
        const ridges=texture==='leaf'?.94*midrib+.72*branch: .66*midrib+.17*fibre;
        const ripple=ruffle*.007*Math.sin(t*PI*13+u*2)*v**3*swell;
        const rr=r+cup*v*v*swell+ripple+(face===0?1:-1)*thick*cross*spineFade
          +(face===0?relief*ridges*spineFade:0);
        const zz=z+ruffle*.004*Math.cos(t*PI*9+u*4)*v*v*swell;
        pos.push(radial[0]*rr+lateral[0]*u*width,cy+radial[1]*rr+lateral[1]*u*width,zz);
        const paint=baseColor.clone().lerp(rootColor,.80*(1-budEase(t,.035,.55)))
          .lerp(edgeColor,.50*v**4+.35*budEase(t,.60,.98));
        if(face===1)paint.lerp(backColor,.45);
        if(texture==='husk')paint.lerp(veinColor,(.47*midrib+.26*branch+.08*fibre)*spineFade)
          .multiplyScalar(.96+.06*Math.cos(t*PI*10-v*6));
        else if(texture==='leaf')paint.lerp(veinColor,(.40*midrib+.34*branch)*spineFade).multiplyScalar(1+.06*Math.sin(t*PI*10-v*4)*(1-midrib));
        else {
          paint.lerp(veinColor,(.30*midrib+.12*fibre)*spineFade);
          if(texture==='orchid'||texture==='lily'){
            const spots=budBell(Math.sin(19*t+u*11),.23)*budBell(Math.sin(u*24-t*8),.36);
            paint.lerp(speckleColor,spots*.64*budBell(t-.46,.22)*budEase(v,.04,.35));
          }
        }
        rgb.push(...paint.toArray());uv.push(j/columns,t);
        if(i<n&&j<columns){
          const p=face*count+i*(columns+1)+j,q=p+columns+1;
          if(face===0)idx.push(p,p+1,q,p+1,q+1,q);else idx.push(p,q,p+1,p+1,q,q+1);
        }
      }
    }
    // The two faces join at the wavy margins, including the root and tip.
    const stitch=(p,q)=>idx.push(p,q,p+count,q,q+count,p+count);
    for(let i=0;i<n;i++){
      const p=i*(columns+1),q=p+columns+1;
      stitch(p,q);stitch(q+columns,p+columns);
    }
    for(let j=0;j<columns;j++){
      stitch(j+1,j);stitch(n*(columns+1)+j,n*(columns+1)+j+1);
    }
    budGeometry(b,pos,rgb,uv,idx,style.surface??(texture==='leaf'?1:2));
  };
  if(style.fixed)draw(m);else anchored(m,style.pivot??'weapon-petal',anchor,tip,draw);
}
`;

const pepper = String.raw`
function chilliBud(m,p){
  fpsStem(m,{...p,leaf:'#5e8548',light:'#91bf5b'},.078);
  const s=budSection,warm=color('#fbc054'),deep=color('#8d3029');
  // Swept chilli fruit: full shoulders, bent lower neck and silky valleys
  // where the locules meet. The rear shoulder turns from amber into red.
  budLoft(m,[s(.175,.030,.027,.012,'#d37b34'),s(.135,.079,.072,.015,'#e88a34'),
    s(.075,.127,.113,.019,'#e6502d',-.009),s(-.008,.137,.119,.027,'#f34831',-.008),
    s(-.125,.108,.099,.026,'#e63529',.004),s(-.218,.080,.077,.010,'#d73125',.014),
    s(-.304,.055,.049,.018,'#d94a29',.013),s(-.361,.044,.038,.040,'#ef8137',.005),
    s(-.425,.039,.034,.051,'#e4a148')],(a,t,z,paint)=>{
      const angle=a+.30*Math.sin(7*t)+.13*Math.sin(21*t),
        ridge=(.5+.5*Math.cos(angle*4))**2;
      const lobe=1+.057*Math.cos(angle*3)+.037*ridge;
      const blush=budEase(Math.cos(a-.73),-.1,.95)*budBell(t-.28,.33);
      paint.lerp(warm,.29*blush+.07*ridge).lerp(deep,.20*(1-ridge)*budBell(t-.54,.48));
      paint.multiplyScalar(1+.018*Math.cos(a*31+z*63)*Math.sin(z*51+a*11));
      return {radius:lobe};
    },76,8);
  // The flaring tip keeps its own articulated folds, rising straight out of
  // the neck and curling back from the hot centre.
  for(let i=0;i<5;i++){
    const a=PI*2*(i+.5)/5;
    budBlade(m,a,.05,[[-.302,.042,.003],[-.345,.050,.021],[-.389,.068,.027],
      [-.433,.082,.020],[-.45,.071,.001]],
      {base:i%2?'#db722f':'#e99134',root:'#cb4126',edge:'#ffd063',vein:'#ffb34b',back:'#a83a21',
       cup:.009,thick:.007,relief:.0025,ruffle:.40});
  }
  budThroat(m,0,.051,-.461,.048,'#c4582b','#ffc368','#812b1b',5);
  return [0,.051,-.459];
}
`;

const bamboo = String.raw`
function bambooBud(m,p){
  fpsStem(m,p,.062);
  const s=budSection,light=color('#d9df83'),groove=color('#596d32');
  const nodes=[.145,.033,-.090,-.216,-.339,-.420];
  budLoft(m,[s(.174,.048,.048,.031,'#829946'),s(.145,.066,.064,.031,'#b0bf61'),
    s(.035,.064,.062,.031,'#92b25b'),s(-.090,.058,.057,.031,'#9aba61'),
    s(-.216,.051,.052,.031,'#86aa4d'),s(-.339,.046,.046,.031,'#a3bf61'),
    s(-.419,.045,.045,.031,'#b4cb70'),s(-.446,.050,.050,.031,'#c6cf7e')],
    (a,t,z,paint)=>{
      const node=nodes.reduce((near,v)=>Math.abs(v-z)<Math.abs(near-z)?v:near,nodes[0]);
      const seam=z-node-.003*Math.sin(a*3+.5);
      const lip=budBell(seam+.003,.007),scar=budBell(seam-.010,.0045);
      const fine=(.5+.5*Math.cos(a*21+.12*Math.sin(z*9)))**5;
      const strand=(.5+.5*Math.cos(a*9+.35*Math.cos(z*18)))**3;
      const wax=budEase(Math.cos(a-.3),-.3,.88);
      paint.lerp(light,.17*strand+.21*lip+.22*wax).lerp(groove,.52*scar+.09*fine);
      return {radius:.987+.105*lip-.018*scar+.009*fine+.012*strand};
    },68,24,1);
  // Young culms fork immediately above a raised node; the slimmer one is
  // darker and carries its own two miniature nodes and a pale cut face.
  budLoft(m,[s(.110,.024,.026,.076,'#678b40'),s(.070,.033,.036,.115,'#80a34b',-.008),
    s(.006,.031,.031,.135,'#77a04d',-.013),s(-.073,.028,.028,.136,'#a3bb63',-.012),
    s(-.153,.025,.026,.121,'#81aa4d',-.006),s(-.191,.029,.029,.108,'#c3d985')],
    (a,t,z,paint)=>{
      const ridge=budBell(z+.073,.005)+budBell(z-.065,.006);
      paint.lerp(light,ridge*.33+.08*Math.cos(17*a)**2).lerp(groove,.20*budBell(z+.081,.004));
      return {radius:1+.16*ridge+.02*Math.cos(a*8)};
    },40,12,1);
  budThroat(m,0,.108,-.220,.027,'#93a75b','#e2d793','#46532e',4);
  // A sheath lies along the younger culm and opens into an elongated pair
  // of narrow bamboo blades. It is anchored at a structural node.
  for(const [a,tip] of [[1.36,.125],[-1.77,.112]]){
    budBlade(m,a,.026,[[.081,.057,.002],[.037,.072,.023],[-.035,.100,.027],
      [-.143,tip,.021],[-.197,tip*.93,.001]],
      {base:'#91b64c',root:'#759346',edge:'#cee18b',vein:'#e3e291',back:'#526e37',
       texture:'leaf',cup:.008,relief:.002,thick:.003,pivot:'weapon-leaf'});
  }
  budThroat(m,0,.031,-.488,.052,'#a8bd5f','#efd993','#526035',5);
  return [0,.031,-.47];
}
`;

const watermelon = String.raw`
function watermelonBud(m,p){
  fpsStem(m,p,.103);
  const s=budSection,dark=color('#24683e'),light=color('#91cd53'),pale=color('#dce6a0');
  // A full striped melon with a fresh-cut band at its bloom end. All of
  // the skin markings follow the widened oval, right down into the belly.
  budLoft(m,[s(.187,.026,.026,.018,'#6a9c4a'),s(.149,.087,.080,.021,'#60a344'),
    s(.083,.141,.131,.022,'#68ac51'),s(-.030,.154,.145,.024,'#6bb44e'),
    s(-.145,.149,.132,.025,'#67ad4a'),s(-.221,.130,.118,.028,'#71ae45'),
    s(-.257,.123,.111,.029,'#88b648'),s(-.269,.121,.108,.029,'#b0ce72'),
    s(-.283,.115,.104,.029,'#e1e6a3'),s(-.293,.112,.102,.029,'#e5b68a'),
    s(-.312,.111,.100,.029,'#ec8273'),s(-.333,.096,.087,.029,'#e46f68'),
    s(-.354,.061,.057,.029,'#c85359')],(a,t,z,paint)=>{
      const wave=a*8+.35*Math.sin(z*15+a*2)+.32*Math.sin(z*33-a*4)+.16*Math.sin(z*73+a*8);
      const stripe=budEase(Math.cos(wave),-.28,.35+.19*Math.sin(z*18+a));
      const rind=budEase(z,-.282,-.253),flesh=1-budEase(z,-.298,-.282);
      paint.lerp(dark,.82*stripe*rind).lerp(light,(1-stripe)*.17*rind);
      const marble=.5+.5*Math.sin(a*23+z*72)*Math.cos(a*19-z*48);
      paint.lerp(pale,.09*marble*rind+.07*Math.cos(a*13+z*18)**2*flesh);
      const rib=.012*Math.cos(a*8+.3*Math.sin(18*z))*rind;
      return {radius:1+rib+.008*Math.cos(a*3)};
    },100,6);
  // The seeds nest into the cut flesh, oriented along the radial fibres.
  // The exposed shoulder of each seed lies close to the pink surface.
  for(let i=0;i<8;i++){
    const a=(i+.35)*PI/4,r=.081+.005*Math.cos(i*3.7);
    const x=r*Math.sin(a),y=.029+r*.91*Math.cos(a);
    const z=-.340+.006*Math.sin(i*2.8);
    ball(m,x,y,z,.010,.021,.009,'#422e27','skin',quat(.12,0,-a),true);
    ball(m,x+.002,y+.002,z-.004,.004,.012,.004,'#896b48','skin',quat(.12,0,-a),true);
  }
  // Two leaves hug the lower sides; most of the melon remains exposed.
  for(const a of [1.9,4.1]){
    budBlade(m,a,.024,[[.129,.072,.002],[.080,.139,.031],[-.012,.164,.040],
      [-.091,.172,.031],[-.166,.157,.006]],
      {base:'#559f4c',root:'#447a3e',edge:'#a4d063',vein:'#bfdc81',back:'#2f683d',texture:'leaf',
       cup:.005,thick:.004,relief:.003,pivot:'weapon-leaf'});
  }
  budThroat(m,0,.029,-.399,.057,'#d86d67','#fbb29a','#764141',7);
  return [0,.029,-.43];
}
`;

const lily = String.raw`
function lilyBud(m,p){
  fpsStem(m,p,.073);
  const s=budSection,shadow=color('#5187b1'),silver=color('#ecfcfc');
  // The flower has a tapered calyx and slender tubular corolla. Its pale
  // sepals overlap at the root; separate lily tepals flare at the distal end.
  budLoft(m,[s(.155,.041,.040,.022,'#5895a6'),s(.099,.072,.067,.024,'#72b4ce'),
    s(.022,.086,.081,.027,'#9dd9e6'),s(-.096,.075,.071,.028,'#b3e7ee'),
    s(-.189,.058,.058,.033,'#a0dfe7'),s(-.284,.047,.049,.037,'#86cbdc'),
    s(-.364,.047,.047,.037,'#b9ebef'),s(-.430,.048,.046,.037,'#a4d9e4')],
    (a,t,z,paint)=>{
      const rib=(.5+.5*Math.cos(a*6+.24))**3;
      paint.lerp(shadow,.30*(1-rib)).lerp(silver,.16*rib);
      return {radius:1+.066*rib};
    },56,7);
  for(let i=0;i<3;i++){
    const a=(i*2+.5)*PI/3;
    budBlade(m,a,.033,[[.083,.063,.002],[.008,.086,.043],[-.114,.080,.046],
      [-.219,.075,.038],[-.293,.073,.016],[-.315,.068,.001]],
      {base:'#8ec8dd',root:'#6ca9c2',edge:'#c1f5f7',vein:'#d2fcfa',back:'#609fc2',
       cup:.007,thick:.004,relief:.002,texture:'lily',speckle:'#6daac6',fixed:true});
  }
  for(let i=0;i<6;i++){
    const a=(i+.11)*PI/3,outer=i%2===0;
    budBlade(m,a,.035,[[-.223,.049,.002],[-.274,.064,.036],[-.328,.094,.053],
      [-.378,.129,.045],[-.383,.151,.021],[-.355,.158,.001]],
      {base:outer?'#c3eef4':'#aedeed',root:'#72bacc',edge:'#f3ffff',vein:'#fbffff',back:'#75b0cf',
       cup:-.020,thick:.0045,relief:.003,texture:'lily',speckle:'#508fbe',ruffle:.28});
    // Anthers of blue pollen ice on six slender, rooted filaments; they
    // sit between the throat and the recurved petals, not over their face.
    const x=Math.sin(a),y=Math.cos(a);
    growth(m,[[x*.034,.037+y*.034,-.310],[x*.054,.037+y*.054,-.366],
      [x*.073,.037+y*.073,-.415]],[.009,.008,.005],'#92d6e4','skin');
    icy(m,x*.073,.037+y*.073,-.415,.021,'#b8f3f2',a);
  }
  budThroat(m,0,.037,-.472,.046,'#8ac7da','#e3ffff','#3a637e',6);
  return [0,.037,-.468];
}
`;

const cashew = String.raw`
function cashewBud(m,p){
  fpsStem(m,p,.085);
  const s=budSection,sun=color('#ffe078'),red=color('#c95628');
  // The peduncle is the juicy cashew apple: a pear shape with a golden
  // neck and shoulders that redden next to the three hard nuts.
  budLoft(m,[s(.168,.033,.035,.020,'#e6b747'),s(.129,.079,.067,.025,'#f5c94d'),
    s(.071,.104,.092,.027,'#eeb344'),s(-.015,.120,.110,.025,'#f5aa35'),
    s(-.103,.136,.115,.024,'#ef9229'),s(-.177,.127,.103,.022,'#db7d27'),
    s(-.232,.095,.079,.023,'#d5732a'),s(-.256,.037,.040,.024,'#c96e29')],
    (a,t,z,paint)=>{
      const cheek=budEase(Math.cos(a+.7+.6*t),-.30,.75)*budBell(t-.65,.36);
      const speck=.5+.5*Math.sin(55*a+240*z)*Math.cos(a*41-z*193);
      paint.lerp(red,.55*cheek).lerp(sun,.28*budEase(Math.cos(a-2),.1,.9)*budBell(t-.35,.39));
      paint.multiplyScalar(.97+.05*speck);
      return {radius:1+.026*Math.cos(3*a+.7*t)+.012*Math.cos(6*a)};
    },72,7);
  // A trio of bent, kidney-shaped cashew shells grow from the apple.
  // The central nut rises and the outer two bow sideways, exposing their
  // lighter shell seams without intersecting the three narrow bore mouths.
  for(const i of [-1,0,1]){
    const x=i*.0861,o=i===0,base=color(o?'#b57f48':'#a56d3e'),seam=color('#eed29c'),shade=color('#74432d');
    budLoft(m,[s(-.171,.027,.033,o?.018:.006,'#b28752',x*.36),
      s(-.220,.050,.056,o?.043:.010,'#c49861',x*.73),
      s(-.272,.054,.061,o?.066:.023,'#b98952',x*(o?1:1.12)),
      s(-.321,.044,.053,o?.068:.027,'#c49a5f',x*(o?1:1.22)),
      s(-.371,.036,.038,.049,'#bc905a',x*1.10),
      s(-.401,.031,.032,.045,'#cba46b',x)],(a,t,z,paint)=>{
        const join=budBell(Math.sin(a-.7*i+.37),.15),shell=budBell(Math.sin(a-.7*i+.58),.115);
        const grain=.5+.5*Math.sin(a*23+z*110)*Math.cos(a*35-z*79);
        paint.lerp(base,.15).lerp(seam,.52*join).lerp(shade,.31*shell+.11*grain);
        return {radius:1+.065*join-.025*shell+.012*grain};
      },48,7,7);
    budThroat(m,x,.045,-.438,.035,'#ae824e','#e1bd81','#63422d',4);
  }
  return [0,.045,-.434];
}
`;

const orchid = String.raw`
function orchidBud(m,p){
  fpsStem(m,{...p,leaf:'#568b6b',light:'#87be91'},.074);
  const s=budSection,purple=color('#84316f'),rose=color('#fa87c7');
  // The swollen floral column shades from burgundy into ivory jade. The
  // orchid's broad paired petals and single labellum form a bilateral crown.
  budLoft(m,[s(.133,.043,.041,.019,'#a64e83'),s(.077,.074,.071,.023,'#c9569e'),
    s(-.004,.091,.086,.025,'#df7cb4'),s(-.124,.075,.072,.036,'#df69aa'),
    s(-.219,.059,.058,.039,'#d3569b'),s(-.302,.050,.046,.04,'#b64d9a'),
    s(-.367,.043,.043,.04,'#529d8a'),s(-.437,.039,.039,.04,'#8cdebc')],
    (a,t,z,paint)=>{
      const stripe=(.5+.5*Math.cos(a*5+.6*t))**5;
      paint.lerp(purple,.24*(1-stripe)*budBell(t-.48,.4)).lerp(rose,.26*stripe*budBell(t-.44,.4));
      return {radius:1+.047*stripe};
    },56,7);
  // Three sepals are narrow and swept back. Two broad ruffled petals sit
  // at the sides, with a distinct, cupped throat lip below their center.
  for(const a of [.04,2.27,4.06]){
    budBlade(m,a,.035,[[.068,.059,.002],[-.031,.089,.032],[-.151,.093,.039],
      [-.270,.112,.027],[-.328,.130,.008],[-.335,.130,.001]],
      {base:'#ce62ab',root:'#9d4988',edge:'#f5addb',vein:'#f5a5d5',back:'#914875',
       texture:'orchid',speckle:'#af4288',cup:.010,thick:.005,relief:.004,ruffle:.30,fixed:true});
  }
  for(const a of [1.05,5.23]){
    budBlade(m,a,.038,[[-.149,.059,.002],[-.219,.082,.035],[-.276,.122,.059],
      [-.328,.159,.073],[-.367,.169,.047],[-.388,.140,.006]],
      {base:'#d951a1',root:'#9e347f',edge:'#fcaddb',vein:'#ffd1dd',back:'#a53682',
       texture:'orchid',speckle:'#a02868',cup:-.028,thick:.006,relief:.003,ruffle:1});
  }
  budBlade(m,PI,.039,[[-.248,.049,.002],[-.312,.060,.027],[-.363,.093,.055],
    [-.406,.120,.062],[-.436,.112,.043],[-.453,.093,.001]],
    {base:'#b950ac',root:'#7e3b83',edge:'#ffadca',vein:'#fff0bd',back:'#7a397a',
     texture:'orchid',speckle:'#852164',cup:-.032,thick:.007,relief:.004,ruffle:1.3});
  // Green-white waxy pollinia emerge from the flanks of the floral column.
  for(const a of [1.73,4.55]){
    budBlade(m,a,.039,[[-.271,.046,.002],[-.326,.051,.013],[-.374,.066,.019],
      [-.408,.074,.016],[-.434,.061,.001]],
      {base:'#75cbb5',root:'#479a8b',edge:'#e0ffcb',vein:'#c5fcd7',back:'#4c9182',
       cup:-.015,thick:.009,relief:.003});
  }
  budThroat(m,0,.040,-.484,.039,'#67b9a4','#dcf7c4','#2b6962',5);
  return [0,.04,-.47];
}
`;

const cacao = String.raw`
function cacaoBud(m,p,rotating){
  fpsStem(m,p,.10);
  const s=budSection,ochre=color('#e4a95c'),umber=color('#603b26');
  // The cacao pod has the characteristic alternating deep furrows and
  // sharply elevated longitudinal ribs of a mature cacao criollo. The
  // rind becomes an ivory cuff at the split where the beans sit.
  budLoft(m,[s(.176,.032,.032,.018,'#9f7142'),s(.132,.086,.082,.021,'#a97843'),
    s(.069,.123,.116,.022,'#c28848'),s(-.004,.136,.123,.024,'#b5783e'),
    s(-.089,.132,.121,.028,'#bb7d44'),s(-.162,.117,.109,.03,'#a46639'),
    s(-.200,.109,.104,.03,'#b88551'),s(-.218,.108,.103,.03,'#cba66c'),
    s(-.224,.099,.093,.03,'#e0c58a')],(a,t,z,paint)=>{
      const w=a+.086*Math.sin(t*PI*2)+.035*Math.sin(t*PI*6);
      const major=(.5+.5*Math.cos(w*5))**2;
      const minor=(.5+.5*Math.cos(w*10-PI))**3;
      const crease=(.5-.5*Math.cos(w*10))**6;
      const grain=.5+.5*Math.sin(a*29+z*128)*Math.sin(a*37-z*162);
      const bark=1-budEase(-z,.202,.224);
      paint.lerp(ochre,(.33*major+.16*minor)*bark).lerp(umber,(.52*crease+.11*grain)*bark);
      return {radius:1+bark*(.13*major+.085*minor-.045*crease+.011*(grain-.5))};
    },100,8,7);
  // Each rotating chamber is modelled as a real cocoa bean with a fine
  // longitudinal cleft and a broad middle. All seven nozzles remain
  // on the rotor, including the leading seed at its center.
  for(let i=0;i<6;i++){
    const a=i*PI/3,x=.08346*Math.sin(a),yy=.078*Math.cos(a);
    const seedLight=color('#d3a173'),seedShade=color('#5f3b28');
    budLoft(rotating,[s(-.190,.024,.026,.03+yy*.84,'#a7855e',x*.84),
      s(-.240,.038,.040,.03+yy*.91,'#b89065',x*.91),
      s(-.304,.043,.039,.03+yy*1.05,'#b28253',x*1.03),
      s(-.369,.037,.033,.03+yy*1.06,'#a97648',x*1.04),
      s(-.421,.029,.029,.03+yy,'#bc9360',x),
      s(-.438,.026,.026,.03+yy,'#d1ae75',x)],(theta,t,z,paint)=>{
        const cleft=budBell(Math.sin(theta-a-.4),.13);
        const lip=budBell(Math.sin(theta-a-.18),.15);
        const fibre=.5+.5*Math.cos((theta-a)*19+.7*Math.sin(z*10));
        paint.lerp(seedShade,.46*cleft+.10*fibre).lerp(seedLight,.35*lip);
        return {radius:1-.072*cleft+.034*lip+.009*fibre};
      },40,6,7);
    budThroat(rotating,x,.03+yy,-.465,.026,'#af875a','#e8ca8c','#563b28',4);
  }
  budLoft(rotating,[s(-.194,.039,.038,.03,'#baa06f'),s(-.272,.046,.044,.03,'#ca9c68'),
    s(-.353,.045,.047,.03,'#b98b5a'),s(-.417,.043,.042,.03,'#cc9f69'),
    s(-.450,.037,.036,.03,'#cea875')],(a,t,z,paint)=>{
      const rib=(.5+.5*Math.cos(a*6))**4;
      paint.multiplyScalar(.92+.12*rib);
      return {radius:1+.06*rib};
    },48,6,7);
  budThroat(rotating,0,.03,-.483,.036,'#bc9466','#f0d49a','#604432',6);
  return [0,.03,-.473];
}
`;

const mint = String.raw`
function mintBud(m,p){
  fpsStem(m,p,.073);
  const s=budSection,pale=color('#bae6ad'),deep=color('#246e56');
  // Mint stems are square rather than rounded. Four soft corners extend
  // through two pairs of opposite leaves and into the flower spike.
  budLoft(m,[s(.151,.050,.047,.018,'#45996b'),s(.098,.081,.075,.021,'#50a979'),
    s(.023,.083,.078,.027,'#4da77d'),s(-.063,.071,.070,.03,'#4a9d73'),
    s(-.153,.064,.061,.032,'#65b388'),s(-.238,.050,.049,.036,'#70bc8d'),
    s(-.328,.042,.045,.037,'#75be95'),s(-.421,.042,.041,.037,'#b0e3b2')],
    (a,t,z,paint)=>{
      const corner=(.5+.5*Math.cos(4*a+PI))**2;
      const fine=(.5+.5*Math.cos(a*16+.5*t))**4;
      paint.lerp(pale,.23*corner+.08*fine).lerp(deep,.26*(1-corner));
      return {radius:1+.075*corner+.015*fine};
    },52,7,1);
  // Opposite decussate pairs. The broad, serrated green leaves point
  // forward and curve around the body, with staggered openings along the top.
  for(const [a,z,r] of [[.82,.112,.153],[3.96,.112,.135],[2.30,-.020,.145],[5.44,-.020,.145]]){
    budBlade(m,a,.028,[[z,.058,.002],[z-.075,.094,.047],[z-.156,.127,.056],
      [z-.222,r,.049],[z-.292,r*.98,.019],[z-.323,r*.89,.001]],
      {base:a<3?'#4ba982':'#71c59a',root:'#378865',edge:'#b2e8b8',vein:'#c1ebae',back:'#266f5c',
       texture:'leaf',cup:.013,thick:.004,relief:.005,ruffle:.62,pivot:'weapon-leaf'});
  }
  for(const [a,z] of [[.58,-.159],[3.72,-.159],[2.15,-.227],[5.29,-.227]]){
    budBlade(m,a,.034,[[z,.045,.002],[z-.035,.066,.029],[z-.081,.088,.038],
      [z-.120,.105,.029],[z-.167,.104,.001]],
      {base:'#75c6a2',root:'#3e9779',edge:'#ddf1bb',vein:'#d7eec1',back:'#4a9277',
       texture:'leaf',cup:.004,thick:.004,relief:.004,ruffle:.32,pivot:'weapon-leaf'});
  }
  // Small mint flowers grow in tight whorls up the spike. Each cream-green
  // corolla has a pair of pale lobes, with mauve pollen just inside.
  for(let row=0;row<2;row++)for(let i=0;i<5;i++){
    const a=(i+.5*row)*2*PI/5,x=Math.sin(a),y=Math.cos(a),z=-.314-.043*row,r=.052-.004*row;
    const style={base:'#c0e7ba',root:'#80b994',edge:'#f0f4d9',vein:'#f1eacb',back:'#83ba9f',
      cup:-.007,thick:.004,relief:.0018,fixed:true};
    budBlade(m,a,.037,[[z+.003,r*.79,.001],[z-.014,r+.006,.013],
      [z-.038,r+.024,.017],[z-.052,r+.025,.002]],style);
    ball(m,x*(r+.014),.037+y*(r+.014),z-.030,.006,.007,.008,'#b5a3c8','skin',quat(),true);
  }
  budThroat(m,0,.037,-.477,.046,'#85bd99','#e2f6c6','#356e58',5);
  return [0,.037,-.48];
}
`;

const onion = String.raw`
function onionBud(m,p){
  fpsStem(m,p,.082);
  const s=budSection,ivory=color('#f6d9ed'),purple=color('#70478a'),pink=color('#e4a5c3');
  // Bulb scales close concentrically around the stem. Deep purple lines
  // between broad fleshy folds and fine translucent streaks catch the light.
  budLoft(m,[s(.178,.029,.030,.014,'#b690c3'),s(.133,.092,.082,.017,'#996eb1'),
    s(.072,.132,.114,.023,'#bb88c8'),s(-.014,.147,.126,.030,'#c298d6'),
    s(-.111,.123,.111,.033,'#ae78ca'),s(-.188,.093,.085,.034,'#a873c7'),
    s(-.252,.060,.056,.036,'#c39ed1'),s(-.302,.044,.041,.038,'#e2c9d9'),
    s(-.337,.039,.038,.038,'#e8dcd6'),s(-.369,.043,.039,.038,'#c6dc9a'),
    s(-.426,.046,.042,.038,'#abc77c')],(a,t,z,paint)=>{
      const w=a+.16*Math.sin(t*4)+.035*Math.cos(t*23),fold=(.5+.5*Math.cos(w*9))**.55;
      const join=(.5-.5*Math.cos(w*9))**10,vein=(.5+.5*Math.cos(w*36+.45))**7;
      const scale=budEase(z,-.331,-.245);
      paint.lerp(purple,(.48*join+.09*(1-fold))*scale)
        .lerp(ivory,(.38*vein+.15*fold)*scale)
        .lerp(pink,.16*budBell(t-.24,.35)*budEase(Math.cos(a+.45),0,.9));
      paint.multiplyScalar(1+.045*Math.sin(a*31+z*25)*scale);
      return {radius:1+scale*(.063*fold-.035*join+.009*vein)};
    },105,7);
  // Papery outer layers peel along a seam, with a curled pale edge. They
  // run parallel with the surface, starting at the shoulder of the bulb.
  for(const [a,w] of [[1.18,.038],[4.60,.036],[2.9,.031]]){
    budBlade(m,a,.025,[[.134,.086,.001],[.073,.123,w*.7],[-.023,.150,w],
      [-.108,.132,w*.77],[-.199,.105,w*.45],[-.245,.077,.001]],
      {base:'#9e68b9',root:'#795493',edge:'#eed3e7',vein:'#f2cee3',back:'#9465a9',
       cup:-.008,thick:.003,relief:.0025,ruffle:.7,fixed:true});
  }
  // Two tender sprouts split out of the bulb's pale neck. Their cut ends
  // pinch into tapered tips, leaving the hollow central one as the bore.
  for(const sign of [-1,1]){
    const x=sign*1;
    budLoft(m,[s(-.206,.028,.029,.046,'#c3cda0',x*.043),s(-.257,.031,.030,.061,'#9cbf71',x*.064),
      s(-.316,.027,.025,.084,'#85b46e',x*.090),s(-.369,.019,.021,.096,'#a9cc86',x*.094),
      s(-.405,.010,.011,.086,'#d1e4a0',x*.075),s(-.414,.001,.001,.079,'#d4e5a0',x*.067)],
      (a,t,z,paint)=>{
        const ribs=(.5+.5*Math.cos(a*8))**4;
        paint.multiplyScalar(.90+.16*ribs);return {radius:1+.055*ribs};
      },36,5,1);
  }
  budThroat(m,0,.038,-.472,.047,'#93b96e','#e1edaf','#53633b',5);
  return [0,.038,-.468];
}
`;
