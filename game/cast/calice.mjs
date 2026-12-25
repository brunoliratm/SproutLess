// First-person plants. The hand, neck and sepals are one continuous skin.
// Coordinates are in the bud's local frame, +Z towards the player.
import { BufferGeometry, Color, CubicBezierCurve3, Float32BufferAttribute, MathUtils, Vector3 } from 'three';

// Each meridian runs from the neck to the outermost tip, following the
// shoulder of this particular fruit. Tight sheaths leave the bore clear.
// [lobes, azimuth, axis height, [z, radius] ...] in thousandths of a unit.
const shapes = {
  abacaxi:   [6, .12, 30, [153,39],[141,57],[121,83],[ 85,114],[ 45,130],[ -9,142]],
  pimenta:   [5,-.14, 17, [196,37],[177,60],[151,87],[110,114],[ 76,145],[ 20,155]],
  bambu:     [5, .43, 31, [192,33],[185,46],[174,63],[155, 77],[135, 78],[101, 73]],
  melancia:  [5, .18, 23, [204,44],[188,67],[164,96],[125,125],[ 78,153],[ 24,164]],
  lirio:     [3, .41, 26, [175,34],[164,50],[142,68],[112, 81],[ 77, 92],[ 28,100]],
  orquidea:  [3,-.92, 23, [157,33],[146,49],[126,65],[ 98, 79],[ 48, 96],[ -3,105]],
  cacau:     [5, .08, 22, [195,43],[181,62],[154,92],[121,116],[ 75,143],[ 20,156]],
  hortela:   [4, .03, 24, [173,33],[164,50],[149,70],[123, 89],[ 89,101],[ 60,106]],
  cebola:    [4, .12, 21, [195,38],[181,67],[153,97],[123,117],[ 86,144],[ 37,162]],
  milho:     [4,   0, 32, [192,46],[170,99],[121,130],[ 94,137],[ 62,152],[ 19,167]],
  maracuja:  [5,-.32, 40, [158,34],[153,56],[141,77],[121, 93],[ 97,109],[ 54,127]],
  coco:      [3, .48, 25, [172,49],[161,78],[143,99],[112,126],[ 75,151],[ 27,174]],
  lavanda:   [6, .52, 22, [146,32],[137,48],[123,61],[102, 70],[ 80, 80],[ 46, 99]],
  bananeira: [4, .42, 22, [187,41],[177,60],[157,86],[132, 98],[108,117],[ 83,135]],
};
const tau = 2*Math.PI;
const bell = (x,s) => Math.exp(-((x/s)**2));
const {smoothstep} = MathUtils;

