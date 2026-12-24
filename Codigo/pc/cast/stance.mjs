/*
 * Alternate stances for the two heavy recruits. All surfaces are authored in
 * pivot-local coordinates, baked and batched before they enter the PC archive.
 */
import * as THREE from 'three';
import { mergeGeometries } from 'three/addons/utils/BufferGeometryUtils.js';

const V = (...xyz) => new THREE.Vector3(...xyz);
const Z = V(0, 0, 1);
const Y = V(0, 1, 0);
const TAU = Math.PI * 2;
const metal = {
  iron: 0x405563, blue: 0x698d9b, dark: 0x263640, bronze: 0x9e6345,
  copper: 0xc78958, brass: 0xe7bc76, steel: 0xa3b9bc, paper: 0xf5dc99,
  warning: 0xce6340, teal: 0x568e91,
};

const surface = new THREE.MeshStandardMaterial({ vertexColors: true });
const indicator = new THREE.MeshStandardMaterial({
  vertexColors: true, emissive: 0x67b4ba, emissiveIntensity: .14,
});

class Batch {
  constructor(parent, anchor, fold) {
    this.root = new THREE.Group();
    this.root.name = 'form-1';
    this.root.position.set(...anchor);
    if (fold) this.root.userData.fold = fold;
    parent.add(this.root);
    this.main = [];
    this.lights = [];
  }

  add(geometry, paint, lit = false) {
    for (const key of Object.keys(geometry.attributes)) {
      if (!['position', 'normal', 'color'].includes(key)) geometry.deleteAttribute(key);
    }
    if (!geometry.index) {
      geometry.setIndex(Array.from({ length: geometry.attributes.position.count }, (_, i) => i));
    }
    if (!geometry.attributes.color) {
      const color = new THREE.Color(paint);
      geometry.setAttribute('color', new THREE.Float32BufferAttribute(
        Array.from({ length: geometry.attributes.position.count }, () => color.toArray()).flat(), 3,
      ));
    }
    geometry.translate(-this.root.position.x, -this.root.position.y, -this.root.position.z);
    (lit ? this.lights : this.main).push(geometry);
  }

  ball(p, size, paint, rotation = null) {
    const geometry = new THREE.SphereGeometry(1, 14, 10);
    geometry.scale(...size);
    if (rotation) geometry.rotateZ(rotation);
    geometry.translate(...p);
    this.add(geometry, paint);
  }

  rod(a, b, r, paint, end = r, sides = 14) {
    const start = V(...a), finish = V(...b);
    const direction = finish.clone().sub(start);
    const geometry = new THREE.CylinderGeometry(end, r, direction.length(), sides);
    geometry.applyQuaternion(new THREE.Quaternion().setFromUnitVectors(Y, direction.normalize()));
    geometry.translate(...start.lerp(finish, .5).toArray());
    this.add(geometry, paint);
  }

  tube(points, r, paint, segments = 14) {
    const curve = new THREE.CatmullRomCurve3(points.map(p => V(...p)));
    this.add(new THREE.TubeGeometry(curve, segments, r, 7, false), paint);
  }

  ring(center, normal, radius, thickness, paint, lit = false) {
    const geometry = new THREE.TorusGeometry(radius, thickness, 7, 24);
    geometry.applyQuaternion(new THREE.Quaternion().setFromUnitVectors(Z, normal.clone().normalize()));
    geometry.translate(...center);
    this.add(geometry, paint, lit);
  }

  box(p, size, paint, rotation = null) {
    const geometry = new THREE.BoxGeometry(...size);
    if (rotation) geometry.applyQuaternion(rotation);
    geometry.translate(...p);
    this.add(geometry, paint);
  }

  finish() {
    for (const [geometries, material] of [[this.main, surface], [this.lights, indicator]]) {
      if (!geometries.length) continue;
      this.root.add(new THREE.Mesh(mergeGeometries(geometries), material));
      for (const geometry of geometries) geometry.dispose();
    }
  }
}

function baseOnly(node) {
  const parent = node.parent;
  const wrapper = new THREE.Group();
  wrapper.name = 'form-base';
  parent.add(wrapper);
  wrapper.add(node);
}

