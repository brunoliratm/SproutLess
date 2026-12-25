/* Hand-built first-person weapons, each with a moving mechanism and
 * hands anchored to their grip or loading action.
 */
Object.assign(appearance,{
  apicultor:{skin:0x83a89b,shade:0x4d796f,coat:0xf0d29a,cuff:0xd0a071,button:0xc89142,glove:0xc0a07b},
  maquinista:{skin:0x688eaa,shade:0x465f84,coat:0x415d78,cuff:0x91a9ac,button:0xedb76c},
  ferreiro:{skin:0x69978e,shade:0x3b6f69,coat:0x67545b,cuff:0x94735a,button:0xe6a45a,glove:0x574a43},
  arqueiro:{skin:0x83ad9e,shade:0x456e72,coat:0x4a675d,cuff:0xbaa370,button:0xdaa86a},
  medico:{skin:0x8aa7b4,shade:0x586c9c,coat:0xd2cfbd,cuff:0x7acbb4,button:0x638b86},
  cartografo:{skin:0x75a4ab,shade:0x476e88,coat:0xc3af7d,cuff:0x4f8f95,button:0xe1bd77},
  ninja:{skin:0x4b999b,shade:0x31546e,coat:0x302d51,cuff:0xc969d4,button:0xc969d4,glove:0x302640},
});
Object.assign(poses,{
  // Shoulder rifle, waist-held launchers, single hand and an upright stave.
  cuspidor:[.364,-.360,-.764,.384,-.135,.095],
  mergulhador:[.298,-.272,-.777,.344,.018,.039],
  geada:[.488,-.228,-.754,.341,-.342,.107],
  bomba:[.430,-.367,-.828,.605,.205,.154],
  apicultor:[.399,-.216,-.836,.381,-.279,.043],
  maquinista:[.274,-.367,-.813,.284,.025,.133],
  ferreiro:[.435,-.325,-.815,.45,.10,.08],
  arqueiro:[.414,-.295,-.852,.366,-.202,.044],
  medico:[.344,-.331,-.75,.393,-.079,.082],
  cartografo:[.420,-.325,-.77,.42,.048,.10],
});

function hexOutline(r){
  return Array.from({length:6},(_,i)=>[Math.sin(i*PI/3)*r,Math.cos(i*PI/3)*r]);
}
function hiveWeapon(b,p){
  b.add('body',m=>{
    m.rod(0x956c43,[0,-.013,.228],[0,.015,-.265],.083,.092);
    m.box(0x684b3d,0,-.002,.124,.163,.114,.20);
    m.cyl(0x89633e,0,.055,-.101,.134,.132,.29,PI/2,0,0,'normal',14);
    for(const z of [-.25,.05]){
      m.cyl(BRASS,0,.055,z,.143,.143,.042,PI/2,0,0,'metal',12);
      m.ring(GOLD,0,.055,z-.018,.137,.009,0,0,0,'metal');
    }
    for(let i=0;i<6;i++){
      const a=i*PI/3;
      const x=Math.sin(a)*.120,y=.055+Math.cos(a)*.120;
      m.box(0xb68d4f,x,y,-.098,.123,.025,.234,0,0,-a,'metal');
      for(let j=0;j<2;j++){
        const z=-.16+j*.14;
        m.poly(0xf0b74c,x*1.12,.055+(y-.055)*1.12,z,hexOutline(.052),.025,.006,-PI/2,0,-a,'metal');
      }
    }
    m.lathe(0x907050,0,.055,0,[[.079,-.51],[.095,-.49],[.112,-.39],[.072,-.27],[.076,-.23]],'metal');
    m.cyl(INK,0,.055,-.51,.062,.062,.026,PI/2);
    m.ring(GOLD,0,.055,-.516,.080,.012,0,0,0,'metal');
    m.ring(0xa6a19a,0,.055,-.482,.091,.009,0,0,0,'metal');
    for(const side of [-1,1])for(const z of [-.227,.03])rivet(m,side*.138,.055,z,GOLD,.011,false,side);
    grip(m,0,-.08,.093,0x8c6642);triggerGuard(m,.05);
    triggerHand(m,p,{x:.031,y:-.109,z:.11});
  });
  b.add('support',m=>supportHand(m,p,{x:-.065,y:-.090,z:-.245,round:.077}),[-.065,-.09,-.245]);
  b.add('hive-chamber',m=>{
    for(let i=0;i<6;i++){
      const a=i*PI/3,x=Math.sin(a)*.073,y=.055+Math.cos(a)*.073;
      m.rod(0xe5aa45,[x,y,-.225],[x,y,.045],.032,.032,'fuse');
      m.ball(0xffd895,x,y,-.232,.033,.033,.019,0,0,0,'fuse');
      m.ring(BRASS,x,y,-.237,.034,.006,0,0,0,'metal');
    }
    m.cyl(GOLD,0,.055,-.231,.063,.063,.032,PI/2,0,0,'metal');
  },[0,.055,-.105]);
  b.add('hive-lid',m=>{
    m.ring(BRASS,0,.055,.085,.132,.023,0,0,0,'metal');
    m.poly(0xbf925b,0,.055,.093,hexOutline(.13),.028,.009,0,0,0,'metal');
    m.ring(GOLD,0,.055,.118,.068,.013,0,0,0,'metal');
    m.box(0x8b6845,.105,.082,.111,.075,.085,.035,0,0,-.45,'metal');
  },[-.13,.055,.075]);
  b.add('honey-drop',m=>{
    m.ball(0xffc54e,0,.055,-.535,.034,.038,.05,0,0,0,'fuse');
    m.ball(0xffecc1,-.012,.069,-.558,.013,.014,.013);
  },[0,.055,-.532]);
  return [0,.055,-.584];
}
function locomotiveWeapon(b,p){
  b.add('body',m=>{
    m.poly(0x815b42,0,-.031,.100,[[-.26,.012],[-.19,.061],[.23,.061],[.36,.016],[.33,-.08],[-.09,-.063],[-.23,-.13]],.154,.026,0,PI/2);
    m.box(IRON,0,.036,-.038,.185,.145,.227);
    m.box(0xb6b4a1,0,.112,-.055,.168,.033,.209,0,0,0,'metal');
    for(const s of [-1,1]){
      m.box(0x74868a,s*.091,.030,-.04,.023,.099,.18);
      for(const z of [-.101,.016])rivet(m,s*.104,.026,z,GOLD,.013,false,s);
    }
    m.cyl(0x586f7b,0,.038,.093,.074,.074,.098,PI/2,0,0,'metal');
    grip(m,0,-.068,.114,0x805541);triggerGuard(m,.081);
    triggerHand(m,p,{x:.033,y:-.102,z:.121});
  });
  b.add('support',m=>supportHand(m,p,{x:-.048,y:-.092,z:-.28,round:.066}),[-.048,-.092,-.28]);
  b.add('steam-barrels',m=>{
    for(const side of [-1,1]){
      const x=side*.062;
      m.lathe(0x7c919b,x,.060,0,[[.057,-.618],[.062,-.593],[.055,-.155],[.076,-.136],[.076,-.107]],'metal');
      m.cyl(0x27343d,x,.06,-.61,.042,.042,.022,PI/2);
      m.ring(BRASS,x,.060,-.618,.055,.010,0,0,0,'metal');
      for(const z of [-.48,-.24,-.15])collar(m,x,.060,z,.059,.025,0x98958a);
    }
    m.box(0x54666d,0,.147,-.29,.040,.021,.29);
    sight(m,0,.143,-.55);
    m.cyl(0xa6815c,0,-.027,-.35,.079,.079,.30,PI/2,0,0,'metal');
    collar(m,0,-.027,-.228,.081,.033);
    collar(m,0,-.027,-.493,.081,.033);
    for(let i=0;i<5;i++)m.ring(0x6b6257,0,-.027,-.415+i*.032,.079,.008,0,0,0,'metal');
    m.tube(0x8b9a99,[[.063,-.004,-.42],[.121,.031,-.29],[.085,.13,-.21],[.062,.13,-.17]],.015,'metal');
    m.tube(BRASS,[[-.063,-.004,-.42],[-.12,.035,-.28],[-.085,.12,-.216]],.016,'metal');
  },[0,.034,-.13]);
  b.add('steam-shells',m=>{
    for(const x of [-.062,.062]){
      m.cyl(0x9f5f4c,x,.06,-.135,.045,.045,.117,PI/2,0,0,'normal',12);
      m.cyl(GOLD,x,.06,-.078,.046,.046,.024,PI/2,0,0,'metal');
    }
  },[0,.06,-.13]);
  b.add('steam-needle',m=>{
    m.ring(BRASS,.112,.087,-.026,.039,.011,0,PI/2,0,'metal');
    m.cyl(0x455866,.111,.087,-.026,.032,.032,.018,0,0,PI/2,'metal');
    m.rod(0xf5c96b,[.127,.087,-.026],[.128,.117,-.04],.004,.003,'fuse');
  },[.112,.087,-.026]);
  b.add('steam-valve',m=>{
    m.cyl(STEEL,0,.135,-.076,.018,.027,.074,0,0,0,'metal');
    m.ring(BRASS,0,.182,-.076,.044,.009,-PI/2,0,0,'metal');
    for(let i=0;i<3;i++){const a=i*2*PI/3;m.rod(GOLD,[0,.182,-.076],[.042*Math.cos(a),.183,-.076+.042*Math.sin(a)],.007,.007,'metal');}
  },[0,.18,-.076]);
  return [0,.06,-.66];
}
function forgeWeapon(b,p){
  b.add('body',m=>{
    m.box(0x686166,0,.009,-.015,.217,.191,.33);
    m.box(0x3a444c,0,.094,-.043,.195,.047,.348);
    m.box(0xa39173,0,-.060,-.079,.205,.067,.327,0,0,0,'metal');
    for(const s of [-1,1]){
      m.poly(0xa88361,s*.111,.025,-.014,[[-.156,.054],[.135,.058],[.142,-.06],[-.115,-.067]],.024,.008,0,PI/2,0,'metal');
      for(const z of [-.143,-.034,.083])rivet(m,s*.126,.038,z,STEEL,.015,false,s);
      m.tube(0x6b4a3a,[[s*.122,-.032,.116],[s*.137,-.015,.021],[s*.128,.05,-.12],[s*.102,.125,-.16]],.014);
    }
    grip(m,0,-.087,.110,0x6b4d40);triggerGuard(m,.08);
    triggerHand(m,p,{x:.037,y:-.121,z:.117});
    m.cyl(0x525d65,0,.035,-.272,.096,.096,.196,PI/2,0,0,'metal');
    collar(m,0,.035,-.217,.100,.038);
    sight(m,0,.106,-.352);
  });
  b.add('support',m=>supportHand(m,p,{x:-.062,y:-.097,z:-.254,round:.078}),[-.062,-.097,-.254]);
  b.add('forge-piston',m=>{
    m.lathe(STEEL,0,.035,0,[[.062,-.568],[.061,-.509],[.048,-.463],[.045,-.359],[.080,-.35],[.08,-.24]],'metal');
    m.cyl(INK,0,.035,-.564,.046,.046,.012,PI/2);
    collar(m,0,.035,-.554,.069,.035,0xa08764);
    for(const s of [-1,1])m.box(0x46545c,s*.059,.036,-.435,.032,.115,.174);
    for(let i=0;i<5;i++)m.ring(0x9a9e96,0,.035,-.352-i*.023,.064,.008,0,0,0,'metal');
  },[0,.035,-.31]);
  b.add('forge-drum',m=>{
    m.cyl(0x6b6e71,0,.044,-.099,.142,.142,.116,PI/2,0,0,'metal',18);
    m.ring(BRASS,0,.044,-.153,.144,.014,0,0,0,'metal');
    for(let i=0;i<8;i++){
      const a=i*PI/4,x=.099*Math.sin(a),y=.044+.099*Math.cos(a);
      m.cyl(0x44494d,x,y,-.099,.031,.031,.134,PI/2,0,0,'metal',10);
      m.cyl(0xd4a96b,x,y,-.171,.027,.027,.026,PI/2,0,0,'metal',10);
      m.ring(0xe3c88c,x,y,-.184,.024,.005,0,0,0,'metal');
    }
    m.box(0xa4856a,0,.205,-.104,.079,.040,.105,0,0,0,'metal');
  },[0,.044,-.1]);
  b.add('forge-striker',m=>{
    m.box(0x565861,.109,.124,-.035,.075,.096,.152,.08,0,.08,'metal');
    m.rod(BRASS,[.12,.126,.035],[.12,.21,.022],.018,.015,'metal');
    m.ball(STEEL,.12,.213,.019,.029,.024,.024,0,0,0,'metal');
  },[.11,.125,.02]);
  return [0,.035,-.59];
}
function bowWeapon(b,p){
  // A spatial bow: asymmetrical laminated limbs sit vertically around a clear
  // sightline. The grip is in the left hand and the right hand draws an arrow.
  b.add('body',m=>{
    bowRiser(m);
    m.box(0xae8554,0,.033,-.245,.102,.104,.061,.10,0,0,'metal');
    m.box(0xd5b77a,-.047,.045,-.25,.045,.052,.019,.01);
    m.ball(0x6e9f90,-.047,.080,-.269,.015,.014,.012);
    m.tube(0xc5a66d,[[0,.145,-.26],[0,.19,-.286],[0,.23,-.30]],.026,'normal');
    m.tube(0xc5a66d,[[0,-.145,-.26],[0,-.19,-.286],[0,-.23,-.30]],.026,'normal');
  });
  b.add('support',m=>supportHand(m,p,{x:-.027,y:-.074,z:-.25,round:.050}),[-.027,-.074,-.25]);
  for(const side of [-1,1]){
    const upper=side===1,name=upper?'bow-upper':'bow-lower';
    b.add(name,m=>{
      const y=side*.17;
      const points=[[0,y,-.27],[0,side*.27,-.35],[0,side*.41,-.36],[0,side*.52,-.27],[0,side*.59,-.16],[0,side*.64,-.12]];
      bowLimb(m,points);
      m.rod(BRASS,[0,side*.57,-.17],[0,side*.64,-.12],.038,.027,'metal');
      m.ring(0xe0c695,0,side*.610,-.148,.029,.006,PI/2);
      m.ring(0xcdc1a0,0,side*.638,-.119,.032,.006,0,PI/2,0,'metal');
    },[0,side*.17,-.27]);
    b.add(upper?'string-upper':'string-lower',m=>{
      m.rod(0xe9d6aa,[0,side*.638,-.119],[0,.045,.05],.005,.005,'normal',8);
    },[0,side*.638,-.119]);
  }
  b.add('arrow',m=>{
    m.rod(0xbf9565,[0,.045,.082],[0,.045,-.57],.012,.008);
    m.rod(STEEL,[0,.045,-.55],[0,.045,-.675],.035,.002,'metal',4);
    for(let i=0;i<3;i++){
      const a=i*2*PI/3;
      m.poly(i%2?0xe4ba76:0xb2c5ae,0,.045,.045,[[0,.002],[.050,-.008],[.040,.086],[0,.091]],.008,.002,PI/2,0,a);
    }
    m.ring(BRASS,0,.045,.078,.017,.005,0,0,0,'metal');
  },[0,.045,.05]);
  b.add('draw-hand',m=>{
    triggerHand(m,p,{x:.023,y:-.015,z:.09});
  },[.023,-.015,.09]);
  return [0,.045,-.68];
}

