// Secondary and final forms for the four captains of A Maré Roxa. The
// expansions live on the original pivots. Their sculpted coordinates are
// local to the expanding piece, so the same geometry can unfurl in the rig.
function bossForm(actor, parent, stage, at, fold, glow, draw) {
  const group = new THREE.Group();
  group.name = 'form-' + stage;
  group.position.set(...at);
  group.userData.fold = fold;
  const solid = new Sculpture();
  const light = new Sculpture();
  draw(solid, light);
  if (solid.geometries.length) group.add(new THREE.Mesh(solid.finish(), normalMaterial));
  if (light.geometries.length) {
    const material = new THREE.MeshStandardMaterial({
      vertexColors: true, roughness: .56,
      emissive: glow, emissiveIntensity: stage === 2 ? .5 : .29,
    });
    group.add(new THREE.Mesh(light.finish(), material));
  }
  actor.root.getObjectByName(parent).add(group);
}

// Admiral's salvaged bronze gun. The mouth is open, with a well behind the
// outer hoop, so it reads as artillery even when facing the player.
function abyssalGun(p, light) {
  const bronze = 0xa67c54, gold = 0xedbe64, iron = 0x3c4359;
  p.poly(0x51435b,0,-.08,-.16,[[-.15,.1],[.15,.1],[.19,-.12],[.11,-.24],[-.11,-.24],[-.19,-.12]],.27,.025);
  p.cyl(iron,0,0,-.20,.16,.14,.16,Math.PI/2,0,12);
  p.ball(bronze,0,0,-.325,.13,.13,.10);
  p.add(new THREE.CylinderGeometry(.141,.123,.61,12,1,true),iron,0,0,.115,Math.PI/2);
  for (const [z,r] of [[-.12,.145],[.12,.158]]) {
    p.cyl(bronze,0,0,z-.017,r,r,.057,Math.PI/2,0,12);
  }
  // Longitudinal casting seams and the paired trunnions meet the barrel cradle.
  for(const side of [-1,1]){
    p.rod(0x56606b,[side*.122,-.021,-.082],[side*.139,-.021,.270],.013,.011,6);
    p.cyl(0x685a56,side*.147,-.010,.12,.062,.062,.033,0,Math.PI/2,10);
    p.cyl(gold,side*.165,-.010,.12,.041,.041,.018,0,Math.PI/2,8);
    p.cyl(iron,side*.177,-.010,.12,.017,.017,.010,0,Math.PI/2,6);
  }
  // Last sleeve has a flared lip with an annular face.
  p.add(new THREE.CylinderGeometry(.17,.132,.095,12,1,true),bronze,0,0,.397,Math.PI/2);
  p.add(new THREE.CylinderGeometry(.106,.116,.107,12,1,true),0x342d42,0,0,.393,Math.PI/2);
  p.add(new THREE.RingGeometry(.106,.170,12),gold,0,0,.446);
  p.ring(0xc29256,0,0,.449,.166,.014);
  p.cyl(0x25283c,0,0,.340,.121,.121,.008,Math.PI/2);
  light.ring(0x73e3ce,0,0,.353,.092,.011);
  for (let i=0;i<6;i++) {
    const angle = TAU*i/6;
    p.ball(gold,.122*Math.cos(angle),.122*Math.sin(angle),.455,.014);
  }
}