// The panels seat on the original ribbed cacao fruit. A curved inner wall and
// a domed, striated outer wall form a thick rind, with a dark cuticle at the rim.
function podPlate(batch, pod, angle, width, y0, y1, paint, accent, relief, bend = 0) {
  const [cx, cy, cz, rx, ry, rz, ribs, ripple] = pod;
  const columns = 12, rows = 18;
  const positions = [], colors = [], indices = [];
  const base = new THREE.Color(paint), vein = new THREE.Color(accent);
  const rim = new THREE.Color(0x78472e);
  const count = (columns + 1) * (rows + 1);
  for (let layer = 0; layer < 2; layer++) {
    for (let j = 0; j <= rows; j++) {
      const t = j / rows;
      const y = THREE.MathUtils.lerp(y0, y1, t);
      const vy = (y - cy) / ry;
      const rr = Math.sqrt(Math.max(.003, 1 - vy * vy));
      const taper = .07 + .93 * Math.pow(Math.sin(Math.PI * t), .48);
      for (let i = 0; i <= columns; i++) {
        const side = 2 * i / columns - 1;
        const a = angle + side * width * taper + bend * (t - .5);
        const groove = Math.cos(a*ribs + Math.sin(vy*8)*.9 + Math.sin(vy*17+a*3)*.23);
        const r = rr * (1 + ripple * groove * (1 - vy * vy));
        const outward = V(Math.sin(a), 0, Math.cos(a));
        const edge = Math.pow(Math.max(0, Math.sin(Math.PI*t)*(1-side*side)), .54);
        const raised = Math.pow(Math.max(0, 1-Math.abs(side)), 4);
        const detail = 1 + .12 * Math.cos(side*Math.PI*4 + t*.9);
        const offset = layer === 0 ? .016*relief + relief*edge*(.72+.24*raised)*detail : -.013;
        positions.push(cx + rx*r*Math.sin(a) + offset*outward.x,
          y, cz + rz*r*Math.cos(a) + offset*outward.z);
        const color = layer === 0
          ? base.clone().lerp(vein, Math.min(.94, .08 + .64*raised + .17*edge + .085*Math.cos(side*Math.PI*5)))
            .lerp(rim, (1-edge)*.44)
          : rim;
        colors.push(color.r, color.g, color.b);
      }
    }
  }
  const at = (j, i) => j*(columns+1)+i;
  for (let j = 0; j < rows; j++) for (let i = 0; i < columns; i++) {
    const a=at(j,i), b=at(j,i+1), c=at(j+1,i), d=at(j+1,i+1);
    indices.push(a,b,c,b,d,c, a+count,c+count,b+count,b+count,c+count,d+count);
  }
  for (let i = 0; i < columns; i++) {
    const a=at(0,i), b=at(0,i+1), c=at(rows,i), d=at(rows,i+1);
    indices.push(a,a+count,b,b,a+count,b+count, c,d,c+count,d,d+count,c+count);
  }
  for (let j = 0; j < rows; j++) {
    const a=at(j,0), b=at(j+1,0), c=at(j,columns), d=at(j+1,columns);
    indices.push(a,b,a+count,b,b+count,a+count, c,c+count,d,d,c+count,d+count);
  }
  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute('position', new THREE.Float32BufferAttribute(positions, 3));
  geometry.setAttribute('color', new THREE.Float32BufferAttribute(colors, 3));
  geometry.setIndex(indices);
  geometry.computeVertexNormals();
  batch.add(geometry);
}

function cacaoArmor(root) {
  const body = root.getObjectByName('plant-body');
  const pod = [-.025, 1.02, .08, .51, .75, .38, 10, .10];
  // The pointed forehead is like a fresh split shell, above its furrowed brows.
  const crown = new Batch(body, [-.025, 1.48, .16], [-.42, 0, 0]);
  podPlate(crown, pod, 0, 1.12, 1.34, 1.76, 0xaf5d32, 0xe2aa5d, .10);
  crown.finish();

  // Armored chest keeps the eyes and snarling mouth clearly visible.
  const breast = new Batch(body, [-.025, .76, .25], [.36, 0, 0]);
  podPlate(breast, pod, 0, 1.03, .41, .93, 0xb66539, 0xe1aa61, .10);
  breast.finish();

  for (const side of [-1, 1]) {
    const wing = new Batch(body, [side*.32, 1.06, .08], [0, side*.48, 0]);
    podPlate(wing, pod, side*1.17, .49, .79, 1.62, 0xad5c34, 0xeab366, .14, -side*.18);
    podPlate(wing, pod, side*1.92, .49, .46, 1.65, 0x985130, 0xd59955, .12, side*.08);
    wing.finish();

    const fist = new Batch(body, [side*.57, .65, .24], [0, side*.55, 0]);
    const small = [side*.57, .63, .24, .18, .29, .16, 7, .08];
    podPlate(fist, small, side*1.45, .97, .375, .902, 0x9c643b, 0xd3ad62, .09, side*.17);
    podPlate(fist, small, side*2.95, .65, .395, .86, 0x637a3a, 0xb0b66a, .065);
    fist.finish();
  }

  const back = new Batch(body, [-.025, 1.06, -.29], [.24, 0, 0]);
  podPlate(back, pod, Math.PI, .72, .35, 1.70, 0xae6037, 0xe8b875, .15);
  back.finish();
}