function injectorWeapon(b,p){
  // Parallel hollow dart guides sit ahead of two visible reagent chambers.
  // Each plunger moves independently while the housing and both grips stay fixed.
  const jade=0x63f4c6, teal=0x477c79, porcelain=0xd8e9dd;
  b.add('body',m=>{
    m.box(teal,0,.030,-.031,.213,.132,.263,0,0,0,'metal');
    m.box(porcelain,0,.086,-.042,.199,.034,.232);
    m.box(0x4a6268,0,-.043,-.075,.164,.052,.255);
    for(const x of [-.058,.058]){
      m.lathe(STEEL,x,.045,0,[[.027,-.46],[.041,-.46],[.047,-.435],[.041,-.345],[.051,-.322],[.051,-.102]],'metal');
      m.lathe(INK,x,.045,0,[[.019,-.455],[.019,-.385],[.027,-.385],[.027,-.46]],'metal');
      m.ring(0xa9d6cd,x,.045,-.459,.034,.007,0,0,0,'metal');
      m.cyl(0x78c9b1,x,.045,-.236,.046,.046,.161,PI/2,0,0,'normal',18);
      for(const z of [-.312,-.158])m.ring(STEEL,x,.045,z,.048,.008,0,0,0,'metal');
      for(let i=0;i<5;i++){
        const z=-.29+i*.026;
        m.box(teal,x,.092,z,(i%2?.035:.051),.004,.005);
      }
      m.rod(porcelain,[x,.093,-.138],[x,.093,-.058],.009,.009,'normal',8);
    }
    m.box(porcelain,0,.139,-.064,.102,.014,.079);
    m.box(teal,0,.148,-.064,.028,.010,.062);
    m.box(teal,0,.149,-.064,.066,.010,.025);
    for(const side of [-1,1]) {
      m.poly(porcelain,side*.115,.032,-.025,[[-.071,-.044],[.079,-.044],[.087,.048],[-.074,.05]],.013,.004,0,PI/2,0,'metal');
      for(const z of [-.085,.038])rivet(m,side*.126,.034,z,STEEL,.009,false,side);
    }
    grip(m,0,-.081,.077,0x526d70);triggerGuard(m,.039);
    triggerHand(m,p,{x:.028,y:-.111,z:.088});
    sight(m,0,.112,-.357,porcelain);
  });
  b.add('support',m=>supportHand(m,p,{x:-.058,y:-.078,z:-.165,round:.055}),[-.058,-.078,-.165]);
  for(const [name,x] of [['injector-left',-.058],['injector-right',.058]]){
    b.add(name,m=>{
      m.rod(STEEL,[x,.045,-.118],[x,.045,.118],.012,.014,'metal');
      m.cyl(porcelain,x,.045,.12,.029,.029,.027,PI/2,0,0,'metal');
      m.ring(teal,x,.045,.133,.027,.006,0,0,0,'metal');
      m.rod(jade,[x,.045,-.12],[x,.045,-.023],.017,.017,'ice');
    },[x,.045,-.118]);
  }
  return [0,.045,-.46];
}

function compassWeapon(b,p){
  const brass=0xa7854d, ink=0x36595e, paper=0xe6d9ab, gold=0xffd267;
  b.add('body',m=>{
    // The bronze housing is strapped to the wrist above the small palm grip.
    m.box(0x655747,0,.013,.023,.189,.102,.255);
    m.ball(brass,0,.041,-.102,.151,.075,.144,0,0,0,'metal');
    m.cyl(brass,0,.105,-.102,.134,.142,.049,0,0,0,'metal',28);
    m.ring(GOLD,0,.133,-.102,.131,.009,PI/2,0,0,'metal');
    m.cyl(paper,0,.126,-.102,.120,.120,.014,0,0,0,'normal',32);
    for(let i=0;i<16;i++){
      const angle=i*PI/8,r=i%4===0?.099:.111;
      m.rod(ink,[r*Math.sin(angle),.135,-.102+r*Math.cos(angle)],
        [.118*Math.sin(angle),.135,-.102+.118*Math.cos(angle)],i%4===0?.0035:.0019,undefined,'normal',6);
    }
    for(const a of [0,PI/2,PI,3*PI/2]){
      m.poly(ink,.086*Math.sin(a),.137,-.102+.086*Math.cos(a),
        [[0,.013],[.008,0],[0,-.007],[-.008,0]],.002,.001,-PI/2,0,a);
    }
    m.lathe(brass,0,.036,0,[[.025,-.413],[.037,-.413],[.045,-.386],[.061,-.275],[.062,-.218]],'metal');
    m.lathe(INK,0,.036,0,[[.018,-.41],[.018,-.37],[.025,-.37],[.025,-.413]],'metal');
    m.ring(gold,0,.036,-.414,.032,.006,0,0,0,'metal');
    m.rod(STEEL,[0,.086,-.39],[0,.076,-.235],.008,.012,'metal');
    sight(m,0,.078,-.36,brass);
    for(const z of [.017,.129]){
      m.box(0x806849,0,-.017,z,.208,.12,.048);
      m.box(0xc5a771,-.107,.003,z,.018,.063,.055,0,0,0,'metal');
    }
    grip(m,0,-.075,.086,0x795d46);
    triggerHand(m,p,{x:.030,y:-.102,z:.092});
  });
  // The other hand holds the chart on the world rig.
  b.add('compass-needle',m=>{
    m.poly(0x3f807b,0,.145,-.102,[[0,.092],[-.019,0],[0,-.018],[.019,0]],.009,.002,-PI/2,0,0,'metal');
    m.poly(gold,0,.147,-.102,[[0,-.082],[-.014,0],[0,.012],[.014,0]],.008,.002,-PI/2,0,0,'metal');
    m.ball(STEEL,0,.152,-.102,.015,.010,.015,0,0,0,'metal');
  },[0,.145,-.102]);
  return [0,.036,-.414];
}