function abyssalForms(actor) {
  const gold = 0xe5b663, brass = 0x977651;
  for (const s of [-1,1]) {
    // Tattered fleet colours and engraved brass on the shoulders.
    bossForm(actor,'upper',1,[s*.46,.56,-.31],[0,s*.65,-s*.60],0x7fd4c6,(p,light)=>{
      const top=[s*.25,.95,-.05];
      p.ball(brass,0,0,0,.09,.09,.09);
      p.rod(0x766252,[0,0,0],top,.024,.018,8);
      p.ball(gold,...top,.048);
      p.rod(gold,[s*.245,.87,-.055],[s*.57,.87,-.055],.019);
      const flag = [[0,0],[.34,0],[.30,-.25],[.39,-.57],[.21,-.47],[.13,-.60],[-.01,-.43]]
        .map(([x,y])=>[s*x,y]);
      p.poly(0x903967,s*.245,.86,-.065,flag,.038,.012,0,-s*.13);
      p.poly(0xc66a97,s*.247,.86,-.025,[[0,-.032],[s*.30,-.032],[s*.275,-.10],[0,-.10]],.016,.004,0,-s*.13);
      p.tube(gold,[[s*.25,.827,-.016],[s*.53,.827,-.053],
        [s*.51,.58,-.054],[s*.60,.33,-.067]],.013,8);
      // Retaining eyes sewn into the hoist edge and laced to the spar.
      for(const y of [.805,.73,.65]){
        p.ring(0xaa8857,s*.262,y,-.023,.020,.006);
        p.tube(0xc5ae86,[[s*.243,y,-.011],[s*.229,y+.013,-.066],
          [s*.252,y+.024,-.090]],.008,5);
      }
      p.ring(gold,s*.405,.63,-.012,.067,.011);
      p.poly(gold,s*.405,.63,.006,[[0,.098],[.018,.015],[.060,0],[.018,-.015],[0,-.098],[-.018,-.015],[-.060,0],[-.018,.015]],.015,.003);
      light.gem(0xaee0c6,s*.405,.63,.020,.025,.035,.013);
    });
    bossForm(actor,s===1?'right':'left',1,[s*.105,.018,-.005],[0,0,-s*.65],0x56cdac,(p,light)=>{
      p.ball(0x4a3c60,0,.015,0,.215,.132,.207);
      p.ball(brass,0,.093,0,.209,.071,.203);
      p.ring(gold,0,.078,0,.183,.021,Math.PI/2);
      for (let i=0;i<4;i++) {
        const x=s*(-.096+i*.063);
        p.rod(gold,[x,.059,.162],[x+s*.018,-.065,.192],.015,.010,7);
      }
      light.gem(0x8ee4c5,s*.08,.095,.193,.046,.034,.018);
    });
    // Broadside guns sit above and behind the shoulder joints. The pennants
    // remain aloft above each mount.
    bossForm(actor,'upper',2,[s*.76,.96,-.13],[0,s*1.12,-s*.36],0x42dabd,(p,light)=>{
      p.rod(0x55465f,[-s*.28,-.35,-.16],[0,-.05,-.16],.075,.09,8);
      p.ring(gold,0,-.03,-.15,.12,.024,Math.PI/2);
      abyssalGun(p,light);
    });
  }
}