// The spin mechanism retracts. In its place a single wide pod compresses the
// seeds before the burst; its bracts curve back over the roots of the weapon.
function cacaoBurst(root) {
  const body = root.getObjectByName('weapon-body');
  baseOnly(body.getObjectByName('rotor'));
  const form = new Batch(body, [0, .03, -.185]);
  const centerY = .03;
  form.rod([0,centerY,-.173], [0,centerY,-.258], .112, 0x89502d, .123);
  form.rod([0,centerY,-.242], [0,centerY,-.379], .115, 0xb5753c, .086);
  form.rod([0,centerY,-.372], [0,centerY,-.438], .086, 0x925735, .074);
  // A dark seed chamber and flared lip, flush with the unchanged muzzle.
  form.rod([0,centerY,-.436], [0,centerY,-.444], .054, 0x4c3224);
  form.ring([0,centerY,-.443], Z, .063, .012, 0xe0ad62);
  form.ring([0,centerY,-.414], Z, .081, .009, 0x73452f);
  for (let i = 0; i < 8; i++) {
    const a = i * TAU / 8;
    const x = Math.sin(a), y = Math.cos(a);
    form.tube([[x*.136,centerY+y*.136,-.193],
      [x*.137,centerY+y*.137,-.261], [x*.112,centerY+y*.112,-.352],
      [x*.074,centerY+y*.074,-.424]], .011, i%2 ? 0xd39853 : 0xe0b475, 10);
  }
  form.finish();

  // Side bracts extend rearwards from the compression chamber without
  // obstructing the central sightline or changing its origin.
  for (const s of [-1,1]) {
    const shield = new Batch(body, [s*.09,.024,-.18], [0,s*.60,0]);
    for (const [y,shade,light] of [[-.006,0x6b7739,0xb9be6d], [.065,0x824c2c,0xd6a55a]]) {
      const start=V(s*.085,y,-.305), middle=V(s*.191,y+.005,-.077);
      const end=V(s*.101,y-.035,.075);
      bract(shield,start,middle,end,V(s,0,0),.062,.037,shade,light);
    }
    shield.finish();
  }
}

// A swept fleshy bract with a raised central vein and a thin closed rim.
function bract(batch, start, middle, end, normal, width, rise, paint, vein) {
  const path = new THREE.QuadraticBezierCurve3(start,middle,end);
  const rows = 16, columns = 10;
  const positions=[], colors=[], indices=[];
  const a = new THREE.Color(paint), b = new THREE.Color(vein);
  const count=(rows+1)*(columns+1);
  for(let layer=0;layer<2;layer++) for(let i=0;i<=rows;i++) {
    const t=i/rows, center=path.getPoint(t);
    const across=path.getTangent(t).cross(normal).normalize();
    const up=across.clone().cross(path.getTangent(t)).normalize();
    const shape=Math.max(.025,Math.pow(Math.sin(t*Math.PI),.77));
    for(let j=0;j<=columns;j++) {
      const x=2*j/columns-1, ridge=Math.pow(1-Math.abs(x),3);
      const p=center.clone().addScaledVector(across,x*width*shape)
        .addScaledVector(up, layer===0 ? (rise*(1-x*x)+rise*.3*ridge)*shape : -.009*shape);
      const color=a.clone().lerp(b, layer===0 ? ridge*.76+.07 : .08);
      positions.push(...p.toArray());
      colors.push(color.r,color.g,color.b);
    }
  }
  for(let i=0;i<rows;i++) for(let j=0;j<columns;j++) {
    const a=i*(columns+1)+j,b=a+1,c=a+columns+1,d=c+1;
    indices.push(a,c,b,b,c,d, a+count,b+count,c+count,b+count,d+count,c+count);
  }
  for(let i=0;i<rows;i++) for(const j of [0,columns]) {
    const a=i*(columns+1)+j,b=a+columns+1;
    if(j===0) indices.push(a,a+count,b,b,a+count,b+count);
    else indices.push(a,b,a+count,b,b+count,a+count);
  }
  for(const i of [0,rows]) for(let j=0;j<columns;j++) {
    const a=i*(columns+1)+j,b=a+1;
    if(i===0) indices.push(a,b,a+count,b,b+count,a+count);
    else indices.push(a,a+count,b,b,a+count,b+count);
  }
  for(let i=0;i<indices.length;i+=3) {
    [indices[i+1],indices[i+2]]=[indices[i+2],indices[i+1]];
  }
  const geometry=new THREE.BufferGeometry();
  geometry.setAttribute('position',new THREE.Float32BufferAttribute(positions,3));
  geometry.setAttribute('color',new THREE.Float32BufferAttribute(colors,3));
  geometry.setIndex(indices);
  geometry.computeVertexNormals();
  batch.add(geometry);
}