Object.assign(builders,{
  apicultor:hiveWeapon,maquinista:locomotiveWeapon,ferreiro:forgeWeapon,arqueiro:bowWeapon,
  medico:injectorWeapon,cartografo:compassWeapon,
});

function weaponEnergy(b,id,end){
  const [x,y,z]=end;
  const shape={
    marujo:[6,.078,0xffbd79,'fuse'],
    cuspidor:[8,.068,0xa6e477,'slime'],
    mergulhador:[4,.061,0xc1dcd7,'ice'],
    geada:[7,.090,0xdeffff,'ice'],
    roqueiro:[5,.082,0xf0a7de,'pink'],
    bomba:[6,.081,0xffc783,'fuse'],
    apicultor:[6,.071,0xffd67b,'fuse'],
    maquinista:[6,.077,0xdfebdc,'ice'],
    ferreiro:[8,.085,0xffc58b,'fuse'],
    arqueiro:[3,.047,0xe3d1b0,'normal'],
    medico:[4,.063,0x63f4c6,'ice'],
    cartografo:[4,.039,0xffd267,'fuse'],
  }[id];
  const [count,r,col,kind]=shape;
  b.add('weapon-charge',m=>{
    for(let i=0;i<count;i++){
      const a=i*2*PI/count,dx=Math.sin(a),dy=Math.cos(a);
      if(id==='cuspidor'||id==='apicultor'){
        m.ball(col,x+dx*r,y+dy*r,z-.008,.018,.022,.018,0,0,a,kind);
      } else if(id==='geada'||id==='mergulhador'||id==='arqueiro'){
        m.crystal(col,x+dx*r,y+dy*r,z-.012,.018,.018,.046,.18,a,a,kind);
      } else {
        m.rod(col,[x+dx*r*.68,y+dy*r*.68,z+.04],[x+dx*r*1.27,y+dy*r*1.27,z-.06],.009,.002,kind,6);
      }
    }
  },end);
}

// The desktop exporter retains a surface class for every primitive. Cloth,
// leather, paint and wood often shared the "normal" Three material, despite
// requiring very different highlights in the game.
let weaponPalette, weaponId;
const matteWeaponColors=new Set([
  0x815b42,0x795b43,0x825135,0x9b683f,0x89633e,0x956c43,0x684b3d,
  0x8b6341,0x8c6642,0x805541,0x6b4d40,0x704735,0x493944,0x385759,
  0x455a63,0x654644,0x74523e,0x59483a,0xc5a66d,0x966e4d,0xd9b784,
  0x5b5146,0xbf9565,0x50465f,0x7f6886,0x313c70,0x474d6c,
  0x895047,0xb15e46,0x8b473e,0xd07a50,0xbc4749,0xe0806c,
  0x412e58,0xea589b,0x76365d,0xf8b3d7,0x8c655d,0x443a50,0xd45e9d,
  0x4f394f,0x46555e,0x6b4a3a,0xe9d6aa,0xb69c71,0xb0a080,
  0x3d2d50,0xa64f76,0xf0c7aa,0xc94e81,0x3c2d3e,0x57423c
]);
const weaponPrimitive=Sculpture.prototype.add;
Sculpture.prototype.add=function(geometry,color,x=0,y=0,z=0,rx=0,ry=0,rz=0,sx=1,sy=1,sz=1,kind='normal'){
  weaponPrimitive.call(this,geometry,color,x,y,z,rx,ry,rz,sx,sy,sz,kind);
  const c=new THREE.Color(color).getHex(), p=weaponPalette;
  let surface=5;
  if(kind!=='normal'&&kind!=='metal') surface=0;
  else if(kind==='normal') {
    if(p&&(c===p.coat||c===p.cuff)) surface=4;
    else if(p&&(c===p.skin||c===p.shade||c===0xc9d1bc||c===0xc9d6bd)) surface=3;
    else if((p&&c===p.glove)||matteWeaponColors.has(c)) surface=7;
  }
  if(c===0x83c2c5||c===0x3d6f89||c===0x6797a2)surface=6;
  geometry.setAttribute('surface',new THREE.BufferAttribute(new Uint8Array(geometry.attributes.position.count).fill(surface),1));
};
// Keep the original parts before adding the view-only bevels and engraving.
const equipment={
  cuspidor,mergulhador,geada,bomba,apicultor:hiveWeapon,
  medico:injectorWeapon,cartografo:compassWeapon,
};
for(const id of Object.keys(builders)){
  const build=builders[id];
  builders[id]=(b,p)=>{
    weaponPalette=p;weaponId=id;
    const sculpt={add(name,draw,origin){
      b.add(name,m=>{
        if(name==='support'&&['geada','apicultor'].includes(id))return;
        refineWeaponPart(id,name,m,draw,p);
      },origin);
      if(id==='roqueiro'&&name==='support')fretFingers(b,p);
    }};
    try{return build(sculpt,p);}finally{weaponPalette=weaponId=undefined;}
  };
}

// A narrow machined bevel catches light at the corners of the receiver and
// plated brackets. Keep precisely the original outer dimensions and pivots.
const originalWeaponBox=Sculpture.prototype.box;
Sculpture.prototype.box=function(c,x,y,z,sx,sy,sz,rx=0,ry=0,rz=0,kind='normal'){
  const min=Math.min(sx,sy,sz);
  if(this.world||min<.022||kind!=='metal'&&Math.max(sx,sy,sz)<.14){
    originalWeaponBox.call(this,c,x,y,z,sx,sy,sz,rx,ry,rz,kind);
    return;
  }
  const bevel=Math.min(.006,min*.15),w=sx/2-bevel,h=sy/2-bevel;
  const outline=new THREE.Shape();
  outline.moveTo(-w,-h);outline.lineTo(w,-h);outline.lineTo(w,h);outline.lineTo(-w,h);outline.closePath();
  const depth=sz-2*bevel;
  const geometry=new THREE.ExtrudeGeometry(outline,{depth,bevelSize:bevel,bevelThickness:bevel,
    bevelSegments:2,steps:1,curveSegments:1});
  geometry.translate(0,0,-depth/2);
  this.add(geometry,c,x,y,z,rx,ry,rz,1,1,1,kind);
};

// Each first-person sleeve is made from one continuous tailored profile.
// Fold rings and the cuff share vertices, including the end behind the palm.
// Use the existing wrist/end anchors because the reload animation moves them.
sleeve=function(m,p,side,wrist,end,r=.06){
  // On the world rig the original jacket reaches this pivot. The fingers
  // stay on the very same grip as the viewmodel throughout the aim.
  if(m.world){m.wrist=wrist;return;}
  const start=V(wrist),axis=V(end).sub(start),length=axis.length();
  axis.normalize();
  const right=new THREE.Vector3(0,1,0).cross(axis).normalize();
  const up=axis.clone().cross(right).normalize();
  const rows=[
    [-.006,.91,p.cuff], [.005,1.00,p.cuff], [.021,1.02,p.cuff],
    [.034,1.01,p.cuff], [.040,.94,p.coat], [.068,1.04,p.coat],
    [.103,1.13,p.coat], [.164,1.24,p.coat], [length-.031,1.34,p.coat],
    [length+.026,1.37,p.coat], [length+.055,1.02,p.coat], [length+.071,.12,p.coat]
  ];
  const sides=20, positions=[],uv=[],indices=[],colors=[];
  const surfacePoint=(t,radius,a)=>start.clone().addScaledVector(axis,t)
    .addScaledVector(right,Math.cos(a)*radius).addScaledVector(up,Math.sin(a)*radius);
  for(let j=0;j<rows.length;j++){
    const [t,scale,c]=rows[j], shade=new THREE.Color(c);
    for(let i=0;i<sides;i++){
      const a=i*2*PI/sides,fold=j>3&&j<10?.035*Math.sin(a*4+j*.79):0;
      const radius=r*scale*(1+fold),point=surfacePoint(t,radius,a);
      positions.push(...point.toArray());uv.push(i/sides,j/(rows.length-1));
      colors.push(...shade.clone().multiplyScalar(1+fold*2.2).toArray());
      if(j){const a=(j-1)*sides+i,b=(j-1)*sides+(i+1)%sides;
        indices.push(a,b,a+sides,b,b+sides,a+sides);}
    }
  }
  const cap=rows.length*sides;
  positions.push(...surfacePoint(rows.at(-1)[0],0,0).toArray());uv.push(.5,1);
  colors.push(...new THREE.Color(p.coat).toArray());
  for(let i=0;i<sides;i++)indices.push(cap,cap-sides+i,cap-sides+(i+1)%sides);
  const geometry=new THREE.BufferGeometry();
  geometry.setAttribute('position',new THREE.Float32BufferAttribute(positions,3));
  geometry.setAttribute('uv',new THREE.Float32BufferAttribute(uv,2));
  geometry.setIndex(indices);geometry.computeVertexNormals();
  m.add(geometry,p.coat);
  geometry.setAttribute('color',new THREE.Float32BufferAttribute(colors,3));
  // Double rolled cuff, button heads and a restrained seam down its outside.
  const cuffEdge=new THREE.Color(p.cuff).lerp(new THREE.Color(0x3d3a42),.38);
  for(const t of [.004,.031]){
    const center=start.clone().addScaledVector(axis,t);
    const band=new THREE.TorusGeometry(r*1.005,.0028,5,20);
    band.applyQuaternion(new THREE.Quaternion().setFromUnitVectors(new THREE.Vector3(0,0,1),axis));
    m.add(band,cuffEdge,...center.toArray());
    band.attributes.surface.array.fill(4);
  }
  const thread=new THREE.Color(p.coat).lerp(new THREE.Color(0x333746),.28);
  const angle=side>0?.48:PI-.48;
  for(let i=0;i<4;i++){
    const t=.071+i*.034,scale=1.04+(t-.068)*1.63;
    const a=surfacePoint(t,r*scale,angle-.035),b=surfacePoint(t+.013,r*(scale+.02),angle+.07);
    m.rod(thread,a.toArray(),b.toArray(),.0024,.0024,'normal',5);
    m.pieces.get('normal').at(-1).attributes.surface.array.fill(4);
    if(i<3){const pin=surfacePoint(t+.005,r*scale,angle+.34);
      m.ball(p.button,...pin.toArray(),.009,.009,.009,0,0,0,'metal');}
  }
};