function scrapForms(actor) {
  const steel = 0x91a3a4, plate = 0x62707a, iron=0x414a56;
  for (const s of [-1,1]) {
    // Thick segmented armour over the outer chest and shoulders, with
    // heating elements visible through clean breaks in the metal.
    bossForm(actor,'upper',1,[s*.34,.35,.36],[0,-s*.40,s*.25],0xff7430,(p,light)=>{
      p.poly(iron,0,0,0,[[-.22,.22],[.18,.22],[.26,.08],[.20,-.20],[-.16,-.21],[-.22,-.10]],.070,.018);
      for (let i=0;i<3;i++) {
        const y = .145-i*.14;
        p.poly(i===0?steel:plate,0,y,.064,[[-.18,.049],[.16,.052],[.205,-.039],[-.135,-.045]],.070,.016);
        if (i<2) light.box(0xffa34d,.017,y-.074,.098,.27,.018,.022);
      }
      for (const x of [-.16,.16]) p.cyl(0xe7b274,x,.157,.126,.025,.025,.018,Math.PI/2,0,6);
    });
    bossForm(actor,s===1?'right':'left',1,[s*.165,.013,0],[0,0,-s*.38],0xff7430,(p,light)=>{
      const shape=[[-.15,-.13],[-.17,.09],[-.08,.21],[.10,.20],[.26,.09],[.27,-.08],[.16,-.19]]
        .map(([x,y])=>[s*x,y]);
      p.poly(iron,0,0,0,shape,.38,.025);
      p.poly(steel,0,0,.203,shape.map(([x,y])=>[.84*x,.84*y]),.055,.017);
      p.poly(0xcf8c44,0,0,.245,[[s*.045,.126],[s*.11,.126],[s*.22,.033],[s*.215,-.026]],.025,.007);
      for(const x of [-.13,.16])p.rod(0x9da8a8,[s*x,.03,.233],[s*x,-.056,.244],.009,.009,6);
      for(const y of [-.05,0,.05]) light.box(0xffa849,-s*.045,y,.240,.11,.020,.018);
      for(const [x,y] of [[-.095,.09],[.147,-.093]]) p.cyl(iron,s*x,y,.249,.030,.030,.019,Math.PI/2,0,6);
    });
    // Overclocked thrusters have visible heat exchangers, fins and a
    // recessed exhaust. They are firmly attached to the chassis.
    bossForm(actor,'upper',2,[s*.68,.36,-.39],[.7,0,-s*.60],0xff6928,(p,light)=>{
      p.rod(0x707e87,[-s*.20,-.04,.19],[0,.03,0],.105,.10,8);
      p.rod(0x707e87,[-s*.15,.26,.19],[0,.25,0],.080,.10,8);
      p.cyl(iron,0,.25,0,.18,.235,.77,0,-s*.08,10);
      p.cyl(plate,s*.026,.53,0,.18,.205,.22,0,-s*.08,10);
      p.cyl(steel,s*.035,.65,0,.185,.195,.085,0,-s*.08,10);
      p.cyl(0xb78b56,s*.027,.42,0,.206,.214,.075,0,-s*.08,10);
      for(const y of [.47,.585])p.ring(0x4c5963,s*.029,y,0,.190,.009,Math.PI/2,0,-s*.08);
      // Bolt heads on the clamp connect to the upper sleeve.
      for(let i=0;i<4;i++){
        const a=i*TAU/4;
        p.ball(0xd5b17d,s*.028+.209*Math.sin(a),.422,.209*Math.cos(a),.024);
      }
      p.poly(steel,s*.15,.23,0,[[0,-.28],[s*.15,-.25],[s*.21,.31],[s*.07,.31]],.14,.020);
      p.poly(plate,0,.17,.188,[[-.145,.24],[.14,.24],[.12,-.21],[-.12,-.21]],.07,.012);
      for(let i=0;i<5;i++) {
        const y=.32-i*.065;
        p.box(iron,0,y,.235,.225,.041,.017);
        light.box(0xffa444,0,y,.248,.182,.023,.017);
      }
      p.cyl(0x46505b,-s*.025,-.17,0,.21,.272,.18,0,0,12);
      p.ring(0xb08761,-s*.025,-.268,0,.221,.034,Math.PI/2);
      p.cyl(0x2b3540,-s*.025,-.265,0,.192,.192,.010);
      light.ring(0xff8c3c,-s*.025,-.277,0,.151,.024,Math.PI/2);
      light.ball(0xffd587,-s*.025,-.275,0,.080,.014,.080);
      p.cyl(0x844e42,s*.228,.286,-.082,.065,.065,.235,0,0,8);
      p.ring(steel,s*.228,.366,-.082,.059,.013,Math.PI/2);
    });
  }
  bossForm(actor,'upper',2,[0,.32,.435],[.4,0,0],0xff7138,(p,light)=>{
    p.ring(iron,0,0,0,.176,.036);
    p.ring(0xe1ac58,0,0,.031,.187,.023);
    light.ring(0xffa85b,0,0,.043,.149,.019);
    for(let i=0;i<4;i++){
      const a=(i+.5)*TAU/4;
      p.cyl(steel,.183*Math.cos(a),.183*Math.sin(a),.052,.030,.030,.024,Math.PI/2,0,6);
    }
  });
}

// Flat facets on elongated, hexagonal glass prisms. Rings along each
// crystal provide the natural narrowing toward its point and the split
// colours make the surfaces readable without transparency.
function royalCrystal(p, from, to, radius, colors) {
  const vertices=[], uv=[], shades=[];
  const end=V(...to), start=V(...from);
  const length=start.distanceTo(end), sides=6;
  const rings=[[0,.57],[.22,1],[.75,.83],[1,0]];
  const point=(j,i)=>{
    const [y,r]=rings[j], a=(i+.5)*TAU/sides;
    return [Math.sin(a)*r*radius,y*length,Math.cos(a)*r*radius];
  };
  const face=(a,b,c,color)=>{
    vertices.push(...a,...b,...c);
    uv.push(0,0,1,0,1,1);
    shades.push(color,color,color);
  };
  for(let i=0;i<sides;i++) {
    const next=(i+1)%sides;
    for(let ring=0;ring<3;ring++) {
      const color=colors[(i+ring)%colors.length];
      const a=point(ring,i), b=point(ring,next), c=point(ring+1,i);
      face(a,b,c,color);
      if(ring<2) face(b,point(ring+1,next),c,color);
    }
    face([0,0,0],point(0,(i+1)%sides),point(0,i),colors[0]);
  }
  const geometry=new THREE.BufferGeometry();
  geometry.setAttribute('position',new THREE.Float32BufferAttribute(vertices,3));
  geometry.setAttribute('uv',new THREE.Float32BufferAttribute(uv,2));
  geometry.computeVertexNormals();
  geometry.applyQuaternion(new THREE.Quaternion().setFromUnitVectors(V(0,1,0),end.sub(start).normalize()));
  geometry.translate(...from);
  p.add(geometry,colors[0]);
  const attribute=geometry.attributes.color;
  for(let i=0;i<shades.length;i++) {
    const c=new THREE.Color(shades[i]);
    attribute.setXYZ(i,c.r,c.g,c.b);
  }
}