// Dial glass is represented by its darkened inset and luminous graduated
// face. The pointer and contrasting arc remain legible at character scale.
function gauge(batch, center, axis, radius) {
  const front=V(...center), normal=V(...axis).normalize();
  const horizontal=Y.clone().cross(normal).normalize();
  const vertical=normal.clone().cross(horizontal).normalize();
  const point=(x,y,depth=0)=>front.clone()
    .addScaledVector(horizontal,x).addScaledVector(vertical,y)
    .addScaledVector(normal,depth).toArray();
  batch.rod(point(0,0,-radius*.50),point(0,0,.001),radius*.98,metal.iron,radius,18);
  batch.rod(point(0,0,0),point(0,0,radius*.07),radius*.81,metal.dark,radius*.81,24);
  batch.ring(point(0,0,radius*.04),normal,radius*.89,radius*.11,metal.brass);
  batch.rod(point(0,0,radius*.07),point(0,0,radius*.105),radius*.72,metal.paper,radius*.72,24);
  for(let i=0;i<9;i++) {
    const angle=-Math.PI*.70+i*Math.PI*1.4/8;
    const sine=Math.sin(angle), cosine=Math.cos(angle);
    batch.rod(point(sine*radius*.61,cosine*radius*.61,radius*.12),
      point(sine*radius*.47,cosine*radius*.47,radius*.12),
      radius*.026,i>=6 ? metal.warning : metal.dark,radius*.026,6);
  }
  batch.rod(point(-radius*.12,-radius*.11,radius*.16),
    point(radius*.42,radius*.35,radius*.16),radius*.042,metal.warning,radius*.016,7);
  batch.ball(point(0,0,radius*.155),[radius*.075,radius*.075,radius*.075],metal.dark);
}