// Closed sections of solid stock, with an intentionally rounded rectangular
// cross-section. Different rows can change curvature without changing the
// position of the receiver, grip or barrel attached above the timber.
function stockPoint(row,a,lift=0){
  const [z,y,rx,ry,exponent]=row;
  const x=Math.cos(a),v=Math.sin(a);
  return [Math.sign(x)*(rx+lift)*Math.abs(x)**exponent,
    y+Math.sign(v)*(ry+lift)*Math.abs(v)**exponent,z];
}
function stockRow(rows,z){
  if(z<=rows[0][0])return rows[0];
  for(let i=1;i<rows.length;i++){
    const low=rows[i-1],high=rows[i];
    if(z<=high[0]){
      const t=(z-low[0])/(high[0]-low[0]);
      return [z,...low.slice(1,5).map((v,j)=>THREE.MathUtils.lerp(v,high[j+1],t))];
    }
  }
  return rows.at(-1);
}
function stockLoft(m,rows,kind='normal',sides=24){
  const positions=[],colors=[],uv=[],faceSurfaces=[],indices=[];
  for(let j=0;j<rows.length;j++){
    const row=rows[j],c=new THREE.Color(row[5]);
    for(let i=0;i<sides;i++){
      const a=2*PI*i/sides;
      positions.push(...stockPoint(row,a));uv.push(i/sides,j/(rows.length-1));
      colors.push(...c.clone().multiplyScalar(1+.025*Math.sin(a*2)).toArray());
      if(j){const a=(j-1)*sides+i,b=(j-1)*sides+(i+1)%sides;
        indices.push(a,b,a+sides,b,b+sides,a+sides);
        const surface=rows[j-1][6]??7;
        faceSurfaces.push(surface,surface);}
    }
  }
  for(const end of [0,rows.length-1]){
    const row=rows[end],index=positions.length/3;
    positions.push(0,row[1],row[0]);uv.push(.5,end?1:0);
    colors.push(...new THREE.Color(row[5]).toArray());
    for(let i=0;i<sides;i++){
      const a=end*sides+i,b=end*sides+(i+1)%sides;
      if(end)indices.push(index,a,b);else indices.push(index,b,a);
      faceSurfaces.push(row[6]??7);
    }
  }
  const g=new THREE.BufferGeometry();
  g.setAttribute('position',new THREE.Float32BufferAttribute(positions,3));
  g.setAttribute('uv',new THREE.Float32BufferAttribute(uv,2));
  g.setAttribute('color',new THREE.Float32BufferAttribute(colors,3));
  g.setIndex(indices);g.computeVertexNormals();
  // Each material occupies a complete band. Preserve the shared section
  // normals, but split the vertices at a material edge before packing.
  const expanded=g.toNonIndexed(),pigment=expanded.attributes.color;
  g.dispose();m.add(expanded,rows[0][5],0,0,0,0,0,0,1,1,1,kind);
  expanded.setAttribute('color',pigment);
  expanded.setAttribute('surface',new THREE.Uint8BufferAttribute(faceSurfaces.flatMap(s=>[s,s,s]),1));
}
function fitStockLine(m,rows,c,points,r=.0035,surface=7){
  m.tube(c,points.map(([z,a])=>stockPoint(stockRow(rows,z),a,.0018)),r,'normal',Math.max(6,points.length*2));
  m.pieces.get('normal').at(-1).attributes.surface.array.fill(surface);
}
function rifleStock(m,id){
  const diving=id==='mergulhador',honey=id==='apicultor';
  const light=diving?0x9c7750:honey?0xae7943:0x936448;
  const dark=diving?0x785536:honey?0x765032:0x76503e;
  const rows=diving?[
    [-.650,-.031,.043,.029,.64,dark],[-.633,-.026,.061,.037,.65,light],
    [-.55,-.025,.064,.043,.65,light],[-.35,-.028,.066,.054,.71,light],
    [-.15,-.025,.078,.060,.74,light],[.015,-.041,.082,.079,.72,light],
    [.096,-.037,.068,.057,.74,dark],[.157,-.039,.066,.057,.68,dark],
    [.215,-.054,.078,.075,.63,light],[.266,-.060,.088,.081,.66,light],
    [.285,-.060,.087,.078,.66,dark],[.294,-.060,.085,.077,.65,0x45515a,5],
    [.309,-.060,.086,.077,.65,0x45515a,5],[.318,-.060,.070,.065,.68,0x37434a,5],
  ]:honey?[
    [-.212,.003,.063,.066,.70,dark],[-.134,-.006,.077,.074,.70,light],
    [-.010,-.013,.081,.065,.72,light],[.068,-.020,.069,.061,.74,dark],
    [.139,-.023,.069,.058,.70,light],[.195,-.017,.080,.063,.72,light],
    [.223,-.012,.076,.061,.72,dark],[.234,-.012,.072,.058,.72,0x826442,5],
    [.247,-.012,.073,.058,.72,0xa3814e,5],[.258,-.012,.062,.045,.80,0x6c593e,5],
  ]:[
    [-.247,-.021,.055,.034,.67,dark],[-.222,-.022,.074,.047,.70,light],
    [-.145,-.021,.084,.053,.69,light],[-.045,-.023,.086,.066,.67,light],
    [.071,-.056,.085,.080,.73,light],[.135,-.051,.070,.065,.75,dark],
    [.198,-.057,.067,.059,.74,dark],[.259,-.061,.087,.070,.66,light],
    [.318,-.068,.095,.065,.65,light],[.347,-.068,.093,.064,.66,dark],
    [.355,-.068,.092,.065,.67,0x96745a,5],[.371,-.069,.094,.066,.67,0x586870,5],
    [.380,-.069,.079,.057,.68,0x435258,5],
  ];
  stockLoft(m,rows);
  // Two shallow carved cheek panels with a lip picked out in the brighter
  // wood. The stock's contours gradually narrow into the original handle.
  const z0=honey?.092:.14,z1=honey?.213:diving?.272:.337;
  for(const side of [-1,1]){
    const a=side>0?0:PI,span=z1-z0;
    const seam=[[z0,a+.08],[z0+span*.20,a+.56],[z1-span*.12,a+.55],
      [z1,a+.22],[z1,a-.21],[z1-span*.12,a-.52],[z0+span*.20,a-.50],[z0,a+.08]];
    fitStockLine(m,rows,dark,seam,.0035);
    fitStockLine(m,rows,light,seam.slice(1,4).map(([z,ang])=>[z,ang+.055]),.0022);
    if(!honey){
      const z=z1-.019,pin=stockPoint(stockRow(rows,z),a,.004);
      rivet(m,...pin,BRASS,.011,false,side);
    }
  }
  // The butt plate is a real heel cap with two screws, above and below the
  // shoulder contact rather than a glued block of metal at the end.
  const end=rows.at(-1),z=end[0];
  for(const y of [end[1]-end[3]*.56,end[1]+end[3]*.56]){
    m.cyl(0x39434b,0,y,z,.012,.012,.007,PI/2,0,0,'metal',8);
    m.box(STEEL,0,y,z+.004,.013,.003,.004,0,0,-.30,'metal');
  }
  if(diving){
    const z=-.326;
    // Recessed abutment for the front-end retrieval spool and thumb rest.
    for(const side of [-1,1]){
      const a=side>0?0:PI;
      fitStockLine(m,rows,dark,Array.from({length:7},(_,i)=>[z-.18+i*.06,a+.50]),.004);
      fitStockLine(m,rows,0xc19b65,Array.from({length:7},(_,i)=>[z-.18+i*.06,a+.58]),.0025);
    }
  }
}

// Contoured and recessed rear cover of the chemist's receiver. This is what
// the player sees behind the luminous reservoir when aiming the weapon.
function chemReceiver(m){
  const rows=[[-.186,-.009,.045,.059,.9,0x52666c,5],
    [-.157,-.005,.079,.080,.8,0x5d747a,5],[-.084,-.004,.109,.100,.77,0x718487,5],
    [.018,.000,.113,.103,.77,0x697e83,5],[.091,.003,.105,.100,.8,0x5a6a70,5],
    [.132,.009,.111,.108,.87,0x556970,5],[.161,.016,.116,.109,.95,0x4b5e66,5],
    [.179,.016,.109,.103,.95,0x87938a,5],[.194,.016,.103,.098,.97,0x6e807d,5],
    [.208,.016,.090,.087,1,0x4a5b65,5]];
  stockLoft(m,rows);
  m.ring(0x92a59a,0,.016,.207,.087,.009,0,0,0,'metal');
  m.lathe(0x52696b,0,.016,.208,[[.071,0],[.069,.010],[.051,.017],[.045,.019]],'metal');
  m.cyl(0x253b40,0,.016,.231,.048,.048,.010,PI/2,0,0,'metal',24);
  // Pressure chart, distinct warning sector and an enclosed needle behind a
  // small polished rim; the operational valve remains on its animated part.
  for(let i=0;i<7;i++){
    const a=-1.9+i*.63,r=.036;
    m.rod(i>=5?0xb6db75:0xced9bf,[Math.sin(a)*r,.016+Math.cos(a)*r,.238],
      [Math.sin(a)*(r-.009),.016+Math.cos(a)*(r-.009),.238],.0022,.0022,'normal',5);
  }
  m.rod(0xe3c186,[0,.016,.240],[-.021,.037,.241],.003,.0018,'metal',6);
  m.ball(GOLD,0,.016,.239,.005,.005,.003,0,0,0,'metal');
  for(let i=0;i<5;i++){
    const a=i*2*PI/5+.34;
    m.cyl(0x829087,.076*Math.sin(a),.016+.076*Math.cos(a),.221,.010,.010,.010,PI/2,0,0,'metal',6);
  }
}