function glassForms(actor) {
  const amethyst=[0x8861bf,0xbda0e3,0xf1b0ee,0xa88cdb,0xd8dfff,0x7049a9];
  const ice=[0x4a85b9,0xa1d9ef,0xd4f7ff,0x77c7e9,0xd4cee9,0x83a4d7];
  const silver=0xe1c2f4;
  // A taller diadem grows behind the existing garnet settings.
  bossForm(actor,'head',1,[0,.47,-.10],[-.55,0,0],0xcaabff,(p,light)=>{
    for(let i=-2;i<=2;i++){
      const x=i*.12, h=.67-.090*Math.abs(i);
      royalCrystal(p,[x,0,0],[x*1.53,h,-.02],.095,amethyst);
      light.gem(0xffdcfb,x,.063,.094,.033,.064,.025,-i*.18);
      for(const sign of [-1,1])p.rod(0xb9a3d2,[x+sign*.048,-.017,.02],
        [x+sign*.064,.116,.035],.012,.010,6);
    }
    p.tube(silver,[[-.26,0,.018],[-.18,-.036,.092],[0,-.062,.13],[.18,-.036,.092],[.26,0,.018]],.016,12);
  });
  for(const s of [-1,1]){
    bossForm(actor,'upper',1,[s*.36,.48,-.18],[.12,s*.5,-s*.7],0xe1a8fa,(p,light)=>{
      royalCrystal(p,[0,0,0],[s*.24,.47,-.10],.124,amethyst);
      royalCrystal(p,[s*.055,-.03,0],[s*.44,.29,-.10],.104,amethyst);
      light.gem(0xf0d3ff,s*.19,.12,.115,.054,.122,.036,-s*.42);
    });
    // The ice fan blooms out from the back as long faceted crystal blades
    // arranged radially, all visible beyond the narrower purple silhouette.
    bossForm(actor,'upper',2,[s*.24,.38,-.275],[.0,s*.9,-s*.8],0x91dfff,(p,light)=>{
      p.ball(0x8d6bbd,0,0,0,.16,.20,.10);
      const rays=[
        [[s*.06,.14,0],[s*.35,1.05,-.16],.125],
        [[s*.17,.07,0],[s*.83,.86,-.20],.145],
        [[s*.19,-.03,0],[s*1.06,.53,-.19],.152],
        [[s*.19,-.16,0],[s*.94,.11,-.15],.132],
        [[s*.15,-.24,0],[s*.61,-.34,-.10],.111],
      ];
      for(const [from,to,radius] of rays) royalCrystal(p,from,to,radius,ice);
      royalCrystal(p,[s*.26,-.01,.067],[s*.68,.34,-.01],.095,amethyst);
      royalCrystal(light,[s*.18,-.07,.10],[s*.40,.20,.09],.045,[0xc8f4ff,0x88daff,0xafd7ff]);
    });
  }
  bossForm(actor,'upper',2,[0,.36,.35],[.5,0,0],0x8fdaff,(p,light)=>{
    // Ice filigree frames the original pendant instead of hiding it.
    for(const s of [-1,1]){
      p.tube(silver,[[0,.20,0],[s*.155,.08,0],[s*.16,-.07,0],[0,-.21,-.04]],.019,9);
      royalCrystal(light,[s*.14,-.03,.018],[s*.225,.065,.016],.032,[0xe7f4ff,0xb9f0ff,0xabeaff]);
    }
  });
}

