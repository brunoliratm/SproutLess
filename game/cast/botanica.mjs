/*
 * The PC sculptures use the same source as the web version, then refine the
 * twelve original plant actors before the converter installs their pivots.
 * The weapon builders and later roster keep their original construction.
 */
export function refinePlants(code,patch) {
  const change=(before,after)=>{code=patch(code,before,after);};
  const replaceFunction=(name,next,replacement)=>{
    const start=code.indexOf('function '+name+'('), end=code.indexOf('function '+next+'(',start+1);
    if(start<0||end<0)throw new Error('Missing plant function '+name);
    change(code.slice(start,end),replacement+'\n');
  };

  // The optionally sealed sweep keeps the shape and coordinates of its ends.
  // It is enabled for only the bodies and cashew nuts that showed open ends.
  change("function growth(m,points,radii,c,material='skin',rib=0) {",
    "function growth(m,points,radii,c,material='skin',rib=0,sealed=false) {");
  change(`  const g=new THREE.BufferGeometry();
  g.setAttribute('position',new THREE.Float32BufferAttribute(positions,3));
  g.setAttribute('uv',new THREE.Float32BufferAttribute(uv,2));
  g.setIndex(indices);g.computeVertexNormals();
  m.add(g,c,V(0,0,0),V(1,1,1),quat(),material);g.dispose();
}
function stem`, `  if(sealed){
    for(const end of [0,segments]){
      const center=positions.length/3, first=end*sides;
      positions.push(...line.getPointAt(end/segments).toArray());uv.push(.5,end/segments);
      for(let j=0;j<sides;j++){
        const a=first+j,b=first+(j+1)%sides;
        if(end===0)indices.push(center,b,a);
        else indices.push(center,a,b);
      }
    }
  }
  const g=new THREE.BufferGeometry();
  g.setAttribute('position',new THREE.Float32BufferAttribute(positions,3));
  g.setAttribute('uv',new THREE.Float32BufferAttribute(uv,2));
  g.setIndex(indices);g.computeVertexNormals();
  m.add(g,c,V(0,0,0),V(1,1,1),quat(),material);g.dispose();
}
function stem`);

  replaceFunction('organicFace','stripFruit',String.raw`
// Sample the front of the actual sculpted skin. Vertices already include the
// dimensions and rotations supplied to Model.add, so these queries also work
// for ribbed fruit, curved stems and leaves.
function plantSurface(m,fallback) {
  const geometry=m.batches.skin.at(-1);
  const pos=geometry.attributes.position, index=geometry.index;
  const triangles=[];
  for(let i=0;i<index.count;i+=3){
    const a=index.getX(i),b=index.getX(i+1),c=index.getX(i+2);
    const ax=pos.getX(a),ay=pos.getY(a),az=pos.getZ(a);
    const bx=pos.getX(b),by=pos.getY(b),bz=pos.getZ(b);
    const cx=pos.getX(c),cy=pos.getY(c),cz=pos.getZ(c);
    const det=(by-cy)*(ax-cx)+(cx-bx)*(ay-cy);
    if(Math.abs(det)<.0000001)continue;
    triangles.push([ax,ay,az,bx,by,bz,cx,cy,cz,det]);
  }
  const sampledFront=(x,y)=>{
    let front=-Infinity;
    for(const [ax,ay,az,bx,by,bz,cx,cy,cz,det] of triangles){
      const u=((by-cy)*(x-cx)+(cx-bx)*(y-cy))/det;
      const v=((cy-ay)*(x-cx)+(ax-cx)*(y-cy))/det;
      const w=1-u-v;
      if(u>=-.001&&v>=-.001&&w>=-.001) front=Math.max(front,u*az+v*bz+w*cz);
    }
    return front;
  };
  const fit=(x,y)=>{
    const front=sampledFront(x,y);
    return Number.isFinite(front)?front:fallback;
  };
  fit.contains=(x,y)=>Number.isFinite(sampledFront(x,y));
  return fit;
}
function fruitProfile(m,rows,c,rib=0,pigment=null){
  const positions=[],uv=[],indices=[],sides=24;
  for(let i=0;i<rows.length;i++){
    const [y,x,z,rx,rz]=rows[i];
    for(let j=0;j<sides;j++){
      const a=j/sides*PI*2,r=1+rib*Math.cos(a*5);
      positions.push(x+Math.sin(a)*rx*r,y,z+Math.cos(a)*rz*r);
      uv.push(j/sides,i/(rows.length-1));
      if(i){
        const a=(i-1)*sides+j,b=(i-1)*sides+(j+1)%sides;
        indices.push(a,a+sides,b,b,a+sides,b+sides);
      }
    }
  }
  for(const row of [0,rows.length-1]){
    const [y,x,z]=rows[row],center=positions.length/3,first=row*sides;
    positions.push(x,y,z);uv.push(.5,row/(rows.length-1));
    for(let j=0;j<sides;j++){
      const a=first+j,b=first+(j+1)%sides;
      if(row===0)indices.push(center,a,b);
      else indices.push(center,b,a);
    }
  }
  const geometry=new THREE.BufferGeometry();
  geometry.setAttribute('position',new THREE.Float32BufferAttribute(positions,3));
  geometry.setAttribute('uv',new THREE.Float32BufferAttribute(uv,2));
  geometry.setIndex(indices);geometry.computeVertexNormals();
  m.add(geometry,c,V(0,0,0),V(1,1,1),quat(),'skin');geometry.dispose();
}
function facePath(fit,points,offset=.006){
  return points.map(([x,y])=>[x,y,fit(x,y)+offset]);
}
// A shallow oval surface is built over the sampled rind, with its rim
// tucked back into the skin. This preserves the eye's silhouette even where
// a deep rib or a sloping fruit shoulder crosses it.
function plantEyeDome(m,fit,x,y,rx,ry,paint,angle,base,rise,material='glass',arch=0){
  const sides=24,rings=5,positions=[],uv=[],indices=[];
  const sin=Math.sin(angle),cos=Math.cos(angle);
  const point=(t,a,offset)=>{
    const dx=rx*t*Math.cos(a),dy=ry*t*Math.sin(a)+arch*(1-(dx/rx)**2);
    const px=x+dx*cos-dy*sin,py=y+dx*sin+dy*cos;
    positions.push(px,py,fit(px,py)+offset);
    uv.push(.5+dx/(rx*2),.5+dy/(ry*2));
  };
  point(0,0,base+rise);
  for(let ring=1;ring<=rings+1;ring++){
    const t=Math.min(1,ring/rings);
    const offset=ring===rings+1?-.008:base+rise*Math.sqrt(Math.max(0,1-t*t));
    for(let j=0;j<sides;j++)point(t,j*PI*2/sides,offset);
    const start=1+(ring-1)*sides;
    for(let j=0;j<sides;j++){
      const a=start+j,b=start+(j+1)%sides;
      if(ring===1)indices.push(0,a,b);
      else indices.push(a-sides,a,b,a-sides,b,b-sides);
    }
  }
  const geometry=new THREE.BufferGeometry();
  geometry.setAttribute('position',new THREE.Float32BufferAttribute(positions,3));
  geometry.setAttribute('uv',new THREE.Float32BufferAttribute(uv,2));
  geometry.setIndex(indices);geometry.computeVertexNormals();
  m.add(geometry,paint,V(0,0,0),V(1,1,1),quat(),material);geometry.dispose();
}
// Local tangent-space pivot, keeping animated features next to the
// existing skin even on a sloping cheek, ridged rind or curved peel.
function expressionFeature(m,name,fit,x,y,draw){
  const part=new Model(), z=fit(x,y);
  const e=.018, sx=(fit(x+e,y)-fit(x-e,y))/(2*e), sy=(fit(x,y+e)-fit(x,y-e))/(2*e);
  draw(part);
  const root=part.finish();
  for(const child of root.children)child.geometry.translate(-x,-y,-z);
  root.name='expression-'+name;
  root.position.set(x,y,z);
  root.userData.tip=[THREE.MathUtils.clamp(sx,-2,2),THREE.MathUtils.clamp(sy,-2,2),0];
  m.root.add(root);
}
// Eye height, tilt of each outer corner, and the lifted inner brow.
// The resting gaze is chosen for the character's individual expression.
const eyeProfiles={
  stern:[.78,.16,.03], fiery:[.80,.24,.01], sleepy:[.58,-.04,.02],
  warm:[.96,-.045,.01], calm:[.76,-.095,.035], wary:[.83,-.13,.06],
  curious:[1.02,-.08,.07], stoic:[.74,.12,.025], confident:[.87,.10,.025],
  sad:[.91,-.19,.085], eager:[1.05,.035,.05], watchful:[.90,.09,.055],
  dreamy:[.70,-.09,.02], gruff:[.69,.17,.015], alert:[1.07,.025,.06],
  serene:[.78,-.07,.035], amused:[.86,.025,.04], hungry:[.92,.09,.045]
};
function organicFace(m,p,y,z,spacing=.34,rx=.088,ry=.126,expression='warm',centerX=0,tilt=0,sclera=false,fit=null) {
  const surface=fit||(()=>z);
  const [height,slope,lift]=eyeProfiles[expression]||eyeProfiles.warm;
  for(const sign of [-1,1]){
    const side=sign<0?'left':'right';
    const x=centerX+sign*spacing*.5, yy=y+sign*tilt, angle=sign*slope;
    const eyeR=ry*height*(expression==='amused'||expression==='confident'?1-sign*.065:1);
    expressionFeature(m,'eye-'+side,surface,x,yy,eye=>{
      const eyeBase=sclera?.014:.010,eyeRise=.017;
      // The soft outer eye rim belongs to the skin; its shallow lens and
      // tiny glints follow the same pivot when the lid narrows.
      const rim=color(p.body).lerp(color(p.light),.55);
      plantEyeDome(eye,surface,x,yy,rx*1.10,eyeR*1.10,rim,angle,.003,.007,'skin');
      if(sclera)plantEyeDome(eye,surface,x,yy,rx*1.05,eyeR*1.00,'#f5e6bb',angle,.006,.010,'skin');
      const px=x-sign*(sclera?.009:0);
      plantEyeDome(eye,surface,px,yy,rx*(sclera?.75:.97),eyeR*(sclera?.83:.96),p.eye,angle,eyeBase,eyeRise);
      for(const [dx,dy,r,h,paint] of [[-.27,.32,.21,.20,'#fff4da'],[.24,-.23,.085,.09,'#aad2bd']]){
        plantEyeDome(eye,surface,px+rx*dx,yy+eyeR*dy,rx*r,eyeR*h,paint,angle,eyeBase+eyeRise*.85,.005);
      }
    });
    let bx=x-sign*rx*.05, by=yy+eyeR*1.07+ry*lift*.8, browRx=rx*.78;
    // The old pineapple scales hid the outer half of the brows. Keep
    // the same short arc clear of the new rind as the expression moves.
    if(expression==='stern'){
      bx-=sign*rx*.34;
      browRx=rx*.41;
    }
    // Leave room for the arch to move over a small raised flower centre
    // or a tapering fruit shoulder. A fallback Z outside the silhouette
    // is useful for other decorative geometry but cannot support a brow.
    if(surface.contains){
      for(let i=0;i<4;i++){
        const inside=[-1,0,1].every(u=>[-1,1].every(v=>
          surface.contains(bx+u*browRx*1.12,by+v*(.016+browRx*.23))));
        if(inside)break;
        bx-=sign*rx*.10;by-=ry*.055;browRx*=.82;
      }
    }
    const bold=['stern','fiery','gruff','confident','stoic'].includes(expression);
    const brow=color(p.body).lerp(color(p.eye),bold ? .83 : .68);
    expressionFeature(m,'brow-'+side,surface,bx,by,b=>{
      plantEyeDome(b,surface,bx,by,browRx,Math.min(.022,ry*(bold ? .205 : .152)),
        brow,sign*(slope+.05),.003,.006,'skin',browRx*(bold ? .09 : .18));
    });
  }
}
// Both corners share the same center line and tangent. Their outer ends
// can lift or drop without sliding the opening away from the rind.
const mouthProfiles={
  stern:[.84,.14,-.10,.015], firm:[.92,.13,0,0],
  frown:[.86,.13,-.12,.025], thoughtful:[.65,.15,-.035,.07],
  calm:[.83,.10,.015,0], smile:[.79,.13,.12,.025],
  slant:[.80,.13,.012,.10], parted:[.53,.26,.015,0],
  round:[.40,.35,0,0], purse:[.63,.15,.025,-.06],
  gruff:[.94,.16,-.045,-.04]
};
function mouth(m,p,x,y,z,width=.12,shape='firm',fit=null) {
  const surface=fit||(()=>z);
  const [w,h,curve,slant]=mouthProfiles[shape]||mouthProfiles.firm;
  for(const sign of [-1,1]) expressionFeature(m,sign<0?'mouth-left':'mouth-right',surface,x,y,part=>{
    const sides=14,rings=5,positions=[],uv=[],indices=[];
    const point=(r,a)=>{
      const u=Math.abs(Math.cos(a))<1e-6?0:r*Math.cos(a),v=r*Math.sin(a);
      const px=x+width*w*u,py=y+width*(v*h+curve*u*u+slant*u);
      const depth=.002+.007*Math.sqrt(Math.max(0,1-r*r));
      positions.push(px,py,surface(px,py)+depth);
      uv.push(.5+u*.5,.5+v*.5);
    };
    point(0,0);
    for(let i=1;i<=rings+1;i++){
      for(let j=0;j<=sides;j++){
        point(Math.min(1,i/rings),PI*(j/sides-sign*.5));
        if(i===rings+1)positions[positions.length-1]-=.008;
      }
      const start=1+(i-1)*(sides+1);
      for(let j=0;j<sides;j++){
        const a=start+j,b=a+1;
        if(i===1)indices.push(0,a,b);
        else indices.push(a-sides-1,a,b,a-sides-1,b,b-sides-1);
      }
    }
    const g=new THREE.BufferGeometry();
    g.setAttribute('position',new THREE.Float32BufferAttribute(positions,3));
    g.setAttribute('uv',new THREE.Float32BufferAttribute(uv,2));
    g.setIndex(indices);g.computeVertexNormals();
    part.add(g,p.eye,V(0,0,0),V(1,1,1),quat(),'skin');
    g.dispose();
  });
}
`);

  replaceFunction('pineappleScales','pineapple',String.raw`
function pineappleScales(m,cx,cy,cz,sx,sy,sz,skipFace=false,rows=8,count=14){
  ball(m,cx,cy,cz,sx,sy,sz,'#e7a137','skin');
  const fit=skipFace?plantSurface(m,cz+sz):null;
  const rind=pineappleScutes(sx,sy,sz,rows,count,skipFace);
  m.add(rind,'#ffffff',V(cx,cy,cz),V(1,1,1),quat(),'skin');
  rind.dispose();
  return fit;
}`);
  change("  pineappleScales(m,0,1.13,0,.48,.61,.40,true);",
    "  const fit=pineappleScales(m,0,1.13,0,.48,.61,.40,true);");
  change(`  organicFace(m,{...p,eye:'#432c20'},1.30,.411,.35,.121,.133,'fierce',0,0,true);
  const grin=new THREE.Shape();
  grin.moveTo(-.15,.025);grin.quadraticCurveTo(0,-.032,.15,.036);
  grin.quadraticCurveTo(.09,-.112,0,-.106);grin.quadraticCurveTo(-.10,-.10,-.15,.025);
  const grinGeo=new THREE.ShapeGeometry(grin,16);
  m.add(grinGeo,'#543a28',V(0,1.10,.434),V(1,1,1),quat(),'skin');grinGeo.dispose();
  pipe(m,[[-.105,1.108,.442],[-.044,1.091,.45],[.037,1.093,.45],[.10,1.12,.442]],.017,'#fff2cb','skin');
  ball(m,.014,1.028,.443,.052,.017,.009,'#e58b49','skin');`,
    `  organicFace(m,{...p,eye:'#432c20'},1.30,.411,.35,.111,.121,'stern',0,0,true,fit);
  mouth(m,{...p,eye:'#543a28'},0,1.10,.434,.142,'gruff',fit);`);
  change("  for(const side of [-1,1]) foliage(m,p,[side*.045,1.40,.446],[side*.30,1.52,.375],.050,.11,p.dark);","");

  // Preserve the mouth and eye seats on the smooth upper cheek. Farther down,
  // the five chambers twist into the same amber points as the held pepper.
  change(`  growth(m,[[.22,1.69,0],[.20,1.44,.04],[.22,1.08,.10],[.40,.80,.22],[.68,.75,.30],[.73,1.00,.31]],
    [.14,.325,.28,.18,.09,.006],p.body,'skin',.035);
  ball(m,.20,1.44,.02,.32,.32,.26,p.body,'skin');
  organicFace(m,p,1.45,.356,.278,.088,.113,'fierce',.20,.014);
  mouth(m,p,.205,1.25,.402,.102,'fierce');`,
    `  growth(m,[[.22,1.73,-.005],[.20,1.51,.035],[.21,1.23,.065],[.36,.88,.18],[.63,.78,.285],[.75,1.03,.32]],
    [.045,.285,.295,.19,.105,.008],p.body,'skin',.025,true);
  const rind=m.batches.skin.at(-1), {position,uv,color:paint}=rind.attributes;
  const scar=color('#80122a'),flame=color('#ffab34');
  // The first U step is one sector of the sweep. The two cap centres
  // have no neighbours on a ring, so keep them at the authored sockets.
  const sides=Math.round(1/uv.getX(1));
  for(let first=0;first<position.count-2;first+=sides){
    const t=uv.getY(first),center=V(0,0,0);
    for(let j=0;j<sides;j++)center.addScaledVector(V().fromBufferAttribute(position,first+j),1/sides);
    for(let j=0;j<sides;j++){
      const i=first+j,a=j*2*PI/sides+.33*Math.sin(2*PI*t);
      const crease=(.5+.5*Math.cos(5*a))**4;
      const strength=THREE.MathUtils.smoothstep(t,.50,.68);
      const point=V().fromBufferAttribute(position,i).lerp(center,.065*strength*crease);
      position.setXYZ(i,...point.toArray());
      const tongue=THREE.MathUtils.smoothstep(t,.49+.11*Math.sin(2*a),.83);
      const dye=color(p.body).lerp(scar,.47*crease*(.14+.86*strength))
        .lerp(flame,.82*tongue*(1-.74*crease));
      paint.setXYZ(i,dye.r,dye.g,dye.b);
    }
  }
  rind.computeVertexNormals();
  const fit=plantSurface(m,.30);
  organicFace(m,p,1.41,.356,.247,.083,.109,'fiery',.20,.010,false,fit);
  mouth(m,p,.205,1.235,.402,.102,'stern',fit);
  growth(m,[[.23,1.83,-.04],[.224,1.78,-.018],[.22,1.69,-.005]],
    [.035,.041,.055],'#477f44','skin',.025,true);`);

  // Anchor the upper pepper leaf at its node even when the stem bends.
  change("foliage(b,p,[-.22,1.49,-.1],[.00,2.05,-.02]",
    "foliage(b,p,[-.29,1.45,-.138],[.00,2.05,-.02]");

  // Capture the actual internode before the node rings are added. A face
  // projected on a separate round cheek would stick out in profile.
  change('const n=Math.round(height/.31), base=.17;', 'const n=Math.round(height/.31), base=.17; let faceSurface;');
  change("rod(m,a,b,r*(1-t*.25),i%2===0?p.body:'#a7cc60','skin',r*(1-u*.25));",
    `rod(m,a,b,r*(1-t*.25),i%2===0?p.body:'#a7cc60','skin',r*(1-u*.25));
      // Longitudinal bundles run through each section, ending at the
      // darker growth scar behind the pale node.
      const {uv,color:paint}=m.batches.skin.at(-1).attributes;
      const wax=color('#dfeb93'),shade=color('#456432');
      for(let j=0;j<paint.count;j++){
        const a=uv.getX(j)*2*PI,top=uv.getY(j);
        const fibre=(.5+.5*Math.cos(7*a+.28*Math.cos(y0*15)))**4;
        const dye=new THREE.Color().fromBufferAttribute(paint,j);
        dye.lerp(wax,.26*fibre).lerp(shade,.18*(1-fibre)+.26*(1-top));
        paint.setXYZ(j,dye.r,dye.g,dye.b);
      }
      if(main && y0<=height-.43 && y1>height-.43) faceSurface=plantSurface(m,z+r*.8);`);
  change(`      ball(m,xx,yy,z+r*.27,r*.97,.22,r*.81,p.body,'skin');
      organicFace(m,p,yy+.04,z+r*.96,.23,.065,.09,'sleepy',xx);
      mouth(m,p,xx,yy-.117,z+r*.985,.066);`,
    `      organicFace(m,p,yy+.017,z+r*.80,.146,.046,.077,'sleepy',xx,0,false,faceSurface);
      mouth(m,p,xx,yy-.070,z+r*.80,.048,'thoughtful',faceSurface);`);
  change("ball(m,...a,r*(1-t*.25)*1.12,.034,r*(1-t*.25)*1.12,p.dark,'skin');\n      ball(m,...a,r*(1-t*.25)*1.15,.017,r*(1-t*.25)*1.15,p.light,'skin');",
    "ball(m,...a,r*(1-t*.25)*1.075,.027,r*(1-t*.25)*1.075,p.dark,'skin');\n      ball(m,...a,r*(1-t*.25)*1.095,.012,r*(1-t*.25)*1.095,p.light,'skin');");

  // Angle the end cap with the last internode. A level cap cuts through
  // the outer wall where a young stalk leans away from the centre.
  change("ball(m,x+bend,height,z,r*.77,.04,r*.77,p.dark,'skin');",
    `const tip=quat(0,0,-Math.atan2(bend*(2-1/n),height-base));
    ball(m,x+bend,height,z,r*.764,.030,r*.764,p.dark,'skin',tip);`);

  // The dark bore sits behind the lip and overlaps the tube's wall.
  change("ball(m,.51,.81,.479,.077,.077,.014,p.dark,'skin');",
    "ball(m,.51,.81,.443,.102,.102,.023,p.dark,'skin');");

  // Watermelon: preserve the rind pattern and integrate the cheek marks.
  change(`  organicFace(m,p,.97,.525,.41,.113,.122,'warm');
  mouth(m,p,0,.774,.557,.16,'smile');
  for(const s of [-1,1]) ball(m,s*.34,.88,.508,.055,.029,.016,'#e6a16a','skin');`,
    `  const fit=plantSurface(m,.52);
  organicFace(m,p,.97,.525,.41,.113,.122,'warm',0,0,false,fit);
  mouth(m,p,0,.774,.557,.145,'smile',fit);
  for(const s of [-1,1]) ball(m,s*.34,.88,fit(s*.34,.88)+.003,.055,.029,.013,'#e6a16a','skin',quat(0,s*.34));`);
  change("  stripFruit(m,.63,.48,.34,.26,.25,.24,'#87ba5b','#3c8a54',6,.01);",
    "  growth(m,[[.27,.318,.07],[.48,.30,.18],[.60,.43,.30]],[.085,.067,.075],p.leaf,'skin',.04,true);\n  stripFruit(m,.63,.48,.34,.26,.25,.24,'#87ba5b','#3c8a54',6,.01);");

  // Tip, raised midrib and freckles must share a blade when it bends.
  change("      leaf(b,[x*.13,cy+y*.13,-.05],[x*.67,cy+y*.67,.02],",
    "      anchored(b,'wind-leaf',[x*.13,cy+y*.13,-.05],[x*.67,cy+y*.67,.02],b=>{\n      leaf(b,[x*.13,cy+y*.13,-.05],[x*.67,cy+y*.67,.02],");
  change("icy(b,x*.55,cy+y*.55,.027,.039,'#d9f9ff',a);",`const petalFit=plantSurface(b,.015);
      icy(b,x*.55,cy+y*.55,-.025,.039,'#d9f9ff',a);`);
  change("      for(let j=0;j<3;j++){\n        const t=.21+j*.07; ball(b,x*t+.032*Math.cos(a),cy+y*t-.03*Math.sin(a),.09,.013,.013,.012,'#779ec0','skin');\n      }",
    `      // The secondary petal's curved surface determines the freckles' Z.
      for(let j=0;j<3;j++){
        const t=.23+j*.064,px=x*t+.018*Math.cos(a),py=cy+y*t-.018*Math.sin(a);
        ball(b,px,py,petalFit(px,py)-.003,.013,.013,.012,'#779ec0','skin');
      }
      });`);
  change(`  organicFace(m,p,1.48,.344,.243,.07,.11,'sleepy');
  mouth(m,p,0,1.28,.34,.07);`,
    `  const fit=plantSurface(m,.344);
  organicFace(m,p,1.47,.344,.222,.07,.107,'calm',0,0,false,fit);
  mouth(m,p,0,1.28,.34,.07,'calm',fit);`);

  // Cashew: a rounded, closed bell-like cashew apple and a continuous nut.
  change(`  growth(m,[[.20,1.76,-.01],[.24,1.61,.035],[.25,1.30,.065],[.22,.98,.085],[.17,.89,.06]],
    [.07,.21,.34,.39,.12],p.body,'skin',.035);
  organicFace(m,p,1.36,.38,.28,.091,.108,'warm',.23);
  mouth(m,p,.23,1.16,.445,.100,'smile');
  growth(m,[[.18,.88,.054],[.30,.78,.12],[.39,.58,.13],[.26,.44,.17],[.08,.50,.18],[.03,.64,.18]],
    [.10,.137,.15,.137,.097,.035],'#a87545','skin',.04);
  pipe(m,[[.23,.81,.151],[.34,.66,.24],[.27,.52,.28],[.14,.55,.28]],.035,'#d7a75d','skin');`,
    `  fruitProfile(m,[
    [1.79,.20,-.012,.045,.043],[1.74,.21,.003,.091,.089],
    [1.65,.224,.025,.16,.148],[1.53,.239,.048,.23,.205],
    [1.38,.249,.066,.304,.268],[1.23,.247,.079,.362,.305],
    [1.10,.236,.083,.385,.329],[1.00,.219,.079,.344,.285],
    [.936,.192,.069,.25,.220],[.897,.179,.06,.154,.145],
    [.865,.178,.056,.096,.094]],p.body,.020,(a,t)=>{
      const shoulder=Math.sin(PI*t);
      const blush=(.5+.5*Math.cos(5*a+.25*t))**2*shoulder;
      return color(p.body).lerp(color('#fdec7a'),.31*(1-t)+.12*blush)
        .lerp(color('#c62e21'),.53*t**3+.21*shoulder*(1-blush));
    });
  const fit=plantSurface(m,.38);
  organicFace(m,p,1.36,.38,.28,.091,.108,'wary',.23,.007,false,fit);
  mouth(m,p,.23,1.16,.445,.100,'slant',fit);
  growth(m,[[.18,.90,.054],[.29,.79,.097],[.36,.65,.12],[.29,.49,.16],[.12,.50,.17],[.065,.600,.17],[.058,.625,.17]],
    [.113,.137,.155,.141,.107,.055,.009],'#a87545','skin',.025,true);
  pipe(m,[[.24,.81,.177],[.33,.68,.239],[.28,.55,.268],[.16,.55,.26]],.022,'#d7a75d','skin');`);
  change("[.059,.075,.06,.013],'#8f6948','skin');","[.059,.075,.06,.013],'#8f6948','skin',.025,true);");

  // Give each flower a fluted calyx behind the existing facial disc.
  change("ball(m,0,cy,.07,.29,.27,.235,'#70b6da','skin');",
    "flowerCentre(m,0,cy,.07,.29,.27,.235,'#70b6da','#c2f8fb','#38508a',6);");
  change("ball(m,0,cy,.216,.244,.225,.133,'#8ed1e9','skin');",
    "flowerCentre(m,0,cy,.216,.244,.225,.133,'#8ed1e9','#d7fafa','#5788c9',6);");
  change("ball(m,0,c,.09,.31,.26,.25,'#b84a99','skin');",
    "flowerCentre(m,0,c,.09,.31,.26,.25,'#b84a99','#ffbcdf','#702062',5);");
  change("ball(m,0,c,.225,.25,.215,.139,'#f291c6','skin');",
    "flowerCentre(m,0,c,.225,.25,.215,.139,'#f291c6','#ffd7d8','#bb4389',5);");

  // Orchid: its lip is attached to the flower centre, rather than hanging.
  change("leaf(b,[0,c-.10,.07],[.02,c-.59,.29],.27,'#e975bd',.20,.32,[0,0,1],'skin',true,.16);",
    "leaf(b,[0,c-.10,.19],[.02,c-.57,.29],.248,'#e975bd',.09,.27,[0,0,1],'skin',true,.10);");
  change(`  organicFace(m,p,c+.035,.357,.242,.083,.088,'warm');
  mouth(m,p,0,c-.115,.36,.075,'open');`,
    `  const fit=plantSurface(m,.357);
  organicFace(m,p,c+.025,.357,.221,.079,.088,'curious',0,0,false,fit);
  mouth(m,p,0,c-.115,.36,.075,'parted',fit);`);

  // Match the number of meridians to each rind. Even spacing keeps
  // fine longitudinal folds from breaking into steps on the far cheek.
  replaceFunction('stripFruit','seed',String.raw`
function stripFruit(m,x,y,z,sx,sy,sz,c1,c2,ribs=10,ripple=.01,smoothFace=false) {
  const bulb=m.plantId==='cebola',pod=m.plantId==='cacau';
  const g=new THREE.SphereGeometry(1,ribs*(sx>.4?8:6),sx>.4?32:20);
  const a=g.attributes.position,colors=[];
  const light=color(c1),dark=color(c2);
  for(let i=0;i<a.count;i++){
    const vx=a.getX(i),vy=a.getY(i),vz=a.getZ(i),theta=Math.atan2(vx,vz);
    const equator=1-vy*vy;
    const faceBlend=smoothFace?
      (1-THREE.MathUtils.smoothstep(Math.abs(theta),.56,.96))*
      (1-THREE.MathUtils.smoothstep(Math.abs(vy-.20),.31,.55)):0;
    const relief=equator*(1-.94*faceBlend);
    const pigment=light.clone();
    let groove;
    if(bulb){
      // Translucent shoulder and narrow, slightly twisted papery folds.
      const phase=ribs*(theta-.12*vy-.03*Math.sin(4*vy));
      const seam=(.5-.5*Math.cos(phase))**4;
      groove=.32-1.45*seam;
      pigment.lerp(dark,.16+.78*seam*equator)
        .lerp(color('#643383'),.43*seam*equator+.24*(1-vy)**2*.25)
        .lerp(color('#efd4fa'),.28*Math.max(0,vy)+.16*equator*(.5+.5*Math.sin(phase))**5);
    }else if(pod){
      // Main seams alternate with the smaller shoulders of the pod.
      const phase=theta*ribs+.46*Math.sin(4*vy);
      groove=Math.cos(phase);
      const seam=(.5-.5*groove)**4, shoulder=(.5+.5*groove)**3;
      pigment.lerp(dark,.48-.33*groove)
        .lerp(color('#f5b86b'),(.31*shoulder+.09*Math.cos(.5*phase)**2)*relief)
        .lerp(color('#532725'),.76*seam*relief);
    }else{
      // The broad stripe and its lighter flanks converge at both poles.
      const phase=theta*ribs+.94*Math.sin(5*vy)+.22*Math.sin(11*vy+theta*3);
      groove=Math.cos(phase);
      const stripe=THREE.MathUtils.smoothstep(groove,-.03,.49);
      const lip=Math.exp(-((groove/.43)**2));
      pigment.lerp(dark,.93*stripe).lerp(color('#b9da68'),.24*lip*equator)
        .multiplyScalar(.92+.10*vy+.065*Math.sin(phase*2+.33*vy)*equator);
    }
    colors.push(pigment.r,pigment.g,pigment.b);
    const scale=1+ripple*groove*relief;
    a.setXYZ(i,vx*scale,vy,vz*scale);
  }
  g.setAttribute('color',new THREE.Float32BufferAttribute(colors,3));rindNormals(g);
  m.add(g,'#ffffff',V(x,y,z),V(sx,sy,sz),quat(),'skin');g.dispose();
}
`);
  change("stripFruit(m,-.025,1.02,.08,.51,.75,.38,'#aa6941','#78452f',10,.10);",
    "stripFruit(m,-.025,1.02,.08,.51,.75,.38,'#aa6941','#78452f',10,.10,true);");
  // Cocoa: a broad, finely ribbed pod with features seated at the furrows.
  change(`  organicFace(m,p,1.20,.467,.37,.100,.108,'fierce',-.025);
  mouth(m,p,-.025,.99,.467,.126,'fierce');`,
    `  const fit=plantSurface(m,.44);
  organicFace(m,p,1.20,.467,.37,.100,.108,'stoic',-.025,0,false,fit);
  mouth(m,p,-.025,.99,.467,.126,'firm',fit);`);

  // Mint petioles are seated individually on the square stems. The leaves
  // occupy free space beyond the stalk cluster, with their own flexible midribs.
  replaceFunction('mint','pitaya',String.raw`
function mint(m,p) {
  roots(m,p,.48,.40,8);
  function stalk(points,radii,c=p.leaf) {
    growth(m,points,radii,c,'skin',.055,true);
  }
  function blade(a,b,width,paint,normal,kind,curve=.14){
    anchored(m,kind,a,b,part=>leaf(part,a,b,width,paint,curve,.25,normal,'skin',true,.30));
  }
  // Long basal petioles meet the root crown inside the six main shoots.
  // Keep the blades outside the shoots even when their free tips lift.
  for(let i=0;i<8;i++){
    const a=(i+.5)*PI/4, x=Math.sin(a),z=Math.cos(a);
    const at=(r,y)=>[x*r,y,z*r];
    const root=at(.295,.265+(i%2)*.022);
    stalk([at(.075,.16),at(.185,.225),root],[.034,.021,.013]);
    blade(root,at(.81+(i%3)*.045,.21+(i%3)*.027),.186+(i%2)*.014,
      [p.leaf,p.light,'#75c99c'][i%3],[0,1,0],'mint-floor-leaf',.125);
  }
  // Curved, staggered shoots end in a continuous taper to the petiole.
  // The wide upper blades surround the cheeks, leaving the eyes exposed.
  for(let i=0;i<6;i++){
    const a=[36,95,147,213,265,324][i]*PI/180;
    const x=Math.sin(a), z=Math.cos(a), front=z>.5;
    const at=(r,y)=>[x*r,y,z*r];
    const h=[.91,1.05,1.17,1.13,1.01,.89][i];
    const lowerJoint=at(.175,.45);
    const high=at(front?.455:.425,h);
    stalk([at(.093,.175),at(.133,.34),lowerJoint,at(.234,h-.24),at(.32,h-.09),high],
      [.062,.053,.043,.034,.023,.012]);
    const low=at(front?.565:.435,front?.48:.49+(i%2)*.033);
    stalk([lowerJoint,at(.25,.47),at(front?.42:.345,.49),low],[.034,.027,.019,.013]);
    blade(low,at(front?.78:.80,.87+(i%2)*.055),.161,i%2?'#7ed7a5':'#3aa782',
      [x*.17,.53,.75+z*.18],'mint-leaf',.13);
    blade(high,at(front?.69:.76,h+(front?.38:.53)),.182,i%2?'#b5f3b7':'#70cba1',
      z<-.5?[x*.90,.55,z*.90]:[x*.75,.65,z*.75+.45],'mint-leaf',.14);
  }
  // The face is a single central leaf with a vascular split above and below
  // the features. Its petiole terminates at the centre of the lower cap.
  stalk([[0,.165,-.025],[.014,.45,-.018],[.012,.71,.013],[0,.958,.115]],
    [.082,.069,.046,.027]);
  leaf(m,[0,.91,.08],[.00,2.02,.08],.36,'#7bd9ad',.17,.32,[0,0,1],'skin',false,.24,true);
  const fit=plantSurface(m,.34);
  organicFace(m,p,1.47,.365,.228,.078,.089,'alert',0,0,false,fit);
  mouth(m,p,0,1.28,.377,.076,'purse',fit);
  // Fork below the front pair of leaves. The buds curve up through the
  // gap between the blades and open just beyond their moving tips.
  for(const s of [-1,1]){
    const tip=[s*.160,.727,.678];
    stalk([[s*.103,.45,.142],[s*.094,.51,.256],[s*.10,.56,.443],
      [s*.12,.647,.578],tip],[.042,.037,.03,.027,.032]);
    icy(m,...tip,.068,'#b7f0ba',s*.45);
  }
}
`);

  // The bracts of dragon fruit follow the rising and falling shoulder of the
  // pink fruit. The outward curl remains on the visible side of the rind.
  change(`  ball(m,0,1.07,.03,.48,.63,.40,p.body,'skin');
  for(let row=0;row<5;row++){
    for(let i=0;i<9;i++){
      const a=(i+.5*(row%2))/9*2*PI, y=.65+row*.18,r=Math.sqrt(Math.max(.14,1-Math.pow((y-1.07)/.67,2)));
      if(Math.cos(a)>.73&&row>=1&&row<=4) continue;
      const x=Math.sin(a),z=Math.cos(a);
      leaf(m,[x*.40*r,y,.03+z*.34*r],[x*.49*r,y+.33,.03+z*.43*r],.106,row%2?'#4ca45c':'#82bd58',.13,.32,[x,0,z],'skin',true);
    }
  }
  organicFace(m,p,1.26,.432,.34,.094,.106,'fierce');
  mouth(m,p,0,1.062,.454,.105,'smile');`,
    `  growth(m,[[0,.086,0],[-.024,.26,.015],[.015,.44,.012],[0,.59,.03]],
    [.136,.115,.146,.16],p.leaf,'skin',.08,true);
  botanicalBerry(m,0,1.07,.03,.48,.63,.40,p.body,'#ff8fbc','#8c1550',.011);
  const fit=plantSurface(m,.405);
  const radius=y=>Math.sqrt(Math.max(.025,1-((y-1.07)/.63)**2));
  for(let row=0;row<5;row++){
    for(let i=0;i<9;i++){
      const a=(i+.5*(row%2))/9*2*PI,y=.60+row*.188,endY=Math.min(1.66,y+.288);
      if(Math.cos(a)>.73&&row>=1&&row<=4)continue;
      const x=Math.sin(a),z=Math.cos(a),r=radius(y),tip=radius(endY);
      leaf(m,[x*.47*r,y,.03+z*.39*r],
        [x*(.48*tip+.085),endY,.03+z*(.40*tip+.075)],
        .092,row%2?'#4ca45c':'#82bd58',.10,.29,[x,0,z],'skin',true);
    }
  }
  organicFace(m,p,1.26,.432,.34,.094,.106,'confident',0,0,false,fit);
  mouth(m,p,0,1.062,.454,.105,'slant',fit);`);

  // Mirror the paired pulp blades on the cactus, pivoting at the stem
  // rather than on the loose scales of the fruit.
  change(`    leaf(m,[s*.36,.32,.11],[s*.72,.55,.48],.13,'#65a65b',.13,.38,[0,1,0]);
    leaf(m,[s*.64,.43,.35],[s*.75,.51,.64],.07,'#d5e992',.09,.4,[0,1,0]);`,
    `    const shoulder=[s*.292,.79,.135],wrist=[s*.624,.775,.496];
    anchored(m,s<0?'claw-a':'claw-b',shoulder,[s*.634,1.018,.899],b=>{
      growth(b,[shoulder,[s*.49,.696,.197],[s*.582,.675,.317],wrist],
        [.078,.067,.058,.065],'#407854','skin',.12,true);
      growth(b,[wrist,[s*.64,.819,.562],[s*.646,.875,.623],[s*.645,.903,.665]],
        [.054,.121,.118,.069],'#d93586','skin',.09,true);
      for(const a of [-1,1]){
        leaf(b,wrist,[s*.643+a*.115,.855,.606],.055,'#91bf4c',.05,.18,[a,0,-.6],'skin',true);
        const blade=[[s*.643+a*.041,.868,.607],[s*.651+a*.064,.923,.699],
          [s*.646+a*.082,.977,.794],[s*.62+a*.098,1.049,.895]];
        growth(b,blade,[.041,.056,.036,.001],'#cd3b78','skin',.018,true);
        growth(b,blade.map(([x,y,z],i)=>[x,y+.017*(1-i*.21),z+.011]),
          [.026,.048,.032,.001],'#ffe7d8','skin',0,true);
        for(let i=0;i<3;i++){
          const t=i/3;
          ball(b,s*.65+a*(.066+t*.019),.982+.036*t,.69+.114*t,.009,.008,.013,'#50283b','skin');
        }
      }
    });`);

  // Onion: retain the ribbed skin without a separate cap across its shoulders.
  change("  ball(m,0,1.09,-.005,.36,.30,.30,p.body,'skin');",
    "  const fit=plantSurface(m,.42);");
  change(`  organicFace(m,p,.91,.421,.326,.09,.125,'sleepy');
  mouth(m,p,0,.685,.447,.103,'open');`,
    `  organicFace(m,p,.91,.421,.326,.09,.125,'sad',0,0,false,fit);
  mouth(m,p,0,.685,.447,.103,'frown',fit);`);

  // A shared kernel with broad shoulders, a pale crown and a narrow,
  // amber germ. Keep the existing low-detail mesh budget for the whole ear.
  change('  for(let row=0;row<10;row++){',`  const kernel=lowSphereGeometry.clone();
  const pos=kernel.attributes.position,dyes=[];
  for(let i=0;i<pos.count;i++){
    const x=pos.getX(i),y=pos.getY(i),z=pos.getZ(i);
    const shoulder=1+.09*z+.065*(1-x*x);
    pos.setXYZ(i,x*shoulder,y*(1+.14*z),z*(1+.10*(1-z*z)));
    const germ=Math.exp(-12*x*x-7*(y+.55)**2)*Math.max(0,z);
    const dye=color('#ffffff').lerp(color('#bc5412'),.38*(1-z)+.44*germ)
      .multiplyScalar(1+.20*y);
    dyes.push(...dye.toArray());
  }
  kernel.setAttribute('color',new THREE.Float32BufferAttribute(dyes,3));
  kernel.computeVertexNormals();
  for(let row=0;row<10;row++){`);
  change(`      ball(m,xx,1.16+.68*yy,z,.087*r+.014,.072,.065,
        ['#f7da62','#f6c94e','#ebb93e'][(i+row)%3],'skin',quat(0,a,0),true);`,
    `      // Leave the outer corners of the moving eyebrows uncovered.
      const temple=row===7&&Math.cos(a)>.6;
      const offset=temple?Math.sign(Math.sin(a))*.035:0;
      m.add(kernel,['#f7da62','#f6c94e','#ebb93e'][(i+row)%3],
        V(xx+offset,1.16+.68*yy,z-Math.abs(offset)),V((.087*r+.014)*(temple?.77:1),.072,.065),quat(0,a,0),'skin');`);

  // The ear and its husks turn together. Leave the stalk and the low rosette
  // planted when the player lowers the cob into a firing position.
  change("  ball(m,.045,1.16,0,.35,.66,.30,'#dda03a','skin',quat(0,0,-.08));",
    "  const ear=new Model(); ear.root.name='corn-head'; m.root.add(ear.root);\n  { const m=ear;\n  ball(m,.045,1.16,0,.35,.66,.30,'#dda03a','skin',quat(0,0,-.08));");
  // Corn: the face is an exposed patch of the cob with contiguous kernels.
  change("popcorn(m,.06,1.92,0,.102);","popcorn(m,.09,1.835,0,.102);\n  kernel.dispose(); } ear.finish();");
  change("  ball(m,.045,1.16,0,.35,.66,.30,'#dda03a','skin',quat(0,0,-.08));",
    "  ball(m,.045,1.16,0,.35,.66,.30,'#dda03a','skin',quat(0,0,-.08));\n  const fit=plantSurface(m,.31);");
  change("if(Math.cos(a)>.86&&row>=5&&row<=7)continue;",
    "if(Math.cos(a)>.76&&row>=4&&row<=7)continue;");
  change(`  organicFace(m,p,1.37,.332,.255,.068,.091,'warm',.055);
  mouth(m,p,.055,1.16,.366,.065,'smile');`,
    `  organicFace(m,p,1.37,.332,.255,.068,.091,'eager',.055,0,false,fit);
  mouth(m,p,.055,1.16,.366,.065,'parted',fit);`);
  change(`  flutter(m,[0,.57,0],b=>{
    for(let i=0;i<5;i++){
      const a=(i/5)*2*PI+.5,x=Math.sin(a),z=Math.cos(a);
      foliage(b,p,[x*.12,.54,z*.09],[x*.45,Math.cos(a)>.55?.91:1.57,z*.33],.173,.05,i%2?p.light:p.leaf,[x,.1,z]);
      leaf(b,[x*.14,.56,z*.11],[x*.63,.95,z*.43],.10,p.leaf,.12,.29,[0,1,0]);
    }
  },.06,1.25);
`,`  flutter(m,[0,.425,0],b=>{
    for(const s of [-1,1]){
      cobLeaf(b,s*.52,s<0?.94:.87,'#318444');
      cobLeaf(b,s*1.57,s<0?1.34:1.22,'#69a733');
      cobLeaf(b,s*2.62,s<0?1.22:1.48,'#338642');
    }
  },.02,1.6);
`);

  // Individual petioles hold the free blades at their own sockets.
  change(`  flutter(m,[-.26,1.2,-.11],b=>{
    foliage(b,p,[-.28,1.14,-.1],[-.69,1.64,-.05],.13,.18,'#62a34e');
    foliage(b,p,[-.29,1.45,-.138],[.00,2.05,-.02],.14,.14,'#3e9149');
    foliage(b,p,[-.30,.77,-.1],[-.71,.85,.11],.12,.15,'#7cae52');
  },.065,1.9);`,
    `  for(const [socket,root,tip,w,serration,paint,normal] of [
    [[-.31,1.14,-.135],[-.414,1.175,-.126],[-.73,1.64,-.05],.13,.18,'#62a34e',[0,0,1]],
    [[-.29,1.45,-.138],[-.355,1.52,-.216],[-.06,2.05,-.31],.14,.14,'#3e9149',[0,0,-1]],
    [[-.31,.77,-.12],[-.415,.80,-.105],[-.73,.97,.11],.12,.15,'#7cae52',[0,0,1]],
  ]){
    growth(m,[socket,V(...socket).lerp(V(...root),.59).toArray(),root],
      [.030,.021,.010],'#487e45','skin',.025,true);
    flutter(m,root,b=>foliage(b,p,root,tip,w,serration,paint,normal),.065,1.9);
  }`);
  // The flame-shaped edges remain proud of the curved fruit tip.
  change("leaf(m,[.50,.78,.24],[.82,1.12,.29],.105,'#f8813c',-.04,.64);",
    "leaf(m,[.55,.79,.365],[.84,1.12,.365],.105,'#f8813c',.075,.58);");
  change("leaf(m,[.56,.80,.29],[.72,1.03,.42],.059,'#fbc457',.05,.34);",
    "leaf(m,[.60,.82,.38],[.75,1.04,.47],.059,'#fbc457',.06,.34);");
  change("leaf(m,[.20,1.72,.00],[.20+Math.sin(a)*.21,1.60,.18*Math.cos(a)],.07,'#477f44',.13,.26,[Math.sin(a),1,Math.cos(a)]);",
    "leaf(m,[.22,1.735,-.005],[.21+Math.sin(a)*.238,1.585,.035+.225*Math.cos(a)],.071,i%2?'#5c963b':'#397344',.084,.29,[Math.sin(a),1,Math.cos(a)],'skin',true);");

  change(`  flutter(m,[-.26,1.21,-.1],b=>{
    foliage(b,p,[-.31,1.12,-.1],[-.75,1.51,-.06],.175,.12,'#6dae4f');
    foliage(b,p,[-.15,1.65,-.1],[.04,2.10,-.1],.14,.04,'#8dc35f');
    foliage(b,p,[-.01,1.70,-.10],[.48,1.87,-.04],.15,.08,'#5a954c');
  },.07,1.45);`,
    `  for(const [socket,root,tip,w,serration,paint,normal] of [
    [[-.36,1.12,-.12],[-.47,1.18,-.12],[-.77,1.53,-.09],.175,.12,'#6dae4f',[0,0,1]],
    [[-.15,1.62,-.12],[-.19,1.73,-.20],[.01,2.10,-.19],.14,.04,'#8dc35f',[0,0,-1]],
    [[-.07,1.68,-.107],[-.01,1.75,-.21],[.48,1.95,-.23],.15,.08,'#5a954c',[0,0,-1]],
  ]){
    growth(m,[socket,V(...socket).lerp(V(...root),.58).toArray(),root],
      [.032,.022,.011],'#558b47','skin',.025,true);
    flutter(m,root,b=>foliage(b,p,root,tip,w,serration,paint,normal),.07,1.45);
  }`);
  change(`  flutter(m,[.10,1.70,-.12],b=>{
    foliage(b,p,[.10,1.73,-.12],[-.48,2.02,-.12],.18,.06,'#739e4c');
    foliage(b,p,[.13,1.72,-.12],[.65,1.97,-.09],.18,.06,'#97b15b');
    foliage(b,p,[.12,1.59,-.12],[.39,1.70,.29],.125,.04,'#7c9a49',[0,1,0]);
  },.04,1.4);`,
    `  for(const [socket,root,tip,w,serration,paint,normal] of [
    [[.113,1.72,-.13],[.015,1.80,-.215],[-.48,2.02,-.24],.18,.06,'#739e4c',[0,0,-1]],
    [[.113,1.72,-.13],[.215,1.81,-.17],[.60,2.065,-.09],.172,.06,'#97b15b',[0,0,1]],
    [[.151,1.59,-.14],[.245,1.67,-.079],[.65,1.716,.157],.118,.04,'#7c9a49',[.12,.35,1]],
  ]){
    growth(m,[socket,V(...socket).lerp(V(...root),.58).toArray(),root],
      [.029,.020,.010],'#739e4c','skin',.025,true);
    flutter(m,root,b=>foliage(b,p,root,tip,w,serration,paint,normal),.04,1.4);
  }`);

  // Seat each bamboo crown on the sealed shoot top.
  change(`    flutter(m,[x+bend,height-.18,z],b=>{
      for(let j=0;j<5;j++){
        const a=j*PI*2/5;
        foliage(b,p,[x+bend,height-.12,z],[x+bend+.42*Math.sin(a),height+.12+.09*Math.cos(j),z+.30*Math.cos(a)],.09,.03,j%2?p.dark:p.light,[0,1,0]);
      }
    },.04,1.7);`,
    `    const crown=[x+bend,height+.028,z];
    flutter(m,crown,b=>{
      for(let j=0;j<5;j++){
        const a=j*PI*2/5;
        // The inward blades of the short shoots face the open side of
        // the neighbouring tall shoot instead of its internodes.
        const inwardLeft=x<-.3&&j===1, inwardRight=height<1.3&&j===4;
        const reach=inwardLeft?.30:.42, depth=inwardLeft?-.165:.30*Math.cos(a);
        // The short front shoot fans out in Surge. Let its inner leaf
        // droop below the face even at the widest point of its sway.
        const tip=inwardRight ? [x+bend-.186,height+.053,z+.126]
          :height<1.3&&j===3 ? [x+bend-.10,height+.22,z-.235]
          :[x+bend+reach*Math.sin(a),height+.20+.09*Math.cos(j),z+depth];
        foliage(b,p,crown,tip,.09,.03,j%2?p.dark:p.light,[0,1,0]);
      }
    },.04,1.7);`);

  // Keep the lateral watermelon leaf past the fruiting socket and
  // curl the tendril above the two crown blades.
  change("foliage(m,p,[s*.67,.24,.18],[s*.92,.41,.44],.18,.25,p.light,[0,1,0]);",
    "foliage(m,p,[s*.87,.205,.43],[s*1.05,.37,.64],.157,.25,p.light,[0,1,0]);");
  change("stem(b,[[0,1.37,-.02],[.02,1.46,-.07],[-.16,1.56,-.16],[-.24,1.62,-.11]],[.066,.045,.028,.008],p);",
    "stem(b,[[0,1.37,-.02],[.015,1.49,-.06],[.015,1.66,-.10],[-.10,1.75,-.21],[-.20,1.74,-.25]],[.066,.047,.033,.021,.008],p);");

  // Leave angular gaps between the onion scales for both nozzle stalks.
  change(`    const a=i*2*PI/7;
    leaf(m,[Math.sin(a)*.12,.24,Math.cos(a)*.11]`,
    `    const a=[0,30,100,150,210,260,330][i]*PI/180;
    leaf(m,[Math.sin(a)*.12,.24,Math.cos(a)*.11]`);

  // The lower orchid lobes curve behind the stalk.
  change("leaf(b,[s*.10,c-.05,-.045],[s*.52,c-.40,.06],.228,'#cf4f9c',-.17,.25,[0,0,1]",
    "leaf(b,[s*.10,c-.05,-.095],[s*.52,c-.40,-.16],.228,'#cf4f9c',-.18,.25,[0,0,1]");

  // Leave a corridor between the right-hand stalk leaf and the corolla.
  change("[-.11,.93,-.02],[.39,1.16,.06]", "[-.11,.93,-.02],[.405,.878,.01]");
  // The centre lower lily petal projects forward with its entire assembly.
  change(`      anchored(b,'wind-leaf',[x*.13,cy+y*.13,-.05],[x*.67,cy+y*.67,.02],b=>{
      leaf(b,[x*.13,cy+y*.13,-.05],[x*.67,cy+y*.67,.02],.217,i%2?'#a0d3ea':'#d5f3f9',-.20,.20,[0,0,1],'skin',true);
      leaf(b,[x*.14,cy+y*.13,.015],[x*.46,cy+y*.46,.055],.062,'#9fc0ef',-.10,.18);`,
    `      const lower=i===3,diagonal=i===2||i===4;
      const root=[x*(diagonal?.177:.13),cy+y*.13,lower?.184:diagonal?.059:.015];
      const tip=[x*.67,cy+y*.67+(diagonal?.075:0),lower?.29:diagonal?.186:.065];
      anchored(b,'wind-leaf',root,tip,b=>{
      // The blue stripe is part of the curved petal. Both its crystals and
      // freckles sit on the same triangulated surface, including under wind.
      leaf(b,root,tip,.172,i%2?'#a0d3ea':'#d5f3f9',lower?.08:diagonal?.025:-.11,.20,
        [0,0,1],'skin',true,0,false,false,'#9fc0ef');`);
  change("icy(b,x*.55,cy+y*.55,-.025,.039,'#d9f9ff',a);",
    `const crystalY=cy+y*.55+(diagonal?.062:0);
      icy(b,x*.55,crystalY,petalFit(x*.55,crystalY),.039,'#d9f9ff',a);`);
  change("const t=.23+j*.064,px=x*t+.018*Math.cos(a),py=cy+y*t-.018*Math.sin(a);",
    "const t=diagonal?.26+j*.05:.23+j*.064,px=x*t+.018*Math.cos(a),py=cy+y*t-.018*Math.sin(a)+(diagonal?.055*t/.46:0);");

  // The pineapple crown grows from a short green collar on the rind.
  // Even its lowest blades leave the shoulder as they open.
  change(`  flutter(m,[0,1.64,0],b=>{
    for(let i=0;i<10;i++){
      const a=i*2*PI/10,x=Math.sin(a),z=Math.cos(a);
      foliage(b,p,[x*.105,1.65,z*.085],[x*(.43+.11*Math.sin(i)),1.99+.16*Math.sin(i*2.1),z*.30],.112,.10,i%2?p.light:p.leaf,[x,.2,z]);
    }
    foliage(b,p,[0,1.65,.02],[-.12,2.27,.015],.125,.15,'#70b84a');
    foliage(b,p,[.03,1.69,.02],[.55,1.91,.11],.123,.16,p.dark);
  },.06,1.5);`,
    `  growth(m,[[0,1.688,0],[0,1.735,0],[0,1.768,0]],
    [.129,.123,.104],p.leaf,'skin',.045,true);
  flutter(m,[0,1.745,0],b=>{
    for(let i=0;i<10;i++){
      const a=i*2*PI/10,x=Math.sin(a),z=Math.cos(a);
      const h=Math.max(1.93,2.025+.16*Math.sin(i*2.1));
      foliage(b,p,[x*.105,1.753,z*.085],[x*(.43+.11*Math.sin(i)),h,z*.30],.112,.10,i%2?p.light:p.leaf,[x,.24,z]);
    }
    foliage(b,p,[0,1.758,.02],[-.12,2.27,.015],.125,.15,'#70b84a');
    foliage(b,p,[.03,1.755,.02],[.55,1.99,.11],.123,.16,p.dark);
  },.06,1.5);`);
  return code;
}