function wandCore(m){
  const rows=[[-.443,-.015,.044,.044,.8,0x536378],[-.403,-.016,.055,.052,.8,0x625d77],
    [-.34,-.016,.050,.052,.7,0x514762],[-.26,-.012,.050,.054,.76,0x655373],
    [-.16,-.017,.048,.051,.78,0x655373],[-.06,-.025,.049,.051,.76,0x53465f],
    [.035,-.028,.050,.050,.84,0x68516f],[.125,-.034,.044,.046,.83,0x514562],
    [.18,-.035,.045,.049,.76,0x665372],[.234,-.035,.044,.048,.76,0x514562],
    [.263,-.035,.030,.031,.84,0x68858d,5]];
  stockLoft(m,rows);
  for(let i=0;i<3;i++){
    const points=Array.from({length:17},(_,j)=>[-.393+j*.0345,i*2*PI/3+j*.22]);
    fitStockLine(m,rows,0x8ea0a7,points,.004,5);
    fitStockLine(m,rows,0x3d3a57,points.map(([z,a])=>[z,a+.14]),.0028);
  }
  // Silver rim and carved wooden shoulder at the crystal socket.
  m.lathe(0x94b1b6,0,-.016,0,[[.049,-.337],[.057,-.351],[.069,-.368],[.076,-.385],
    [.074,-.397],[.065,-.392]],'metal');
  m.ring(0xb1d2d1,0,-.016,-.372,.067,.006,0,0,0,'metal');
}
function frostPrism(m){
  const rings=[[-.736,.003,.004],[-.680,.055,.064],[-.589,.092,.103],
    [-.473,.099,.110],[-.395,.072,.084],[-.368,.008,.012]];
  const colors=[0xc5f5f3,0x78cfe0,0x97e7ea,0xd3f8f3,0x69b4d2,0x99dfdf];
  const positions=[],uv=[],shades=[];
  const vertex=(r,i)=>[
    rings[r][1]*Math.cos(i*PI/3+.17),-.015+rings[r][2]*Math.sin(i*PI/3+.17),rings[r][0]];
  for(let r=0;r<rings.length-1;r++)for(let i=0;i<6;i++){
    const c=new THREE.Color(colors[(i+(r===0?2:0))%6]);
    const vertices=[vertex(r,i),vertex(r,i+1),vertex(r+1,i),vertex(r,i+1),vertex(r+1,i+1),vertex(r+1,i)];
    for(const [j,v] of vertices.entries()){
      positions.push(...v);uv.push(j%3===1?1:0,j%3===2?1:0);
      shades.push(...c.toArray());
    }
  }
  const g=new THREE.BufferGeometry();g.setAttribute('position',new THREE.Float32BufferAttribute(positions,3));
  g.setAttribute('uv',new THREE.Float32BufferAttribute(uv,2));g.computeVertexNormals();
  m.add(g,0x92daec,0,0,0,0,0,0,1,1,1,'ice');
  g.setAttribute('color',new THREE.Float32BufferAttribute(shades,3));
}
function launcherStaves(m){
  // The barrel's twelve bent staves are one shaped surface. Each has a
  // rounded crown and inset join, with the existing steel hoops on top.
  const rings=[[-.480,.109],[-.450,.120],[-.390,.134],[-.295,.140],[-.17,.142],[-.080,.140],[.025,.135],[.103,.126]];
  const base=[0xa85e43,0xb46947,0x976043,0xbb754a,0xb36c46,0xa15a43];
  const positions=[],uv=[],indices=[],colors=[];
  const steps=4;
  for(let stave=0;stave<12;stave++){
    const first=positions.length/3;
    for(let j=0;j<rings.length;j++)for(let i=0;i<=steps;i++){
      const [z,r]=rings[j],edge=i===0||i===steps;
      const a=(stave+i/steps)*2*PI/12,radius=r-(edge?.004:0);
      positions.push(radius*Math.cos(a),.034+radius*Math.sin(a),z);
      uv.push(stave/12+i/(steps*12),j/(rings.length-1));
      const c=new THREE.Color(base[stave%base.length]);
      colors.push(...c.multiplyScalar(edge?.66:i===2?1.04:.95).toArray());
      if(j&&i<steps){const n=first+(j-1)*(steps+1)+i;
        indices.push(n,n+1,n+steps+1,n+1,n+steps+2,n+steps+1);}
    }
  }
  const g=new THREE.BufferGeometry();g.setAttribute('position',new THREE.Float32BufferAttribute(positions,3));
  g.setAttribute('uv',new THREE.Float32BufferAttribute(uv,2));g.setIndex(indices);g.computeVertexNormals();
  m.add(g,0xa85e43);g.setAttribute('color',new THREE.Float32BufferAttribute(colors,3));g.attributes.surface.array.fill(7);
  // Recessed back lid, metal boss and two clamped lugs hold the mechanism.
  m.lathe(0x525761,0,.034,0,[[.125,.077],[.128,.099],[.123,.108],[.112,.119],[.101,.119]],'metal');
  m.cyl(0x57423c,0,.034,.111,.100,.100,.019,PI/2,0,0,'normal',24);
  m.ring(BRASS,0,.034,.121,.103,.009,0,0,0,'metal');
  for(const side of [-1,1])for(const y of [-.04,.104]){
    m.cyl(0x916e49,side*.078,y,.114,.013,.013,.016,PI/2,0,0,'metal',8);
  }
}
function guitarShell(m){
  const outline=[[-.153,-.10],[-.193,.105],[-.096,.186],[-.053,.119],
    [.056,.130],[.157,.203],[.191,.075],[.133,-.125],[.024,-.180],[-.063,-.137]];
  const scale=f=>outline.map(([x,y])=>[x*f,y*f]);
  // The carved body has a broad, rounded lower bevel and a continuous
  // cream binding line following both cutaways. It has the original top
  // height, keeping the pickups, strings and strumming hand in contact.
  m.poly(0x3d2d50,0,-.013,.052,scale(.91),.083,.025,-PI/2);
  m.poly(0xa64f76,0,.036,.052,scale(.95),.019,.017,-PI/2);
  m.poly(0xf0c7aa,0,.047,.052,scale(.96),.010,.010,-PI/2);
  m.poly(0xc94e81,0,.053,.052,scale(.91),.022,.012,-PI/2);
  m.ring(STEEL,-.078,-.030,.181,.020,.006,0,0,0,'metal');
}
function guitarNeck(m){
  const rows=[[-.575,.022,.029,.026,.65,0x9b705d],[-.550,.019,.032,.030,.65,0x9b705d],
    [-.40,.021,.034,.031,.67,0x825649],[-.23,.022,.034,.032,.68,0x9b705d],
    [-.11,.020,.040,.034,.67,0x8f6051],[-.080,.012,.042,.041,.69,0x685057]];
  stockLoft(m,rows);
  m.tube(0x5f3c3a,[[0,-.010,-.544],[0,-.010,-.402],[0,-.010,-.244],[0,-.014,-.11]],.0027,'normal',24);
  m.poly(0x3c2d3e,0,.055,-.333,[[-.041,-.232],[.041,-.232],[.033,.237],[-.033,.237]],.020,.004,-PI/2);
  for(const side of [-1,1]){
    m.rod(0xc8ab93,[side*.039,.062,-.102],[side*.031,.062,-.564],.0035,.0035,'normal',8);
    m.pieces.get('normal').at(-1).attributes.surface.array.fill(7);
    for(const z of [-.175,-.247,-.319,-.436])m.ball(0xf1cfac,side*(.039-(z+.102)*-.016),.063,z,.004,.004,.004);
  }
  for(const z of [-.187,-.300,-.423]){
    m.poly(0xe8bb9e,0,.068,z,[[0,.012],[.010,0],[0,-.012],[-.010,0]],.003,.001,-PI/2);
    m.pieces.get('normal').at(-1).attributes.surface.array.fill(7);
  }
}

function replaceColors(m,method,replacements){
  const draw=m[method].bind(m);
  m[method]=(...args)=>{
    const replacement=replacements[args[0]];
    if(!replacement){draw(...args);return;}
    const decorated=m[method];m[method]=draw;
    try{replacement(args);}finally{m[method]=decorated;}
  };
}
function refineWeaponPart(id,name,m,draw,p){
  const skip=()=>{};
  if(name==='body'){
    switch(id){
      case 'cuspidor':
        replaceColors(m,'ball',{[0x566369]:()=>chemReceiver(m)});
        replaceColors(m,'rod',{[0xd1eeb1]:skip});
        replaceColors(m,'cyl',{[0x586965]:skip});
        break;
      case 'mergulhador':
        replaceColors(m,'poly',{[0x795b43]:()=>rifleStock(m,id)});
        break;
      case 'geada':
        replaceColors(m,'rod',{[0x50465f]:()=>wandCore(m)});
        replaceColors(m,'tube',{[0x7f6886]:skip,[0x313c70]:skip});
        break;
      case 'roqueiro':
        replaceColors(m,'poly',{[0x412e58]:()=>guitarShell(m),[0xea589b]:skip,[0xd45e9d]:()=>guitarHead(m)});
        replaceColors(m,'box',{[0x8c655d]:()=>guitarNeck(m),[0x443a50]:skip});
        replaceColors(m,'ball',{[0xefa8d1]:skip});
        const tune=args=>{
          const [,a,b]=args;
          if(a[2]===.165&&b[2]===-.650){m.rod(args[0],a,[b[0],.082,-.557],...args.slice(3));return;}
          if(a[1]===.057&&b[1]===.057)return;
          m.rod(...args);
        };
        replaceColors(m,'rod',{[STEEL]:tune,[0xe7d6d9]:tune});
        break;
      case 'bomba':
        replaceColors(m,'cyl',{[0x895047]:()=>launcherStaves(m),[0xb15e46]:skip});
        replaceColors(m,'tube',{[0x8b473e]:skip,[0xd07a50]:skip});
        replaceColors(m,'ball',{[0x5d4c49]:()=>capLauncher(m)});
        break;
      case 'apicultor':
        replaceColors(m,'rod',{[0x956c43]:()=>rifleStock(m,id)});
        replaceColors(m,'box',{[0x684b3d]:skip});
        replaceColors(m,'poly',{[0xf0b74c]:args=>hiveCell(m,args)});
        break;
      case 'maquinista':
        replaceColors(m,'poly',{[0x815b42]:()=>rifleStock(m,id)});
        break;
    }
  }else if(id==='geada'&&name==='crystal'){
    replaceColors(m,'crystal',{[0x63cfe9]:()=>frostPrism(m)});
  }
  draw(m);
  finishWeaponDetails(id,name,m,p);
}