function lighthouseForms(actor) {
  const copper=0xa0755c, verdigris=0x5d9599, brass=0xd9a45f, rim=0xf2d696;
  // Twin reflector lamps are mounted on the upper harness. They sit high
  // enough to read from the front and leave the forearm torch free.
  for(const s of [-1,1]){
    bossForm(actor,'upper',1,[s*.71,.72,.00],[.70,s*.56,-s*.32],0xffc468,(p,light)=>{
      p.rod(copper,[-s*.14,-.18,-.04],[0,0,-.07],.080,.075,8);
      p.cyl(verdigris,0,0,0,.145,.125,.19,Math.PI/2,0,10);
      p.cyl(copper,0,0,.11,.205,.145,.12,Math.PI/2,0,12);
      p.ring(brass,0,0,.178,.177,.036);
      p.ring(0x547d7f,0,0,.005,.145,.014);
      for(let i=0;i<5;i++){
        const a=i*TAU/5,x=Math.sin(a),y=Math.cos(a);
        p.rod(0x866b55,[x*.141,y*.141,-.045],[x*.177,y*.177,.117],.016,.010,7);
      }
      light.ball(0xffe6aa,0,0,.169,.152,.152,.059);
      for(const r of [.055,.103,.148]){
        const z=.179+.059*Math.sqrt(1-(r/.152)**2);
        p.ring(rim,0,0,z,r,.009);
      }
      p.ball(rim,0,0,.239,.033,.033,.011);
      for(let i=0;i<4;i++){
        const a=TAU*i/4;
        p.cyl(0x795d55,.18*Math.sin(a),.18*Math.cos(a),.204,.019,.019,.014,Math.PI/2,0,6);
      }
    });
    // Hinged, curved brass mirrors flare out like a lighthouse's storm
    // shutters. Their wide scalloped edges surround the existing lamps.
    bossForm(actor,'upper',2,[s*.52,.76,-.23],[.25,s*1.2,-s*.8],0xffd282,(p,light)=>{
      const profile=[[0,-.1],[.25,-.22],[.49,-.12],[.64,.15],[.56,.43],[.32,.55],[.08,.33]]
        .map(([x,y])=>[s*x,y]);
      p.poly(verdigris,0,.055,0,profile,.055,.022,0,-s*.31);
      p.poly(brass,s*.026,.055,.040,profile.map(([x,y])=>[x*.90,y*.90]),.032,.012,0,-s*.31);
      const edge=profile.map(([x,y])=>[x, y+.055, .05+x*s*.32]);
      p.tube(copper,[...edge,edge[0]],.017,14);
      for(let i=0;i<3;i++){
        const y=.01+i*.135;
        p.rod(rim,[s*.10,y,.106],[s*(.53-.025*i),y+.05,.235],.013,.010,6);
      }
      light.ring(0xffe3a0,s*.31,.16,.162,.078,.013,0,-s*.31);
      p.ball(copper,0,0,0,.089,.075,.083);
    });
  }
  // The crown of the lighthouse opens into a bigger Fresnel lens. It turns
  // on the original beacon pivot and clears the lower hat and the face.
  bossForm(actor,'beacon',2,[0,.01,.15],[.9,0,0],0xffd487,(p,light)=>{
    p.add(new THREE.CylinderGeometry(.30,.169,.12,16,1,true),copper,0,0,.035,Math.PI/2);
    p.ring(verdigris,0,0,.087,.274,.039);
    p.ring(brass,0,0,.110,.264,.023);
    light.ball(0xffe8aa,0,0,.068,.24,.24,.093);
    for(const r of [.080,.135,.190,.234]){
      const z=.079+.093*Math.sqrt(1-(r/.24)**2);
      p.ring(rim,0,0,z,r,.014);
    }
    light.ball(0xfff1bf,0,0,.166,.061,.061,.015);
    for(let i=0;i<8;i++){
      const a=i*TAU/8;
      p.ball(0xb48c5f,.278*Math.sin(a),.278*Math.cos(a),.117,.024,.024,.015);
    }
  });
}

export function addBossForms(actor,id) {
  switch(id){
    case 'almirante': abyssalForms(actor); break;
    case 'sucata': scrapForms(actor); break;
    case 'matriarca': glassForms(actor); break;
    case 'faroleiro': lighthouseForms(actor); break;
  }
}