export function plantGrip(p) {
  const id=p.species;
  const [lobes,phase,h,...rows]=shapes[id];
  const corn=id==='milho';
  const woody=id==='cacau'||id==='coco';
  const cool=['orquidea','lavanda','lirio','hortela'].includes(id);
  const left=['pimenta','orquidea','cebola','lavanda','bananeira'].includes(id);
  const shade=new Color(woody?'#603725':cool?'#15423e':'#174536');
  const lit=new Color(woody?'#d6a75b':cool?'#88dbaf':'#aada51');
  const rib=new Color(woody?'#f5d784':cool?'#cbffdf':'#eff689');
  const stem=new Color(p.leaf).lerp(woody?new Color('#aa6c38'):shade,woody?.87:.18);
  const green=new Color(p.leaf).lerp(new Color(cool?'#419d8d':woody?'#909333':'#67a333'),.46);
  const sides=lobes*32;
  const positions=[],colors=[],indices=[];
  const vertex=(pos,c)=>{positions.push(...pos.toArray());colors.push(...c.toArray());};
  const cy=h/1000,r=rows[0][1]/1000,back=rows[0][0]/1000;
  const sign=left?-1:1;
  const curve=new CubicBezierCurve3(new Vector3(0,cy,back),new Vector3(0,cy,back+.104),
    new Vector3(corn?.102:sign*.033,-.175,back+.085),new Vector3(corn?.22:sign*.095,-.44,.404));
  const steps=56;
  for(let i=steps;i>0;i--){
    // The growth ring nearest the fruit fills more pixels than the tail.
    const t=(i/steps)**1.36,center=curve.getPoint(t),along=curve.getTangent(t);
    const across=new Vector3(along.z,0,-along.x).normalize(),up=along.clone().cross(across);
    for(let j=0;j<sides;j++){
      const a=phase+tau*j/sides;
      const turn=a+.58*t+.07*Math.sin(7*t);
      const ridge=(.5+.5*Math.cos(7*turn))**3;
      const fibre=(.5+.5*Math.cos(19*turn+.46*Math.sin(turn*5)))**4;
      // A raised growth ring and a narrow pale scar on the same surface.
      const seam=t-.161-.020*Math.sin(a*3)-.015*Math.cos(a);
      const fold=bell(seam,.031),line=bell(seam-.044,.018);
      const wide=bell(t-.51-.07*Math.sin(a*2),.054);
      const radius=r*(1+(.065*ridge+.011*fibre+.14*wide+.23*fold-.038*line
        -.099*Math.sin(6*t))*smoothstep(t,0,.09));
      const pos=center.clone().addScaledVector(across,radius*Math.sin(a)).addScaledVector(up,radius*Math.cos(a));
      const c=stem.clone().lerp(shade,.19+.28*(1-ridge)).lerp(lit,.29*ridge+.14*fibre+.18*wide)
        .lerp(rib,.18*fold+.44*bell(seam+.015,.012)).multiplyScalar(1-.57*line-.39*bell(seam+.06,.02));
      vertex(pos,c);
    }
  }

  // One whorl, rather than intersecting blades. Each angular sector owns one
  // tapering lobe. Its last rings curl under, giving a real edge in profile.
  const layers=40;
  const meridian=(s,k)=>{
    const f=s*(rows.length-1),i=Math.min(Math.floor(f),rows.length-2);
    const a=rows[i][k],b=rows[i+1][k];
    const m=(b-rows[Math.max(0,i-1)][k])*.5,n=(rows[Math.min(i+2,rows.length-1)][k]-a)*.5;
    const u=f-i;
    return (a+u*(m+u*(3*(b-a)-2*m-n+u*(2*(a-b)+m+n))))*.001;
  };
  for(let i=0;i<=layers+5;i++){
    for(let j=0;j<sides;j++){
      const segment=j*lobes/sides,blade=Math.round(segment)%lobes;
      const u=2*(segment-Math.round(segment)),v=Math.abs(u);
      const wave=Math.sin(blade*2.40+phase);
      // Leave the four arcs swept by the hinged corn husks unobstructed.
      const length=.31+(.637+.053*wave)*(1-v**1.18)**(corn && blade!==0?5:1.31);
      const t=Math.min(1,i/layers),under=Math.max(0,i-layers);
      const s=t*length*(1-[0,.005,.026,.15,.42,.74][under]);
      const azimuth=phase+tau*j/sides;
      const a=azimuth+(corn?.19*Math.sin(azimuth)*smoothstep(s,.12,.6):.16*s+.025*Math.sin(Math.PI*s*2));
      const edge=smoothstep(t,.89,1);
      const mid=bell(v,.065),riblets=bell(Math.sin((s-.24*v)*Math.PI*5),.43)*(1-v)*smoothstep(v,0,.24);
      const roll=smoothstep(s,0,.25),lift=roll*(.0044*mid+.002*wave*(1-v)+.002*s+.001*riblets);
      const fold=[0,.0016,.004,.006,.007,.011][under];
      const radius=meridian(s,1)+(lift-fold)*smoothstep(s,0,.49);
      const z=meridian(s,0)+(lift-fold)*(1-smoothstep(s,.27,.94));
      const pos=new Vector3(Math.sin(a)*radius,cy+Math.cos(a)*radius,z);
      const c=shade.clone().lerp(green,.24+.64*roll).lerp(lit,.05+.24*s+.14*wave*(1-v))
        .lerp(rib,(.72*mid+.52*riblets)*roll+.38*edge)
        .multiplyScalar(1-.44*v**5-.23*bell(v-.145,.104)-.36*bell(s-.06,.045));
      if(under)c.lerp(shade,Math.min(.84,under*.24));
      vertex(pos,c);
    }
  }
  const last=positions.length/3-sides;
  for(let i=0;i<last;i++){
    const next=i%sides===sides-1?i+1-sides:i+1;
    indices.push(i,next,i+sides,next,next+sides,i+sides);
  }
  // Seal the wrist and the underside of the rolled rim on the fruit side.
  const wrist=last+sides,heart=wrist+1;
  vertex(curve.getPoint(1),shade);
  vertex(new Vector3(0,cy,back-.067),shade);
  for(let i=0;i<sides;i++){
    const next=(i+1)%sides;
    indices.push(wrist,next,i,heart,last+i,last+next);
  }
  const g=new BufferGeometry();
  g.setAttribute('position',new Float32BufferAttribute(positions,3));
  g.setAttribute('color',new Float32BufferAttribute(colors,3));
  g.setAttribute('uv',new Float32BufferAttribute(new Float32Array(positions.length/3*2),2));
  g.setIndex(indices);
  g.computeVertexNormals();
  g.userData.surface=1;
  return {geometry:g,curve};
}