// An ink or enamel patch curved directly to the cylindrical wall. This keeps
// tank scales and engraved rows on the housing instead of hovering in space.
function cylinderPatch(m,c,y,z0,z1,a0,a1,r,surface=5){
  const positions=[],uv=[],indices=[],steps=6;
  for(let i=0;i<=steps;i++){
    const a=THREE.MathUtils.lerp(a0,a1,i/steps);
    for(const z of [z0,z1]){positions.push(r*Math.cos(a),y+r*Math.sin(a),z);uv.push(i/steps,z===z0?0:1);}
    if(i){const k=(i-1)*2;indices.push(k,k+2,k+1,k+2,k+3,k+1);}
  }
  const g=new THREE.BufferGeometry();g.setAttribute('position',new THREE.Float32BufferAttribute(positions,3));
  g.setAttribute('uv',new THREE.Float32BufferAttribute(uv,2));g.setIndex(indices);g.computeVertexNormals();
  m.add(g,c);g.attributes.surface.array.fill(surface);
}
function scopeFinish(m){
  // The ocular adjustment ring has a real scalloped grip that can be turned
  // from behind the sight; retain the eyecup and crosshair in their seat.
  m.lathe(0x967849,0,.155,0,[[.057,.058],[.065,.070],[.073,.086],[.073,.111],[.068,.125]],'metal');
  for(let i=0;i<16;i++){
    const a=i*2*PI/16;
    m.rod(0xc7ad79,[.071*Math.cos(a),.155+.071*Math.sin(a),.079],
      [.072*Math.cos(a),.155+.072*Math.sin(a),.109],.0035,.0035,'metal',5);
  }
  m.ring(0xd9bd8c,0,.155,.121,.068,.005,0,0,0,'metal');
  m.ring(0x748f95,0,.155,.184,.068,.004,0,0,0,'metal');
  for(const side of [-1,1]){
    const angle=side===-1?PI+.15:.15;
    for(let i=0;i<5;i++){
      const z=-.107+i*.022;
      cylinderPatch(m,0xe0c39a,.155,z,z+.003,angle-.095,angle+(i%2?.08:.20),.056,5);
    }
  }
  m.cyl(IRON,-.094,.154,-.061,.027,.027,.014,0,0,PI/2,'metal',12);
  for(let i=0;i<8;i++){
    const a=i*PI/4;
    m.rod(0xb2b1a0,[-.094,.154+.026*Math.sin(a),-.061+.026*Math.cos(a)],
      [-.103,.154+.026*Math.sin(a),-.061+.026*Math.cos(a)],.0028,.0028,'metal',5);
  }
}
function capLauncher(m){
  // Iron heelplate secures the rear shock pad on the original stock.
  const rows=[[.162,-.035,.084,.065,.7,0x474c54,5],[.185,-.023,.107,.088,.72,0x5f514b,7],
    [.211,-.024,.103,.090,.7,0x604a43,7],[.227,-.024,.100,.086,.67,0x71594b,7],
    [.234,-.024,.103,.091,.68,0x51565c,5],[.248,-.024,.103,.090,.7,0x4b4d52,5],
    [.256,-.024,.089,.079,.73,0x363f48,5]];
  stockLoft(m,rows);
  for(const y of [-.064,.016]){
    m.cyl(0xa88861,0,y,.258,.013,.013,.007,PI/2,0,0,'metal',8);
    m.box(INK,0,y,.263,.017,.003,.003,0,0,-.38,'metal');
  }
}
function locomotiveReceiver(m){
  // Behind the steam valve the breech has a recessed rear plug and catch.
  // The shells still slide through the original steam-shells pivot.
  m.lathe(0x687d85,0,.038,0,[[.071,.109],[.077,.119],[.077,.130],[.070,.143],
    [.057,.146],[.054,.140]],'metal');
  m.cyl(0x435864,0,.038,.148,.049,.049,.009,PI/2,0,0,'metal',16);
  m.ring(0xa2a69a,0,.038,.153,.048,.005,0,0,0,'metal');
  for(const side of [-1,1]){
    m.poly(0x7b8e91,side*.096,.032,.035,[[-.087,.043],[.075,.044],[.095,.015],
      [.070,-.035],[-.08,-.035]],.012,.006,0,PI/2,0,'metal');
    for(const z of [-.013,.10])rivet(m,side*.110,.033,z,BRASS,.010,false,side);
  }
  // Fluted ridges and two screw heads frame the valve stem, like a bolted
  // cast cover on a small steam engine.
  for(const side of [-1,1]){
    m.rod(0x7d8a88,[side*.067,.130,-.142],[side*.067,.130,.034],.005,.005,'metal',6);
    for(const z of [-.143,.035])rivet(m,side*.054,.134,z,STEEL,.009,true);
  }
}
function hiveCell(m,args){
  const [c,x,y,z,outline,depth,bevel,rx,ry,rz]=args;
  const a=-rz,dx=Math.sin(a),dy=Math.cos(a);
  m.poly(0x9c743e,x,y,z,outline,.018,.005,rx,ry,rz,'metal');
  const inner=outline.map(([u,v])=>[u*.83,v*.83]);
  m.poly(0xffc667,x+dx*.012,y+dy*.012,z,inner,.007,.011,rx,ry,rz);
  m.pieces.get('normal').at(-1).attributes.surface.array.fill(6);
}
function finishWeaponDetails(id,name,m,p){
  if(id==='cuspidor'&&name==='body'){
    for(const a of [2.22,.92]){
      cylinderPatch(m,0x52736b,.097,-.094,.129,a-.22,a+.22,.084,5);
      cylinderPatch(m,0xd8deae,.097,-.087,.121,a-.16,a+.16,.085,7);
      for(let i=0;i<9;i++){
        const z=-.076+i*.022;
        cylinderPatch(m,i>=6?0x739646:0x526663,.097,z,z+.004,a-.13,a+(i%2?.02:.13),.086,7);
      }
    }
    for(const side of [-1,1]){
      m.ring(0x9aae9d,side*.110,.044,-.143,.028,.005,0,PI/2,0,'metal');
      m.cyl(0x617c7a,side*.110,.043,-.143,.020,.020,.009,0,0,PI/2,'metal');
    }
  }else if(id==='mergulhador'&&name==='body'){
    scopeFinish(m);
  }else if(id==='geada'&&name==='body'){
    // Braided grip ends meet the silver fittings at each end of the grip.
    for(const z of [.008,.128])m.ring(0xaabec8,0,-.027,z,.058,.006,0,0,0,'metal');
    for(let i=0;i<8;i++){
      const a=-.30+i*.52,z=.016+i*.014;
      m.rod(0x9e94ad,[Math.sin(a)*.058,-.027+Math.cos(a)*.058,z],
        [Math.sin(a+.18)*.058,-.027+Math.cos(a+.18)*.058,z+.009],.0028,.0028,'normal',5);
      m.pieces.get('normal').at(-1).attributes.surface.array.fill(7);
    }
  }else if(id==='roqueiro'&&name==='body'){
    // End of the pickguard, tone control and the strap pin are mounted
    // through the curved wood body and remain clear of the playing hand.
    m.rod(STEEL,[.13,.083,.078],[.143,.083,.079],.004,.004,'metal',6);
    m.cyl(0x9aa3aa,-.075,.023,.216,.014,.014,.019,PI/2,0,0,'metal',8);
  }else if(id==='bomba'&&name==='body'){
    for(const side of [-1,1]){
      for(const z of [-.351,-.066,.081])rivet(m,side*.143,.038,z,BRASS,.010,false,side);
      m.poly(0x695653,side*.109,.040,.103,[[-.046,.06],[.037,.06],[.051,-.019],
        [.02,-.047],[-.037,-.04]],.018,.008,0,PI/2,0,'metal');
    }
  }else if(id==='bomba'&&name==='cartridge'){
    for(let i=-1;i<=1;i++){
      m.ring(0xc48c55,i*.059,.153,.157,.027,.005,0,0,0,'metal');
      m.cyl(0x9f7447,i*.059,.153,.158,.015,.015,.007,PI/2,0,0,'metal',8);
    }
    for(const side of [-1,1]){
      m.cyl(0x9b8770,side*.102,.199,.026,.011,.011,.019,0,0,0,'metal',8);
      m.tube(0x7f6b59,[[side*.103,.192,-.004],[side*.110,.210,.016],
        [side*.104,.208,.058]],.007,'metal',6);
    }
  }else if(id==='apicultor'&&name==='hive-lid'){
    m.ring(0x7d5e43,0,.055,.121,.102,.006,0,0,0,'metal');
    for(let i=0;i<6;i++){
      const a=i*PI/3;
      m.cyl(0xdbc185,.103*Math.sin(a),.055+.103*Math.cos(a),.126,.012,.012,.009,PI/2,0,0,'metal',6);
      m.box(0x7e674d,.103*Math.sin(a),.055+.103*Math.cos(a),.132,.013,.003,.003,0,0,a,'metal');
    }
    m.tube(0xb29765,[[.105,.075,.116],[.144,.081,.131],[.145,.122,.126]],.014,'metal',7);
  }else if(id==='maquinista'&&name==='body'){
    locomotiveReceiver(m);
  }else if(id==='maquinista'&&name==='steam-barrels'){
    for(const x of [-.062,.062]){
      m.ring(0x9eabad,x,.060,-.314,.057,.006,0,0,0,'metal');
      for(const s of [-1,1])m.rod(0x9fb3b4,[x+s*.031,.101,-.454],[x+s*.031,.101,-.295],.0045,.0045,'metal',6);
    }
    const z=-.223;
    for(const side of [-1,1])m.ball(BRASS,side*.086,.130,z,.012,.010,.012,0,0,0,'metal');
  }
}