function pressureActor(root) {
  const torso=root.getObjectByName('body');
  const head=root.getObjectByName('head');

  // A brass optical monocle drops over the right eye during aiming.
  // The other eye and the asymmetrical grin retain their original shapes.
  const optical=new Batch(head,[.15,.26,.257],[-.70,0,0]);
  const center=V(.136,.185,.346), normal=V(.15,.015,1).normalize();
  const socket=center.clone().addScaledVector(normal,-.057);
  optical.rod(socket.toArray(),center.toArray(),.094,metal.iron,.105,20);
  optical.ring(center.toArray(),normal,.092,.014,metal.brass);
  optical.rod(center.clone().addScaledVector(normal,.002).toArray(),
    center.clone().addScaledVector(normal,.012).toArray(),.075,metal.dark,.075,24);
  optical.rod(center.clone().addScaledVector(normal,.012).toArray(),
    center.clone().addScaledVector(normal,.016).toArray(),.061,metal.teal,.061,24);
  optical.ring(center.clone().addScaledVector(normal,.015).toArray(),normal,.067,.0025,metal.teal,true);
  const eye=center.clone().addScaledVector(normal,.022);
  optical.ball([eye.x-.010,eye.y-.003,eye.z],[.031,.041,.015],0xe8c876);
  optical.ball([eye.x-.012,eye.y-.004,eye.z+.013],[.015,.024,.008],metal.dark);
  optical.ball([eye.x-.018,eye.y+.014,eye.z+.019],[.006,.008,.004],0xfff3d3);
  optical.tube([[.22,.24,.31],[.28,.275,.246],[.32,.308,.162],[.317,.342,.075]],
    .013,metal.copper,12);
  optical.ball([.316,.344,.075],[.030,.028,.032],metal.brass);
  optical.finish();

  const chest=new Batch(torso,[0,1.14,.235]);
  gauge(chest,[0,1.185,.288],[0,0,1],.098);
  for(const s of [-1,1]) {
    chest.tube([[s*.065,1.112,.262],[s*.115,1.072,.245],
      [s*.119,1.013,.244],[s*.085,.977,.232]],.012,metal.copper,10);
    chest.rod([s*.085,.958,.228],[s*.085,.99,.235],.020,metal.iron,.02,10);
  }
  chest.finish();

  // Auxiliary cooling cylinders are bolted to the sides of the existing
  // boiler, with copper manifolds tied into its original upper and lower bands.
  const cooler=new Batch(torso,[0,1.13,-.38]);
  for(const s of [-1,1]) {
    const x=s*.231,z=-.371;
    cooler.rod([x,.89,z],[x,1.37,z],.058,metal.blue,.065,12);
    for(const y of [.963,1.04,1.12,1.20,1.28]) {
      cooler.rod([x,y-.016,z],[x,y+.016,z],.092,metal.iron,.092,12);
      cooler.ring([x,y+.013,z],Y,.088,.006,metal.steel);
    }
    cooler.rod([x,.883,z],[x,.935,z],.070,metal.bronze,.070,12);
    cooler.rod([x,1.34,z],[x,1.389,z],.073,metal.brass,.050,12);
    cooler.tube([[x,1.389,z],[s*.236,1.43,-.39],[s*.155,1.425,-.38],
      [s*.115,1.344,-.30]],.025,metal.copper);
    cooler.tube([[x,.885,z],[s*.223,.855,-.36],[s*.138,.858,-.32],
      [s*.106,.93,-.27]],.024,metal.copper);
  }
  gauge(cooler,[0,1.206,-.477],[0,0,-1],.112);
  const rear=V(0,0,-1);
  cooler.rod([0,1.003,-.438],[0,1.003,-.50],.024,metal.bronze,.024,12);
  cooler.ring([0,1.003,-.508],rear,.045,.009,metal.brass);
  for(let i=0;i<3;i++) {
    const a=i*TAU/3;
    cooler.rod([0,1.003,-.509],
      [.04*Math.sin(a),1.003+.04*Math.cos(a),-.509],.007,metal.brass);
  }
  cooler.finish();

  // The default rifle body and grip are retained. Only the forward steam
  // barrel triangles are moved to a reversible animation group.
  const fore=root.getObjectByName('rightFore');
  const source=fore.geometry, pos=source.attributes.position;
  const color=source.attributes.color;
  const stockColor=new THREE.Color(0x564f50);
  const barrel=[],grip=[];
  for(let i=0;i<source.index.count;i+=3) {
    const triangle=[source.index.getX(i),source.index.getX(i+1),source.index.getX(i+2)];
    const first=triangle[0];
    const stock=Math.abs(color.getX(first)-stockColor.r)<.0001 &&
      Math.abs(color.getY(first)-stockColor.g)<.0001 &&
      Math.abs(color.getZ(first)-stockColor.b)<.0001;
    const forward=triangle.every(v=>pos.getZ(v)>.22);
    (forward&&!stock?barrel:grip).push(...triangle);
  }
  fore.geometry=indexedSubset(source,grip);
  const original=new THREE.Mesh(indexedSubset(source,barrel),fore.material);
  fore.add(original);
  baseOnly(original);
  const rifle=new Batch(fore,[-.018,-.175,.255]);
  rivetRifle(rifle,[-.018,-.175,.255],1,1.16);
  rifle.finish();
}

