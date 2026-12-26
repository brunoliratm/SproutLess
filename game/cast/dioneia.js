/* Dionaea: two cupped, hinged leaf blades, with a soft petiole and a root rosette.
 * Appended to the shared plant sculpting source by export.mjs.
 */
palettes.dioneia = {
  body:'#57b573',leaf:'#338d57',light:'#b4ee9b',dark:'#245e45',
  trim:'#f07067',eye:'#153a36',
  base:{leaf:'#378f56',light:'#81ca77',dark:'#2d6c4d'},
};

const trapWidth=.57, trapLength=.99;
const trapLime='#b8db76';

// A gently notched oval perimeter describes each trap leaf. The interior is
// concave, and the opposite side forms the convex back of the same leaf.
function trapSurface(r,a,inside,upper) {
  const front=Math.cos(a);
  const edgeX=trapWidth*Math.sin(a)*(.94+.10*front)*(upper?1:.93);
  const edgeZ=trapLength*(.5+.5*front)-.054*Math.exp(-Math.pow(Math.sin(a/2)*9,2));
  const z=trapLength*.49+r*(edgeZ-trapLength*.49);
  const x=r*edgeX;
  const dish=-.105*(1-r*r)-.009;
  const thickness=.050*(1-r*r)+.021;
  const y=(upper?-1:1)*(inside?dish:dish-thickness);
  return V(x,y,z);
}

function trapBlade(m,p,upper,transform) {
  const rings=24,sides=72,positions=[],colors=[],uv=[],indices=[];
  const direction=upper?-1:1;
  const vertex=(r,a,inside)=>{
    const point=trapSurface(r,a,inside,upper);
    positions.push(...transform(point).toArray());
    uv.push(.5+r*Math.sin(a)*.5,.5+r*Math.cos(a)*.5);
    const border=THREE.MathUtils.smoothstep(r,.78,.94);
    const ray=Math.pow(.5+.5*Math.cos(a*11+r*2.7+.32*Math.sin(a*4)),12)*r;
    const rib=Math.exp(-Math.pow(point.x/.024,2));
    let c;
    if(inside){
      c=color('#8f333e').lerp(color('#e96c59'),.25+.67*r);
      c.lerp(color('#ffb088'),.29*ray+.14*rib);
      c.lerp(color('#c0df7c'),THREE.MathUtils.smoothstep(r,.70,.84));
      c.lerp(color('#9be0a0'),border);
    }else{
      c=color(p.leaf).lerp(color('#64bc71'),.32+.40*r);
      c.lerp(color('#c6eaa1'),.21*ray+.33*rib);
      c.lerp(color('#a2e8a4'),border);
    }
    const grain=Math.sin(a*23+r*13)*Math.cos(r*19+a*3);
    c.multiplyScalar(.98+.025*grain);
    colors.push(c.r,c.g,c.b);
  };
  const face=(a,b,c,positive)=>{
    indices.push(a,positive?b:c,positive?c:b);
  };
  const offsets=[];
  for(const inside of [true,false]){
    const positive=inside?direction>0:direction<0;
    const center=positions.length/3;
    vertex(0,0,inside);
    for(let i=1;i<=rings;i++){
      const first=positions.length/3;
      for(let j=0;j<sides;j++)vertex(i/rings,j*PI*2/sides,inside);
      for(let j=0;j<sides;j++){
        const a=first+j,b=first+(j+1)%sides;
        if(i===1)face(center,a,b,positive);
        else{
          face(a-sides,a,b,positive);
          face(a-sides,b,b-sides,positive);
        }
      }
      if(i===rings)offsets.push(first);
    }
  }
  // Close the edge with a band of leaf tissue.
  for(let j=0;j<sides;j++){
    const a=offsets[0]+j,b=offsets[0]+(j+1)%sides;
    const c=offsets[1]+j,d=offsets[1]+(j+1)%sides;
    face(a,c,d,direction>0);face(a,d,b,direction>0);
  }
  const g=new THREE.BufferGeometry();
  g.setAttribute('position',new THREE.Float32BufferAttribute(positions,3));
  g.setAttribute('uv',new THREE.Float32BufferAttribute(uv,2));
  g.setAttribute('color',new THREE.Float32BufferAttribute(colors,3));
  g.setIndex(indices);g.computeVertexNormals();g.userData.surface=1;
  m.add(g,'#ffffff',V(0,0,0),V(1,1,1),quat(),'skin');g.dispose();
}