function bowRiser(m){
  const rings=[[-.151,.039],[-.139,.045],[-.116,.048],[-.067,.044],[-.005,.045],
    [.059,.047],[.103,.044],[.137,.045],[.153,.037]];
  const geometry=new THREE.LatheGeometry(rings.map(([y,r])=>new THREE.Vector2(r,y)),24);
  m.add(geometry,0x74523e,0,0,-.26,0,0,0,1,1,.84);
  // The leather has a single helical overlap cut and a sewn join. It lies
  // flat around the grip and leaves the adjoining wood shoulders exposed.
  const grip=[];
  for(let i=0;i<=56;i++){
    const a=2*PI*i/9,y=-.113+i*.0037;
    grip.push([.046*Math.cos(a),y,-.26+.040*Math.sin(a)]);
  }
  m.tube(0x493b34,grip,.006,'normal',56);
  m.pieces.get('normal').at(-1).attributes.surface.array.fill(7);
  for(const y of [-.123,.101])m.ring(0xc29d66,0,y,-.26,.045,.005,PI/2,0,0,'metal');
  for(let i=0;i<4;i++){
    const y=-.094+i*.048;
    m.rod(0xba996e,[-.041,y,-.244],[-.046,y+.010,-.248],.0025,.0025,'normal',5);
    m.pieces.get('normal').at(-1).attributes.surface.array.fill(7);
  }
}
function bowLimb(m,points){
  const curve=new THREE.CatmullRomCurve3(points.map(V)),rings=20,sides=12;
  const positions=[],uv=[],indices=[],colors=[];
  const frame=(t,a,lift=0)=>{
    const center=curve.getPoint(t),tangent=curve.getTangent(t).normalize();
    const right=new THREE.Vector3(1,0,0),normal=tangent.clone().cross(right).normalize();
    const width=.047*(1-.51*t*t),depth=.028*(1-.34*t);
    const cos=Math.cos(a),sin=Math.sin(a);
    return center.addScaledVector(right,Math.sign(cos)*Math.abs(cos)**.69*(width+lift))
      .addScaledVector(normal,Math.sign(sin)*Math.abs(sin)**.69*(depth+lift));
  };
  for(let j=0;j<=rings;j++)for(let i=0;i<sides;i++){
    const a=i*2*PI/sides,t=j/rings;
    positions.push(...frame(t,a).toArray());uv.push(i/sides,t);
    const c=new THREE.Color(Math.abs(Math.sin(a))>.86?0x9a6d49:Math.abs(Math.sin(a))>.3?0x6b4933:0xbd915a);
    colors.push(...c.toArray());
    if(j){const a=(j-1)*sides+i,b=(j-1)*sides+(i+1)%sides;
      indices.push(a,b,a+sides,b,b+sides,a+sides);}
  }
  const g=new THREE.BufferGeometry();g.setAttribute('position',new THREE.Float32BufferAttribute(positions,3));
  g.setAttribute('uv',new THREE.Float32BufferAttribute(uv,2));g.setIndex(indices);g.computeVertexNormals();
  m.add(g,0x966e4d);g.setAttribute('color',new THREE.Float32BufferAttribute(colors,3));
  // Laminations follow the swept recurved limb all the way to the nock.
  for(const a of [-.50,PI+.50]){
    const pts=Array.from({length:19},(_,i)=>frame(.035+i*.051,a,.0007).toArray());
    m.tube(0xe2c18a,pts,.0036,'normal',24);
    m.pieces.get('normal').at(-1).attributes.surface.array.fill(7);
  }
  for(const t of [.045,.088,.915]){
    const at=curve.getPoint(t),tangent=curve.getTangent(t).normalize();
    const ring=new THREE.TorusGeometry(.045*(1-.51*t*t),.004,6,16);
    ring.scale(1,.63,1);ring.applyQuaternion(new THREE.Quaternion().setFromUnitVectors(new THREE.Vector3(0,0,1),tangent));
    m.add(ring,0xa47d4d,...at.toArray(),0,0,0,1,1,1,'metal');
  }
}

// A tapered sweep is smaller at the fingertips and slightly larger around
// the joints. The root sits inside the palm so no visible seam opens when the
// whole hand travels with its reload pivot.
function fittedFinger(m,color,points,r,p,nailDirection=[0,0,1]){
  const curve=new THREE.CatmullRomCurve3(points.map(V)),steps=weaponId==='roqueiro'?20:10,sides=10;
  if(m.world){m.tube(color,points,r,'normal',6);return;}
  const frames=curve.computeFrenetFrames(steps,false),positions=[],uv=[],indices=[],colors=[];
  const c=new THREE.Color(color);
  for(let j=0;j<=steps;j++){
    const t=j/steps,center=curve.getPointAt(t);
    const radius=r*(1-.30*t+.09*Math.sin(3*PI*t));
    for(let i=0;i<sides;i++){
      const a=i*2*PI/sides;
      positions.push(...center.clone().addScaledVector(frames.normals[j],radius*Math.cos(a))
        .addScaledVector(frames.binormals[j],radius*Math.sin(a)).toArray());
      uv.push(i/sides,t); colors.push(...c.clone().multiplyScalar(1-.045*Math.sin(3*PI*t)).toArray());
      if(j){const a=(j-1)*sides+i,b=(j-1)*sides+(i+1)%sides;
        indices.push(a,b,a+sides,b,b+sides,a+sides);}
    }
  }
  const tip=positions.length/3,center=curve.getPointAt(1).addScaledVector(curve.getTangentAt(1),r*.48);
  positions.push(...center.toArray());uv.push(.5,1);colors.push(...c.toArray());
  for(let i=0;i<sides;i++)indices.push(tip,tip-sides+i,tip-sides+(i+1)%sides);
  const g=new THREE.BufferGeometry();g.setAttribute('position',new THREE.Float32BufferAttribute(positions,3));
  g.setAttribute('uv',new THREE.Float32BufferAttribute(uv,2));g.setIndex(indices);g.computeVertexNormals();
  m.add(g,color);g.setAttribute('color',new THREE.Float32BufferAttribute(colors,3));
  // The nail is a small recessed patch oriented with the curved fingertip.
  if(!p.glove){
    const point=curve.getPointAt(.98),tangent=curve.getTangentAt(.98);
    const normal=V(nailDirection).addScaledVector(tangent,-V(nailDirection).dot(tangent)).normalize();
    point.addScaledVector(normal,r*.62);
    const g=new THREE.SphereGeometry(1,12,8);g.scale(r*.59,r*.55,r*.19);
    g.applyQuaternion(new THREE.Quaternion().setFromUnitVectors(new THREE.Vector3(0,0,1),normal));
    m.add(g,0xb9c7ab,...point.toArray());g.attributes.surface.array.fill(3);
  }
}
function gripPalm(m,p,x,y,z,width,height,depth,tilt=0){
  const geometry=new THREE.SphereGeometry(1,m.world?10:20,m.world?6:12),pos=geometry.attributes.position;
  for(let i=0;i<pos.count;i++){
    const v=pos.getY(i),u=pos.getX(i),w=pos.getZ(i);
    if(weaponId==='roqueiro'){
      // Broaden the palm across all four knuckles and taper into the cuff.
      const row=(v+1)*.5, half=Math.sqrt(Math.max(.001,1-v*v));
      const flat=Math.pow(half,-.55);
      const z=w*depth*flat*(.57+.53*row) - .036*(1-row)**1.7;
      const pads=(1-Math.cos(2*PI*z/.03945))*.003*row;
      pos.setXYZ(i,u*width*flat*(1.16-.56*row)-.009*v,
        v*height+pads-.007*Math.abs(w),z);
    }else pos.setXYZ(i,u*(1+.08*v)*width,v*height,w*(1-.13*v)*depth);
  }
  geometry.computeVertexNormals();m.add(geometry,p.glove||p.skin,x,y,z,0,0,tilt);
  if(p.glove){
    const seam=new THREE.Color(p.glove).lerp(new THREE.Color(0x313139),.37);
    m.tube(seam,[[x-width*.76,y-height*.23,z+depth*.57],
      [x,y-height*.30,z+depth*.99],[x+width*.76,y-height*.23,z+depth*.57]],.0027,'normal',8);
    m.pieces.get('normal').at(-1).attributes.surface.array.fill(7);
  }
}
triggerHand=function(m,p,{x=.042,y=-.102,z=.115}={}){
  const c=p.glove||p.skin;
  if(weaponId==='geada'){wandHand(m,p);return;}
  if(weaponId==='apicultor'){hiveHand(m,p);return;}
  sleeve(m,p,1,[x+.035,y-.065,z+.043],[x+.19,y-.26,z+.33],.058);
  gripPalm(m,p,x+.030,y-.032,z+.023,.051,.084,.046,-.16);
  if(weaponId==='arqueiro'){
    // Two drawing fingers hook around the nock at the arrow's original
    // y=.045, z=.05. Ring and little finger remain curled into the palm.
    fittedFinger(m,c,[[x+.043,y+.024,z+.020],[x+.038,y+.066,z-.012],
      [x+.004,y+.071,z-.038],[x-.016,y+.059,z-.038]],.014,p);
    fittedFinger(m,c,[[x+.046,y-.005,z+.021],[x+.041,y+.034,z-.016],
      [x+.008,y+.052,z-.032],[x-.016,y+.047,z-.038]],.013,p);
    for(let i=0;i<2;i++)fittedFinger(m,c,[[x+.045,y-.028-i*.023,z+.017],
      [x+.036,y-.025-i*.023,z-.017],[x+.003,y-.035-i*.023,z-.028]],.012-i*.001,p);
    fittedFinger(m,c,[[x-.005,y-.005,z+.037],[x-.021,y+.021,z+.021],
      [x-.014,y+.038,z-.012]],.016,p);
  }else{
    for(let i=0;i<3;i++){
      const yy=y-.012-i*.028;
      fittedFinger(m,c,[[x+.042,yy,z+.026],[x+.040,yy,z-.002],
        [x+.018,yy-.002,z-.023],[x-.012,yy-.008,z-.023]],.015-i*.001,p);
    }
    fittedFinger(m,c,[[x+.044,y+.036,z+.025],[x+.041,y+.070,z-.008],
      [x+.012,y+.068,z-.052]],.015,p);
    fittedFinger(m,c,[[x-.005,y-.020,z+.039],[x-.026,y+.004,z+.025],
      [x-.021,y+.018,z-.002]],.017,p);
  }
  if(!p.glove)woundStitch(m,x+.016,y-.038,z+.064,p.shade);
};
supportHand=function(m,p,{x=-.045,y=-.081,z=-.18,round=.050}={}){
  const c=p.glove||p.skin;
  if(weaponId==='roqueiro'){fretHand(m,p);return;}
  if(weaponId==='mergulhador')z-=.023;
  if(weaponId==='bomba'){y-=.009;round+=.009;}
  sleeve(m,p,-1,[x-.035,y-.05,z+.065],[x-.21,y-.24,z+.30],.053);
  gripPalm(m,p,x-.003,y-.020,z,.062,.048,.064,-.18);
  for(let i=0;i<4;i++){
    const zz=z+(i-1.5)*.031,r=.0145-i*.0007;
    const tipY=y+round-(i===0?.006:i===3?.008:0);
    fittedFinger(m,c,[[x-.038,y-.006,zz],[x-.055,y+.027,zz],
      [x-.040,tipY,zz],[x-.012,tipY+.003,zz]],r,p);
  }
  fittedFinger(m,c,[[x+.028,y-.023,z+.030],[x+.060,y+.009,z+.020],
    [x+.036,y+.034,z+.008]],.017,p);
  if(!p.glove)woundStitch(m,x-.030,y-.048,z+.034,p.shade);
};