function indexedSubset(source, indices) {
  const data={ position:[], normal:[], color:[] };
  const remap=new Map(), result=[];
  for(const original of indices) {
    if(!remap.has(original)) {
      remap.set(original,remap.size);
      for(const name of Object.keys(data)) {
        const attribute=source.attributes[name];
        data[name].push(attribute.getX(original),attribute.getY(original),attribute.getZ(original));
      }
    }
    result.push(remap.get(original));
  }
  const geometry=new THREE.BufferGeometry();
  for(const [name,points] of Object.entries(data)) {
    geometry.setAttribute(name,new THREE.Float32BufferAttribute(points,3));
  }
  geometry.setIndex(result);
  return geometry;
}

// A narrower, centrally aligned pressure rifle. Positive distance is forward,
// so the same construction can follow the mirrored FPS and world weapon axes.
function rivetRifle(batch,origin,direction,scale=1) {
  const point=(x,y,z)=>[origin[0]+x*scale,origin[1]+y*scale,origin[2]+z*scale*direction];
  const barrel=(x,y,a,b,r,paint,end=r,sides=14)=>
    batch.rod(point(x,y,a),point(x,y,b),r*scale,paint,end*scale,sides);
  const ring=(x,y,z,r,thick,paint)=>
    batch.ring(point(x,y,z),Z,r*scale,thick*scale,paint);
  const box=(x,y,z,w,h,d,paint)=>
    batch.box(point(x,y,z),[w*scale,h*scale,d*scale],paint);
  const pipe=(coords,r,paint)=>batch.tube(coords.map(p=>point(...p)),r*scale,paint);
  // Pressure receiver, long centered bore and brass muzzle collar.
  barrel(0,0,-.035,.126,.081,metal.iron,.070,12);
  barrel(0,0,.095,.477,.035,metal.blue,.033);
  barrel(0,0,.423,.492,.047,metal.bronze,.046,16);
  ring(0,0,.485,.047,.008,metal.brass);
  barrel(0,0,.483,.497,.027,metal.dark,.027,18);
  ring(0,0,.494,.031,.005,metal.steel);
  // Cooling jacket is open between the fins, exposing the slender barrel.
  for(let i=0;i<5;i++){
    const z=.147+.042*i;
    barrel(0,0,z,z+.018,.064,metal.iron,.064,12);
    ring(0,0,z+.015,.061,.006,metal.steel);
  }
  barrel(0,-.063,.042,.318,.043,metal.bronze,.038,12);
  for(const z of [.074,.28])barrel(0,-.063,z,z+.02,.047,metal.brass,.047,12);
  for(const side of [-1,1]){
    const x=side*.064;
    box(x,.012,.019,.035,.115,.118,metal.iron);
    box(side*.084,.014,.019,.010,.075,.084,metal.bronze);
    for(let j=0;j<3;j++)box(side*.091,.014,-.006+.025*j,.009,.041,.009,metal.dark);
    pipe([[side*.067,-.062,.255],[side*.083,-.043,.185],
      [side*.078,.036,.10],[side*.068,.039,.047]],.010,metal.copper);
    barrel(side*.056,.031,.062,.123,.021,metal.brass,.018,12);
  }
  // Backward-angled pressure dials on both sides are visible to its operator.
  for(const side of [-1,1]) {
    const axis=[side*.85,.13,-direction*.48];
    gauge(batch,point(side*.103,.032,-.023),axis,.046*scale);
  }

  // Iron sights stay lower than the twin-barrel sight in the initial stance.
  box(0,.085,.038,.034,.030,.068,metal.dark);
  for(const x of [-.019,.019])box(x,.109,.018,.009,.032,.021,metal.dark);
  box(0,.058,.445,.030,.046,.049,metal.iron);
  box(0,.091,.449,.015,.031,.023,metal.brass);
}

function pressureWeapon(root) {
  const body=root.getObjectByName('weapon-body');
  for(const name of ['steam-barrels','steam-shells','steam-needle','steam-valve']) {
    baseOnly(body.getObjectByName(name));
  }
  const rifle=new Batch(body,[0,.06,-.145]);
  rivetRifle(rifle,[0,.06,-.145],-1);
  rifle.finish();
}

export function addStance(actor,id,kind) {
  if(id==='cacau'&&kind==='plant') cacaoArmor(actor.root);
  if(id==='cacau'&&kind==='weapon') cacaoBurst(actor.root);
  if(id==='maquinista'&&kind==='zombie') pressureActor(actor.root);
  if(id==='maquinista'&&kind==='undead') pressureWeapon(actor.root);
}