function trapJaw(m,p,pivot,upper){
  const ySign=upper?-1:1;
  // Bake the rest orientation directly into the geometry for the exporter.
  const opening=upper?-.75:.41;
  const finalAngle=upper?-.27:-.19;
  const orientation=new THREE.Quaternion().setFromAxisAngle(V(1,0,0),opening);
  const transform=q=>q.clone().applyQuaternion(orientation);
  const point=(x,y,z)=>transform(V(x,y,z)).toArray();
  const jaw=new Model();
  jaw.root.name='trap-jaw';
  jaw.root.position.set(...pivot);
  jaw.root.userData.fold=[finalAngle-opening,0,0];

  const tube=(path,r,c,material='skin')=>
    pipe(jaw,path.map(a=>point(...a)),r,c,material);
  const bud=(x,y,z,rx,ry,rz,c,material='skin',rot=quat())=>
    ball(jaw,...point(x,y,z),rx,ry,rz,c,material,orientation.clone().multiply(rot),true);
  const fibre=(path,widths,c,material='skin')=>
    growth(jaw,path.map(a=>point(...a)),widths,c,material,0,true);

  trapBlade(jaw,p,upper,transform);
  // Raised midrib on the back of each valve, drawn along its true surface.
  const spine=[];
  for(let i=1;i<=13;i++){
    const t=i/14, a=t<.5?PI:0, r=Math.abs(t-.5)*1.93;
    const q=trapSurface(r,a,false,upper);
    q.y-=ySign*.004;
    spine.push(q.toArray());
  }
  tube(spine,.008,'#77bc68');

  // Curved cilia grow only along the exposed lip. Their stagger leaves room
  // for the opposing row when the trap snaps shut.
  const fringe=upper?15:14;
  const span=1.74;
  for(let i=0;i<fringe;i++){
    const a=-span+(i+(upper?0:.5))*2*span/(fringe-1+(upper?0:1));
    const e=trapSurface(1,a,true,upper);
    const out=V(e.x/trapWidth,0,(e.z-trapLength*.49)/(trapLength*.5)).normalize();
    const h=.045+.058*Math.cos(a*.82)+.006*Math.cos(i*2.3);
    const base=e.clone().addScaledVector(out,-.021).add(V(0,-ySign*.006,0));
    const middle=e.clone().addScaledVector(out,.034).add(V(0,ySign*h*.37,0));
    const curl=e.clone().addScaledVector(out,.074).add(V(0,ySign*h*.76,0));
    const tip=e.clone().addScaledVector(out,.090).add(V(0,ySign*h,0));
    fibre([base.toArray(),middle.toArray(),curl.toArray(),tip.toArray()],
      [.019,.014,.007,.0017],trapLime,'glow');
  }

  // Sensory hairs and dewdrops embedded in the peach-coloured gland tissue.
  for(const [a,r] of [[.85,.35],[-.85,.35],[PI,.37]]){
    const q=trapSurface(r,a,true,upper);
    fibre([q.toArray(),[q.x,q.y+ySign*.050,q.z+.014],
      [q.x+.007,q.y+ySign*.082,q.z+.025]],
      [.009,.006,.002],'#ffc298');
  }
  for(const [a,r,d] of [[1.39,.57,.023],[-1.6,.50,.016],[.30,.44,.018],[2.8,.61,.016]]){
    const q=trapSurface(r,a,true,upper);
    bud(q.x,q.y+ySign*d*.22,q.z,d,d*.52,d*.86,'#ffb18b','glass');
  }

  jaw.finish();
  for(const child of jaw.root.children){
    if(child.material===materials.glow){
      child.material=child.material.clone();
      child.material.emissive.set('#acd66b');
      child.material.emissiveIntensity=.13;
    }
  }
  m.root.add(jaw.root);
}