function fretHand(m,p){
  const c=p.skin;
  // Left hand: the index is nearest the headstock (-Z). The palm lies
  // below the neck, and the forearm rises from the player's left.
  sleeve(m,p,-1,[.070,-.062,-.342],[.174,-.226,-.477],.047);
  gripPalm(m,p,.061,-.027,-.318,.033,.055,.084,.10);
  // The thumb stays on the back of the neck while the fingers change chords.
  fittedFinger(m,c,[[.065,-.037,-.355],[.036,-.039,-.350],
    [.016,-.033,-.329],[-.011,-.031,-.322],[-.034,-.012,-.317],
    [-.038,.003,-.315]],.025,p,[.15,-.74,.86]);
}

function fretFingers(b,p){
  const fingers=[[-.376,-.018,.0167],[-.337,.018,.0175],[-.297,.030,.016],[-.257,.006,.0144]];
  for(let i=0;i<fingers.length;i++){
    const [z,x,r]=fingers[i],arch=[.116,.128,.122,.109][i];
    // Start inside the left side of the palm, clear the edge of the neck,
    // then bend down onto an actual string, just behind its fret.
    const spread=(i-1.5)*.007;
    const joint=[.058,.002,z-spread];
    b.add('fret-'+i,m=>fittedFinger(m,p.skin,[joint,[.069,.036,z-spread*.8],
      [.062,arch-.034,z-.003],[.046,arch-.008,z-.002],
      [-x+.012,arch,z],[-x,.087+r*.58,z]],r,p,[.7,.85,.25]),joint);
  }
}
function hiveHand(m,p){
  const c=p.glove;
  sleeve(m,p,1,[.067,-.191,.129],[.202,-.320,.321],.058);
  gripPalm(m,p,.057,-.145,.112,.035,.067,.041,-.04);
  const gripCenter=y=>.067+(.118-.067)*(-y-.012)/.208;
  const gripRadius=y=>.055-(.055-.041)*(-y-.012)/.208;
  for(let i=0;i<3;i++){
    const y=-.119-i*.033,z=gripCenter(y),r=gripRadius(y)+.010;
    // The fingers surround the front of the sloped pistol grip. Their
    // tips emerge on the camera-facing side of the wooden handle.
    const points=[.08,-.60,-1.45,-2.25,-3.04,-3.42].map((a,j)=>[
      r*Math.cos(a),y-j*.0009,z+r*Math.sin(a)]);
    fittedFinger(m,c,points,.016-i*.001,p);
  }
  // The index passes through the guard's opening to rest against the
  // trigger. The thumb meets the left side from behind the grip.
  fittedFinger(m,c,[[.057,-.091,.106],[.041,-.076,.057],
    [.015,-.086,.025],[.002,-.102,.029]],.015,p);
  fittedFinger(m,c,[[.046,-.117,.143],[.018,-.091,.145],
    [-.023,-.090,.131],[-.049,-.102,.103]],.018,p);
}
function wandHand(m,p){
  const c=p.skin;
  sleeve(m,p,1,[.060,-.120,.110],[.197,-.262,.304],.057);
  gripPalm(m,p,.044,-.084,.071,.037,.045,.067,.08);
  for(let i=0;i<4;i++){
    const z=.018+i*.031,r=.065;
    const points=[-.68,-1.45,-2.13,-2.74,-3.28].map(a=>[
      r*Math.cos(a),-.027+r*Math.sin(a),z]);
    fittedFinger(m,c,points,.0147-i*.0008,p,[-.7,.5,.2]);
  }
  fittedFinger(m,c,[[.068,-.077,.110],[.072,-.038,.115],
    [.036,.016,.116],[.001,.030,.108]],.017,p);
}
function guitarHead(m){
  // The tapered nut leads into a shaped lacquered headstock with a softly
  // scalloped heel and an angled crown. Each string has its own tuner.
  const outline=[[-.042,-.029],[.042,-.029],[.061,.024],[.076,.074],
    [.041,.111],[-.009,.128],[-.053,.108],[-.067,.068],[-.060,.013]];
  const scaled=f=>outline.map(([x,y])=>[x*f,y*f]);
  m.poly(0x633c55,0,.017,-.585,scaled(.92),.041,.009,-PI/2);
  m.poly(0xaf6379,0,-.004,-.585,scaled(.84),.011,.004,-PI/2);
  m.poly(0x653954,0,-.009,-.585,scaled(.75),.005,.003,-PI/2);
  m.poly(0xd898ad,0,.037,-.585,scaled(.94),.008,.005,-PI/2);
  m.poly(0xc94e81,0,.041,-.585,scaled(.90),.008,.005,-PI/2);
  m.box(0xd7c4ae,0,.076,-.557,.078,.015,.013);
  for(let i=0;i<6;i++){
    const side=i<3?-1:1,order=i<3?2-i:i-3;
    const z=-.581-order*.033,x=side*(.041+order*.004),sx=(i-2.5)*.012;
    // Bushing and vertical post above the headstock, with its connecting
    // string wrapping into the groove. The winding key sits outside.
    const back=side*(.026+order*.003);
    m.cyl(0x38314c,back,-.012,z,.015,.015,.011,0,0,0,'normal',14);
    m.cyl(0xd59969,back,-.018,z,.012,.012,.006,0,0,0,'metal',10);
    m.cyl(0xbcb8c4,back,-.022,z,.006,.006,.005,0,0,0,'metal',8);
    m.cyl(0x81959c,x,.054,z,.011,.011,.009,0,0,0,'metal',12);
    m.cyl(STEEL,x,.065,z,.006,.006,.021,0,0,0,'metal',10);
    m.ring(0x596773,x,.073,z,.005,.002,PI/2,0,0,'metal');
    m.rod(STEEL,[sx,.082,-.557],[x,.074,z],.0018,.0016,'metal',6);
    m.rod(0x9fa8a9,[x,.034,z],[side*.080,.034,z],.006,.005,'metal',8);
    m.cyl(0x876b77,side*.081,.034,z,.011,.011,.013,0,0,PI/2,'metal',10);
    m.ball(0xe0abc4,side*.093,.034,z,.018,.012,.017,0,0,0,'normal');
    m.pieces.get('normal').at(-1).attributes.surface.array.fill(7);
  }
}


// Rebuild the viewmodel once at export, with fewer radial segments for the
// smaller external silhouette. Both hands and the emission point are authored
// in the same frame as the stock. Bake the change from FPS -Z to actor +Z.
export function equipWeapon(actor,id){
  if(!Object.hasOwn(equipment,id))return;
  const weapon=new THREE.Group();
  weapon.name='npc-weapon';
  actor.root.getObjectByName('upper').add(weapon);
  for(const side of [1,-1]){
    if(side<0&&['geada','apicultor','cartografo'].includes(id))continue;
    const wrist=new THREE.Object3D();
    wrist.name=side>0?'rightGrip':'leftGrip';
    wrist.position.set(-side*.005,-.169,.049);
    actor.root.getObjectByName((side>0?'right':'left')+'Fore').add(wrist);
  }
  const toWorld=([x,y,z])=>[x,y,-z];
  const fixed=new Sculpture(true), spear=new Sculpture(true);
  const mount={add(name,draw){
    if(name==='support'&&['geada','apicultor'].includes(id))return;
    const part=name==='harpoon'?spear:fixed;
    part.wrist=null;
    draw(part);
    if(part.wrist){
      const wrist=new THREE.Object3D();
      wrist.name=name==='support'?'support-wrist':'trigger-wrist';
      wrist.position.set(...toWorld(part.wrist));
      weapon.add(wrist);
    }
  }};
  weaponPalette=appearance[id];weaponId=id;
  try {
    const tip=equipment[id](mount,weaponPalette);
    weapon.userData.tip=toWorld(tip);
  } finally {
    weaponPalette=weaponId=undefined;
  }
  function attach(part,name){
    const meshes=part.finish();
    if(!meshes.length)return;
    const geometry=mergeGeometries(meshes.map(m=>m.geometry),false);
    geometry.scale(1,1,-1);
    const index=geometry.index.array;
    for(let i=0;i<index.length;i+=3)[index[i],index[i+1]]=[index[i+1],index[i]];
    const mesh=new THREE.Mesh(geometry,material());
    mesh.name=name;
    weapon.add(mesh);
  }
  attach(fixed,'npc-receiver');
  attach(spear,'npc-harpoon');
  if(id==='bomba'){
    // Seat the removable payload in the launcher. Its separate pivot still
    // follows release and recovery, independent of the stock and fingers.
    const keg=actor.root.getObjectByName('held-keg');
    keg.position.set(0,.034,.40);
    weapon.add(keg);
  }
}