function dioneiaCrown(m,p){
  // A single folded, fleshy leaf and its central rib support the two eyes.
  // The capture lobes hinge on its lower edge; the face stays above the trap.
  fruitProfile(m,[
    [.89,-.040,-.195,.105,.098,'#337e51'],
    [.98,-.020,-.235,.146,.123,'#398c56'],
    [1.07,0,-.298,.235,.131,'#41965c'],
    [1.16,0,-.344,.337,.146,'#4ca961'],
    [1.26,0,-.382,.425,.170,'#56b26b'],
    [1.37,0,-.397,.504,.189,'#5bb970'],
    [1.50,0,-.388,.549,.208,'#61bc75'],
    [1.63,0,-.358,.552,.236,'#64bf78'],
    [1.76,0,-.326,.531,.251,'#6ac17a'],
    [1.87,0,-.300,.489,.256,'#74c77c'],
    [1.97,0,-.287,.437,.238,'#80ce82'],
    [2.05,.008,-.290,.361,.198,'#8cd48a'],
    [2.12,.018,-.310,.233,.141,'#9bd78f'],
    [2.17,.026,-.325,.085,.059,'#9cda91'],
    [2.18,.027,-.326,.012,.015,'#a4dd94'],
  ],p.body,.009);
  const fit=plantSurface(m,-.20);
  const gaze=1.91,spacing=.434,rx=.125,ry=.112;
  organicFace(m,p,gaze,-.08,spacing,rx,ry,'hungry',0,.003,true,fit);
  for(const side of [-1,1]){
    // Tender cheek veins follow the crown curvature.
    pipe(m,facePath(fit,[[side*.399,1.793],[side*.448,1.725],
      [side*.457,1.641]],.002),.009,'#83c987','skin');
    for(const k of [0,1]){
      const xx=side*(.36+.056*k),yy=1.773-.016*k;
      plantEyeDome(m,fit,xx,yy,.028,.014,'#7bc88a',side*.22,.001,.006,'skin');
    }
  }
  // The midrib converges above the hinge below the folded blade shoulders.
  pipe(m,facePath(fit,[[0,1.31],[.015,1.43],[.010,1.58],[0,1.69]],.003),
    .010,'#78c47a','skin');
  pipe(m,facePath(fit,[[0,2.061],[.016,2.123],[.026,2.156]],.001),
    .006,'#b0de95','skin');
}

function dioneiaActor(m,p){
  roots(m,p,.62,.51,10);
  // The basal leaves spread on their own petioles before the jaws retract.
  const collar=new Model();
  collar.plantId=m.plantId;
  collar.root.name='trap-collar';
  rosette(collar,p,.71,.63,.17,9,.38,.02);
  collar.finish();
  m.root.add(collar.root);

  // The big trap grows at the end of a broad, tapered central petiole.
  growth(m,[[0,.14,0],[-.08,.38,-.06],[-.115,.71,-.171],[0,1.04,-.264]],
    [.155,.122,.084,.068],p.leaf,'skin',.038,true);
  foliage(m,p,[0,.19,.007],[-.09,.88,-.12],.23,.025,'#5cb76c',[0,0,1]);
  for(const side of [-1,1]){
    // Stagger the leaf joints on the curved stalk, behind the central blade.
    const low=[-.075+side*.21,.407,-.16],high=[-.095+side*.124,.535,-.278];
    growth(m,[[-.064,.32,-.065],[-.07+side*.135,.37,-.115],low],
      [.047,.033,.016],p.leaf,'skin');
    growth(m,[[-.091,.44,-.10],[-.09+side*.073,.481,-.211],high],
      [.042,.029,.015],p.leaf,'skin');
    flutter(m,low,b=>{
      foliage(b,p,low,[side*.68,.75,-.28],
        .154,.025,side>0?'#479d5f':'#6abc70',[0,.8,1]);
    },.046,1.8);
    flutter(m,high,b=>{
      foliage(b,p,high,[side*.45,1.08,-.57],
        .124,.02,'#499858',[0,.35,1]);
    },.034,1.55);
  }
  const pivot=[0,1.10,-.22];
  dioneiaCrown(m,p);
  trapJaw(m,p,pivot,true);
  trapJaw(m,p,pivot,false);
}

heroes.dioneia=dioneiaActor;
