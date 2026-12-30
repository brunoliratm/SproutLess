/* Original Maré Roxa recruits. The shared anatomy remains articulated;
 * construction, uniforms, equipment and expressions identify each recruit.
 */
Object.assign(roster,{
  apicultor:  {height:1.97,skin:0x83a89b,shade:0x4d796f,coat:0xf0d29a,trim:0xc89142,shoe:0x736145,wide:1.12,head:1.05},
  maquinista: {height:2.05,skin:0x688eaa,shade:0x465f84,coat:0x415d78,trim:0xedb76c,shoe:0x514137,wide:1.09,head:1.03},
  ferreiro:   {height:2.47,skin:0x69978e,shade:0x3b6f69,coat:0x67545b,trim:0xe6a45a,shoe:0x3e3d47,wide:1.44,head:1.05,big:true},
  arqueiro:   {height:1.94,skin:0x83ad9e,shade:0x456e72,coat:0x4a675d,trim:0xdaa86a,shoe:0x554338,wide:.93,head:.98},
  cartografo: {height:1.90,skin:0x75a4ab,shade:0x476e88,coat:0xc3af7d,trim:0x4f8f95,shoe:0x665646,wide:.95,head:1.05},
  ilusionista:{height:1.96,skin:0x8d8ab3,shade:0x645883,coat:0x55416d,trim:0xecb87e,shoe:0x3f304c,wide:.96,head:1.04},
  zelador:    {height:2.03,skin:0x659f9f,shade:0x396e78,coat:0x467d80,trim:0xe9a64d,shoe:0x3e5461,wide:1.13,head:1.04},
  faroleiro:  {height:3.85,skin:0x689ca2,shade:0x416a79,coat:0x785466,trim:0xffca75,shoe:0x433a48,wide:1.69,head:1.16,big:true},
});
Object.assign(expressions,{
  apicultor: {eyes:[.087,.077,.078,.068],brow:[-.25,.19],mouth:[0,-.04,.135,.089,.08],bite:'underbite',look:.011},
  maquinista:{eyes:[.088,.060,.079,.065],brow:[-.37,.31],mouth:[.01,-.037,.141,.072,-.08],bite:'grit',look:-.008},
  ferreiro:  {eyes:[.082,.047,.088,.052],brow:[-.52,.42],mouth:[0,-.064,.155,.106,.02],bite:'roar',look:.011},
  arqueiro:  {eyes:[.087,.047,.092,.055],brow:[-.41,.33],mouth:[.005,-.034,.119,.051,.04],bite:'grit',look:.004},
  cartografo:{eyes:[.094,.089,.083,.079],brow:[-.12,.28],mouth:[.017,-.056,.112,.074,-.18],bite:'gasp',look:-.014},
  ilusionista:{eyes:[.094,.060,.089,.082],brow:[-.49,.19],mouth:[.012,-.042,.145,.080,.20],bite:'grin',look:.018},
  zelador:    {eyes:[.085,.067,.091,.059],brow:[-.29,.37],mouth:[-.012,-.039,.122,.066,-.10],bite:'underbite',look:-.006},
  faroleiro:  {eyes:[.090,.055,.084,.068],brow:[-.49,.38],mouth:[.012,-.076,.153,.131,-.065],bite:'roar',look:.006},
});
Object.assign(stance,{
  apicultor:[.13,-.04,-.22,-.24,-.42,-.50],
  maquinista:[.16,.025,.05,-.28,-.45,-.54],
  ferreiro:[.16,.05,-.05,-.17,-.38,-.60],
  arqueiro:[.13,-.035,-.25,-.11,-.68,-.65],
  cartografo:[.18,.07,-.23,-.14,-.47,-.57],
  ilusionista:[-.025,-.055,-.12,-.20,-.38,-.63],
  zelador:[.22,.03,-.18,-.10,-.46,-.55],
  faroleiro:[.19,.035,.09,-.25,-.31,-.52],
});

const originalHeadgear=headgear;
headgear=function(p,id,d){
  originalHeadgear(p,id,d);
  switch(id){
    case 'apicultor': {
      // A single straw crown rolls out over the veil frame. The band's
      // edges use the same vertices as the straw, including at the back.
      const straw=0xe3c294, brim=0xf3d69f, ribbon=0xb7884b;
      uniformProfile(p,[
        [.534,0,-.020,.061,.052,straw],
        [.526,0,-.020,.129,.110,straw],
        [.504,0,-.020,.218,.183,straw],
        [.471,0,-.020,.291,.241,straw],
        [.435,0,-.020,.327,.270,straw],
        [.426,0,-.020,.331,.274,straw],
        [.423,0,-.020,.333,.276,ribbon],
        [.391,0,-.020,.340,.282,ribbon],
        [.389,0,-.020,.343,.284,brim],
        [.383,0,-.011,.366,.306,brim],
        [.371,0,.005,.407,.334,brim],
        [.358,0,.012,.429,.345,brim],
        [.346,0,.012,.424,.343,brim],
        [.334,0,.012,.395,.339,0x917c62],
        [.328,0,.015,.368,.324,0x917c62],
        [.332,0,.009,.304,.256,0x917c62],
        [.339,0,.000,.244,.202,0x917c62],
      ],32);
      // The veil frame is open in front, leaving the entire jaw free.
      // Its lower horseshoe and the vertical ribs meet at the same points.
      const backArc=.96,span=TAU-2*backArc;
      const bottom=a=>[Math.sin(a)*.31,-.124-.016*Math.max(0,Math.cos(a)),.013+Math.cos(a)*.255];
      const top=a=>[Math.sin(a)*.368,.334,.015+Math.cos(a)*.324];
      for(let i=0;i<=8;i++){
        const a=backArc+span*i/8;
        p.rod(0x9f977d,top(a),bottom(a),.011);
      }
      p.tube(0x9b8966,Array.from({length:17},(_,i)=>bottom(backArc+span*i/16)),.017,24);
      for(const a of [backArc,TAU-backArc])p.ball(0xb4a17b,...bottom(a),.021,.020,.020);
      p.ball(0x514934,0,.422,.269,.061,.045,.024);
      p.ball(0xe9ab48,0,.422,.29,.037,.031,.012);
      break;
    }
    case 'maquinista': {
      cap(p,d,0x385876,.395);
      p.cyl(0x536c80,0,.414,-.018,.265,.317,.135);
      p.ball(0x647e8c,0,.485,-.023,.266,.037,.239);
      p.box(0x303c4d,0,.343,.251,.31,.062,.216,.03);
      p.ring(0x253d58,0,.365,-.012,.31,.026,Math.PI/2,0,0,1,.83);
      for(let i=-2;i<=2;i++)p.rod(0x9fb9c0,[i*.09,.397,.255],[i*.075,.475,.217],.010);
      p.box(d.trim,0,.409,.268,.13,.075,.026);
      p.ring(0x8b6450,0,.411,.291,.026,.011);
      p.rod(d.trim,[-.08,-.059,.294],[.12,-.025,.303],.018);
      break;
    }
    case 'ferreiro': {
      uniformProfile(p,[
        [.512,0,-.050,.084,.073,0x9a6953],
        [.499,0,-.046,.199,.161,0x9a6953],
        [.472,0,-.042,.274,.222,0x9a6953],
        [.449,0,-.040,.305,.250,0x9a6953],
        [.445,0,-.040,.310,.254,0x503e43],
        [.411,0,-.043,.337,.276,0x503e43],
        [.361,0,-.050,.352,.292,0x503e43],
        [.317,0,-.053,.343,.280,0x503e43],
        [.288,0,-.061,.311,.244,0x503e43],
        [.273,0,-.071,.266,.194,0x503e43],
      ],28);
      for(const s of [-1,1]){
        p.ring(0x3b434a,s*.137,.347,.246,.112,.034);
        p.ball(0x8eabae,s*.137,.347,.269,.087,.087,.045);
        p.ring(d.trim,s*.137,.347,.297,.087,.015);
      }
      p.rod(0x6d4a43,[-.045,.35,.257],[.046,.35,.257],.028);
      p.rod(0xb3a58e,[-.28,.20,.132],[-.23,.36,.19],.017);
      break;
    }
    case 'arqueiro': {
      p.ball(0x45665e,0,.34,-.094,.35,.245,.278);
      p.poly(0x557565,0,.384,-.027,[[-.37,-.21],[-.22,.11],[0,.28],[.22,.11],[.37,-.21],[.23,-.20],[.07,.045],[-.07,.045],[-.23,-.20]],.14,.026);
      p.tube(0x9f9762,[[-.33,.169,.14],[-.24,.39,.19],[0,.54,.18],[.24,.39,.19],[.33,.17,.14]],.026);
      p.tube(0x594e44,[[-.19,.17,.248],[-.035,.10,.312],[.14,.105,.293],[.28,.18,.20]],.023);
      p.rod(0x6f5046,[.26,.32,-.04],[.46,.56,-.10],.022);
      p.poly(0xdcae64,.42,.52,-.055,[[-.02,-.09],[.10,.14],[.14,.0],[.04,-.10]],.022,.006,0,.06,-.19);
      break;
    }
    case 'cartografo': {
      // Let the crown, ribbon and brim lean together above the spectacles.
      const canvas=0xbda06b, brim=0xd9bf81;
      uniformProfile(p,[
        [.544,0,-.040,.068,.055,canvas],
        [.530,0,-.040,.146,.119,canvas],
        [.493,0,-.039,.233,.192,canvas],
        [.445,0,-.034,.300,.247,canvas],
        [.421,0,-.030,.318,.265,canvas],
        [.417,0,-.028,.321,.268,0x6e796e],
        [.379,0,-.020,.330,.277,0x6e796e],
        [.376,0,-.019,.333,.281,brim],
        [.368,0,.009,.413,.325,brim],
        [.354,0,.026,.461,.353,brim],
        [.341,0,.026,.452,.346,brim],
        [.327,0,.012,.350,.287,0xbda06b],
        [.328,0,-.010,.265,.208,0xbda06b],
      ],32);
      p.geometries.at(-1).translate(0,-.354,0).rotateZ(-.08).translate(0,.354,0);
      p.box(0x538e91,.024,.396,.251,.091,.052,.027,-.08);
      p.ring(0x7c583d,-.13,.183,.272,.114,.022);
      p.ring(0x7c583d,.135,.187,.273,.112,.022);
      p.rod(0x947954,[-.024,.197,.277],[.025,.204,.277],.016);
      p.tube(d.trim,[[.242,.21,.22],[.32,.066,.18],[.25,-.038,.10]],.010);
      break;
    }
    case 'ilusionista': {
      p.ball(0x35294d,0,.368,.004,.422,.04,.323,-.08);
      p.cyl(0x3d3156,0,.523,-.019,.246,.287,.292);
      p.ball(0x56406d,0,.675,-.018,.246,.035,.226);
      p.ring(0x8f4974,0,.414,-.02,.28,.040,Math.PI/2,0,0,1,.9);
      p.gem(0xe7b96f,0,.445,.253,.10,.078,.033,.10);
      for(let i=-1;i<=1;i++){
        const a=i*.65;
        p.gem(0xb896cf,.251*Math.sin(a),.61,.251*Math.cos(a)-.018,.026,.041,.018,i*.20);
      }
      p.ring(0xd6b66c,.134,.185,.287,.106,.014);
      // Seat the hanging chain in the monocle's rigid metal frame.
      p.tube(0xd6b66c,[[.209,.110,.287],[.265,.051,.265],[.29,.011,.23],[.26,-.145,.09]],.008);
      p.ball(0xd6b66c,.209,.110,.287,.012);
      p.poly(0x392f50,-.02,-.002,.30,[[-.21,.04],[-.08,.085],[0,.04],[.08,.077],[.19,.04],[.11,-.026],[0,-.01],[-.12,-.024]],.023,.008);
      break;
    }
    case 'zelador': {
      cap(p,d,0x657d6f,.383);
      p.ball(0xe9aa55,-.025,.406,-.02,.31,.09,.241,.04);
      p.ball(0x455b62,.00,.327,.22,.33,.029,.208);
      p.poly(0xe7c886,0,.403,.247,[[-.10,-.058],[.10,-.058],[.02,.077]],.030,.009);
      p.box(0x44555a,.012,.407,.275,.024,.067,.013);
      p.ball(0x43575e,.013,.359,.28,.015,.015,.01);
      break;
    }
    case 'faroleiro': {
      // A weathered copper lantern cap with the light cage open at the front.
      p.ball(0x4a4654,0,.375,.02,.408,.098,.345);
      p.cyl(0x8b6552,0,.435,-.045,.286,.35,.14);
      p.cyl(0x654a41,0,.524,-.045,.264,.283,.068);
      p.ring(0xc29259,0,.514,-.045,.280,.009,Math.PI/2);
      p.cyl(0x8d765a,0,.57,-.045,.29,.30,.052);
      p.cyl(0xabe3d6,0,.685,-.045,.24,.24,.215);
      for(let i=0;i<8;i++){
        const a=i*TAU/8;
        p.rod(0x735f5a,[.268*Math.sin(a),.568,-.045+.268*Math.cos(a)],[.268*Math.sin(a),.786,-.045+.268*Math.cos(a)],.028);
      }
      p.cyl(0x755b58,0,.827,-.045,.05,.33,.195);
      p.ring(d.trim,0,.805,-.045,.27,.029,Math.PI/2);
      p.ball(0xb7a477,0,.928,-.046,.073,.067,.073);
      p.ring(d.trim,-.37,.045,.060,.064,.020);
      break;
    }
  }
};

function harness(p,d,s,width=.045,y=1.11){
  p.tube(0x665448,[[s*.22*d.wide,1.42,.13],[s*.18*d.wide,1.30,.225],
    [s*.13*d.wide,y,.242],[s*.14*d.wide,.81,.20]],width,11);
  p.box(d.trim,s*.15*d.wide,y+.06,.28,width*1.55,.076,.037,s*.09);
}
function badgeHex(p,x,y,z,r,c){
  const pts=Array.from({length:6},(_,i)=>[Math.sin(i*TAU/6)*r,Math.cos(i*TAU/6)*r]);
  p.poly(c,x,y,z,pts,.025,.008);
  p.poly(0xc58440,x,y,z+.018,pts.map(v=>v.map(n=>n*.68)),.013,.004);
}
const originalTorso=torso;
torso=function(p,id,d){
  originalTorso(p,id,d);
  const w=d.wide;
  switch(id) {
    case 'apicultor': {
      p.poly(0xf5ddac,0,1.16,.225,[[-.29*w,.19],[.29*w,.19],[.23,-.25],[-.23,-.25]],.037,.017);
      for(let row=0;row<3;row++)for(let col=-1;col<=1;col++)badgeHex(p,col*.13+(row%2)*.05,1.23-row*.116,.273,.064,row===1?0xe5c582:0xf1d289);
      for(const s of [-1,1]){
        harness(p,d,s,.037);
        p.cyl(0xa9834b,s*.19,1.1,-.243,.125,.132,.47);
        p.ball(0xc5a65b,s*.19,1.355,-.243,.127,.057,.128);
        p.ring(d.trim,s*.19,1.02,-.243,.126,.025,Math.PI/2);
        p.ring(0xdbad59,s*.19,1.26,-.243,.126,.021,Math.PI/2);
      }
      break;
    }
    case 'maquinista': {
      p.poly(0x678597,0,1.153,.231,[[-.27,.208],[.27,.208],[.18,-.24],[-.18,-.24]],.047,.014);
      for(let j=0;j<6;j++)p.tube(0x8ca3a2,[[-.25,1.3-j*.07,.248],[0,1.31-j*.07,.279],[.22,1.3-j*.07,.249]],.008);
      for(const s of [-1,1]){
        harness(p,d,s,.043);
        p.box(0x425c6f,s*.26,.89,.171,.15,.20,.077,s*.19);
      }
      p.cyl(0x545964,0,1.13,-.255,.21,.21,.48);
      for(const y of [.93,1.32])p.ring(0xc0905e,0,y,-.255,.21,.031,Math.PI/2);
      p.rod(0x996f4e,[0,1.32,-.24],[.25,1.47,-.26],.075,.062);
      p.cyl(STEEL,.25,1.50,-.26,.084,.085,.12);
      break;
    }
    case 'ferreiro': {
      p.poly(0x795540,0,1.12,.314,[[-.27*w,.27],[.27*w,.27],[.25*w,-.32],[.16,-.41],[-.18,-.36],[-.27*w,-.31]],.055,.025);
      const front=facing(p.geometries.at(-1));
      for(const s of [-1,1]){
        const x=s*.19*w;
        p.tube(0x5e4d43,[[s*.28*w,1.40,-.009],[s*.23*w,1.32,front(s*.23*w,1.32)],[x,1.18,front(x,1.18)]],.045);
        for(let i=0;i<3;i++){
          const y=1.19-i*.142;
          bolt(p,x,y,front(x,y)+(i===0?.044:.005),0xc49e68,.032);
        }
      }
      const z=front(0,1.01)+.009;
      p.box(0x4e5356,0,1.01,z,.30,.14,.055,.02);
      p.tube(0xe1b263,[[-.12,.99,z+.028],[-.04,1.02,z+.033],[.025,.98,z+.033],[.12,1.04,z+.028]],.015);
      break;
    }
    case 'arqueiro': {
      p.poly(0x60725c,0,1.20,.225,[[-.27,.19],[.21,.19],[.19,-.19],[-.20,-.25]],.042,.012);
      p.tube(0x6d583f,[[-.27,1.38,.15],[-.09,1.17,.27],[.10,1.00,.255],[.24,.83,.16]],.035);
      p.box(d.trim,.06,1.055,.289,.075,.068,.023,.62);
      // A continuous leather quiver on the back strap. The shafts,
      // fletchings and rolled rim share its tilted axis.
      const q=(t,u=0,v=0)=>[.071+.224*t+.91*u,.998+.473*t-.39*u,-.439-.025*t+v];
      // The quiver rests outside the cloak. Two leather loops bridge the
      // gap to the shoulder strap, leaving the lower hem free to move.
      for(const t of [.28,.81]){
        // Run the two cinches around the quiver and back under the
        // shoulder, with a single brass rivet on each exposed side.
        const [x,y]=q(t),radius=.088+.036*t;
        p.poly(0x5b4032,x,y,-.327,[[-.047,-.017],[-.032,-.037],[.043,-.037],[.051,-.02],
          [.051,.02],[.04,.037],[-.039,.037],[-.047,.018]],.116,.010,0,0,-.44);
        for(const s of [-1,1]){
          const [a,b]=q(t,.046*s);
          p.tube(0x69402e,[[a*.55,b-.045,-.095],[a*.87,b-.01,-.255],
            q(t,s*.061,.110),q(t,s*radius,.032),q(t,s*radius,-.024)],.020);
          p.ball(0xd3a95d,...q(t,s*radius,-.013),.022);
        }
      }
      p.rod(0x73513b,q(0),q(1),.081,.117,16);
      p.rod(0x4e3c30,q(.955),q(1.045),.12,.123,16);
      p.rod(d.trim,q(.975),q(1.007),.124,.124,16);
      p.rod(0xa17749,q(-.02),q(.073),.087,.091,16);
      for(const t of [.28,.81]) p.rod(0x59402f,q(t-.031),q(t+.031),.087+.036*t,.090+.036*t,16);
      for(const [offset,depth,tip,slope] of [[-.061,-.015,1.69,-.10],[0,-.044,1.55,0],[.055,.026,1.61,.055]]){
        const shaft=t=>q(t,offset+(t-1)*slope,depth);
        p.rod(0xad8660,shaft(.96),shaft(tip),.013);
        for(const sign of [-1,1]) p.poly(sign<0?0xebe1ac:0xb3bb78,...shaft(tip-.131),
          [[0,-.076],[sign*.031,-.027],[sign*.035,.085],[0,.052]],.012,.002,0,0,-.40-slope*1.75);
      }
      break;
    }
    case 'cartografo': {
      p.poly(0xa38f68,0,1.14,.218,[[-.25,.205],[.23,.205],[.20,-.23],[-.18,-.23]],.018,.006);
      harness(p,d,-1,.041);
      for(const s of [-1,1]){
        p.box(0xc9b582,s*.18,.98,.231,.16,.16,.065,s*.08);
        p.box(d.trim,s*.18,1.04,.268,.16,.038,.018,s*.08);
      }
      p.cyl(0xd8bd8b,.18,1.16,-.24,.12,.115,.61,0,0,-.19);
      p.ring(0x785b4c,.18,1.12,-.24,.12,.018,Math.PI/2,0,-.19);
      p.ring(d.trim,-.15,1.25,.278,.061,.012);
      p.gem(0x487b80,-.15,1.25,.292,.03,.051,.014,-.35);
      break;
    }
    case 'ilusionista': {
      p.poly(0xe4cebe,0,1.17,.225,[[-.12,.21],[.12,.21],[.10,-.12],[0,-.25],[-.10,-.12]],.04,.008);
      const front=facing(p.geometries.at(-1));
      for(const s of [-1,1]){
        p.poly(0x7f526e,s*.19,1.26,.229,[[0,.15],[s*.12,.06],[0,-.23],[-s*.10,-.02]],.034,.012);
        p.poly(d.coat,s*.16,1.31,.273,[[0,.08],[s*.10,.14],[s*.10,-.06],[0,-.03]],.045,.008);
      }
      p.gem(0xf3b079,0,1.308,front(0,1.308)+.004,.056,.047,.024);
      for(let i=0;i<3;i++){
        const y=1.15-i*.10;
        p.gem(d.trim,0,y,front(0,y)+.003,.024,.028,.018);
      }
      break;
    }
    case 'zelador': {
      p.poly(0x39646c,0,1.11,.226,[[-.24,.22],[.24,.22],[.24,-.24],[-.24,-.24]],.052,.016);
      for(const s of [-1,1]){
        p.rod(0xe5a95a,[s*.24,1.42,.11],[s*.16,1.26,.263],.037);
        p.rod(0xe5a95a,[s*.16,1.26,.263],[s*.16,1.05,.281],.037);
        p.box(0x72594b,s*.16,1.15,.30,.088,.068,.035);
      }
      p.poly(0xe5b65e,0,1.125,.250,[[-.075,-.06],[.075,-.06],[0,.06]],.023,.006);
      const badge=facing(p.geometries.at(-1));
      p.rod(0x354850,[0,1.14,badge(0,1.14)],[0,1.10,badge(0,1.10)],.008);
      p.ball(0x354850,0,1.081,badge(0,1.081),.010);
      break;
    }
    case 'faroleiro': {
      p.poly(0xe1caac,0,1.14,.298,[[-.37*w,.20],[.37*w,.20],[.24*w,-.30],[-.24*w,-.30]],.072,.025);
      // Bold maritime stripes even when the figure is viewed from afar.
      for(let j=0;j<2;j++)p.poly(0xa65d54,0,1.23-j*.24,.346,[[-.35*w,.085],[.35*w,.085],[.31*w,-.075],[-.31*w,-.075]],.033,.012);
      for(const s of [-1,1]){
        p.ball(0x574957,s*.39*w,1.345,.015,.177,.19,.216);
        p.ring(d.trim,s*.39*w,1.345,.11,.15,.032);
        p.tube(0x886b59,[[s*.34*w,1.38,.23],[s*.29*w,1.18,.36],[s*.23*w,.82,.29]],.066);
        p.gem(d.trim,s*.25*w,1.04,.38,.052,.074,.031);
      }
      p.cyl(0x675564,0,1.16,-.326,.265,.25,.63);
      p.cyl(0xccab7a,0,1.43,-.326,.285,.28,.072);
      p.cyl(0xc99c64,0,.92,-.326,.292,.286,.070);
      p.ring(0x875b56,0,1.19,-.326,.28,.055,Math.PI/2);
      break;
    }
  }
};

const originalUpperArm=upperArm;
upperArm=function(p,id,d,side){
  originalUpperArm(p,id,d,side);
  if(!['apicultor','maquinista','ferreiro','arqueiro','cartografo','ilusionista','zelador','faroleiro'].includes(id)) return;
  const r=d.big?.175:.108;
  if(id==='ferreiro'||id==='faroleiro'){
    // Rounded pauldrons with a rolled edge and a raised metal badge.
    const w=r*(id==='faroleiro'?1.53:1.39);
    uniformProfile(p,[
      [.141,0,0,w*.26,w*.22,0x7a727a],
      [.110,0,0,w*.72,w*.65,0x64626b],
      [.048,side*.012,0,w*.95,w*.91,0x555661],
      [-.049,side*.018,.005,w,w*.97,0x555661],
      [-.078,side*.018,.005,w*1.02,w*.98,d.trim],
      [-.106,side*.018,.005,w,w*.97,0x393846],
      [-.124,side*.018,.005,w*.83,w*.81,0x393846],
    ],18);
    p.gem(d.trim,side*.027,.015,w*.926,.048,.060,.029);
  } else {
    p.ring(d.trim,0,-.13,.006,r*1.07,.018,Math.PI/2);
    if(id==='maquinista')p.ring(0xb5bda8,0,-.20,.01,r*.97,.013,Math.PI/2);
  }
};
const originalRightWeapon=rightWeapon;
rightWeapon=function(p,id,d,y){
  originalRightWeapon(p,id,d,y);
  if(id==='marujo') {
    p.rod(0x76502e,[.027,y-.45,.13],[.027,y-.292,.13],.029,.032);
    p.rod(d.trim,[.027,y-.421,.13],[.027,y-.40,.13],.040);
  }
  switch(id){
    case 'apicultor': {
      p.rod(0x8b6341,[0,y,.15],[0,y+.045,.50],.057,.075);
      p.ball(0xd8ad5a,0,y+.06,.362,.14,.135,.17);
      for(let j=0;j<3;j++) p.ring(0x987449,0,y+.06,.262+j*.064,.134-j*.007,.022);
      p.ring(d.trim,0,y+.06,.532,.082,.028);
      p.ball(0x5b4b3b,0,y+.06,.54,.051,.050,.019);
      break;
    }
    case 'ferreiro': {
      p.cyl(0x62626b,0,y,.28,.14,.14,.38,Math.PI/2);
      p.ring(0xb88a54,0,y,.47,.132,.027);
      p.rod(STEEL,[0,y,.453],[0,y,.68],.058,.041);
      p.rod(0x82634a,[0,y,.65],[0,y,.679],.046,.068);
      p.ring(0x82634a,0,y,.68,.062,.016);
      p.box(0x856548,0,y+.15,.25,.16,.08,.17);
      break;
    }
    case 'cartografo': {
      p.ball(0x8b714c,0,y+.01,.262,.154,.104,.146);
      p.ring(0xe3c189,0,y+.095,.27,.13,.028,Math.PI/2);
      p.ball(0xeee0b4,0,y+.096,.274,.110,.023,.11);
      p.gem(0x438a86,0,y+.117,.28,.031,.019,.092);
      break;
    }
    case 'ilusionista': {
      p.rod(0x3d3454,[0,y-.14,.117],[0,y+.44,.17],.030,.022);
      p.rod(0xe7ceaf,[0,y+.36,.16],[0,y+.46,.17],.030,.023);
      p.gem(0xe1a0d1,0,y+.51,.17,.041,.063,.04);
      break;
    }
    case 'zelador': {
      p.rod(0xc2a87a,[0,y+.66,.127],[0,y-.64,.15],.038,.038);
      p.cyl(0x6a837d,0,y-.52,.15,.070,.077,.13);
      for(let i=0;i<10;i++){
        const a=i*TAU/10; p.tube(i%2?0xb7c4b1:0x90afaa,[[.05*Math.sin(a),y-.58,.15+.05*Math.cos(a)],[.16*Math.sin(a),y-.68,.15+.15*Math.cos(a)],[.21*Math.sin(a),y-.83,.15+.19*Math.cos(a)]],.024);
      }
      break;
    }
    case 'faroleiro': {
      p.cyl(0x625a62,0,y,.22,.17,.19,.40,Math.PI/2);
      p.cyl(0xa77e5d,0,y,.44,.225,.17,.24,Math.PI/2);
      p.ring(d.trim,0,y,.57,.197,.041);
      p.ball(0xffcb74,0,y,.588,.163,.155,.032);
      for(let i=0;i<8;i++){const a=i*TAU/8;bolt(p,.19*Math.sin(a),y+.19*Math.cos(a),.600,GOLD,.026);}
      break;
    }
  }
};
const originalLeftWeapon=leftWeapon;
leftWeapon=function(p,id,d,y){
  originalLeftWeapon(p,id,d,y);
  switch(id){
    case 'ferreiro':
      // The head extends beyond the grip, away from the smith's elbow.
      p.rod(0x80513b,[0,y+.15,.12],[0,y-.52,.12],.051);
      for (const h of [.14,-.16,-.34]) p.cyl(0xc78a49,0,y+h,.12,.066,.066,.047);
      p.box(0x52515c,0,y-.46,.12,.35,.23,.26);
      p.box(0x99919a,0,y-.46,.25,.28,.17,.035);
      p.box(0xd0bf96,.167,y-.46,.12,.080,.245,.28);
      p.rod(0x857458,[-.13,y-.46,.12],[-.325,y-.50,.12],.116,.044);
      p.gem(0xe3a03f,0,y-.46,.274,.055,.061,.025);
      break;
    case 'cartografo': {
      // The fist wraps around the rolled lower edge, near the inside end.
      // Cant the sheet outward so it opens away from the sleeve and chest.
      const angle=.20, gripY=y-.024;
      const point=(x,h,z)=>[x*Math.cos(angle)-h*Math.sin(angle),
        gripY+x*Math.sin(angle)+h*Math.cos(angle),z];
      p.poly(0xe9d8ab,0,gripY,.198,[[-.345,.32],[.072,.33],[.068,0],[-.315,.012]],.022,.008,0,0,angle);
      p.rod(0x9e784f,point(-.315,.012,.184),point(.072,0,.184),.032);
      p.tube(0x769b91,[point(-.285,.085,.218),point(-.19,.21,.218),
        point(-.10,.085,.218),point(.018,.145,.218)],.011);
      p.ring(0xa86b47,...point(-.045,.229,.217),.043,.008);
      break;
    }
    case 'ilusionista':
      for(let i=0;i<5;i++){
        p.box(0xf1dcbd,(i-2)*.035,y+.052+i*.013,.170+i*.008,.088,.166,.018,-.32+(i-2)*.25);
        p.gem(i%2?0x9b567e:0x625b81,(i-2)*.035,y+.075+i*.013,.184+i*.008,.022,.028,.009);
      }
      break;
    case 'zelador': {
      const gripY=y;
      y-=.154;
      p.cyl(0xce9e4c,0,y-.20,.18,.19,.14,.30);
      p.ring(0x687267,0,y-.055,.18,.19,.022,Math.PI/2);
      p.cyl(0x8ebeb3,0,y-.063,.18,.158,.158,.025);
      p.tube(STEEL,[[-.18,y-.07,.18],[-.14,gripY-.02,.13],[-.08,gripY,.122],
        [.08,gripY,.122],[.14,gripY-.02,.13],[.18,y-.07,.18]],.016);
      p.box(0xe7d493,0,y-.20,.33,.13,.105,.02);
      break;
    }
    case 'faroleiro':
      p.tube(0x7d7561,[[-.17,y+.047,.16],[-.16,y+.22,.14],[-.10,y+.265,.122],
        [.10,y+.265,.122],[.16,y+.22,.14],[.17,y+.047,.16]],.036);
      p.cyl(0x6a585a,0,y-.10,.16,.18,.19,.39);
      p.ring(d.trim,0,y+.08,.16,.18,.028,Math.PI/2);
      p.ring(d.trim,0,y-.28,.16,.191,.026,Math.PI/2);
      for(let i=0;i<5;i++){const a=i*TAU/5;p.rod(0x9f7959,[.18*Math.sin(a),y+.09,.16+.18*Math.cos(a)],[.188*Math.sin(a),y-.27,.16+.188*Math.cos(a)],.024);}
      p.ball(0xf4d58b,0,y-.105,.28,.106,.143,.045);
      break;
  }
};

// Equipment with independent inertia. The lantern's Fresnel prism sweeps while
// the boss turns, and the magician's coat tails lag behind his torso.
const originalSculpt=sculpt;
sculpt=function(id,d){
  const pieces=originalSculpt(id,d);
  const add=(name,parent,position,draw)=>{
    const part=new Sculpture();draw(part);pieces[name]={geometry:part.finish(),position,parent};
  };
  if(id==='faroleiro'){
    add('beacon','head',[0,.683,-.045],p=>{
      p.cyl(0xc5b07e,0,0,0,.164,.164,.16,Math.PI/2);
      p.ball(0xffdf91,0,0,.086,.163,.133,.058);
      for(let i=0;i<3;i++)p.ring(0xeec67c,0,0,.124,.06+i*.04,.012);
      p.ball(0xeef6d2,0,0,.145,.045,.045,.011);
    });
  }
  if(id==='ilusionista'){
    add('cape','upper',[0,1.40-.8,-.22],p=>{
      p.poly(0x59344e,0,0,0,[[-.24,0],[.24,0],[.34,-.55],[.20,-.82],[0,-.55],[-.21,-.84],[-.33,-.56]],.047,.024);
      p.tube(0x9d6993,[[.24,0,.02],[.27,-.33,.02],[.33,-.55,.02],[.20,-.82,.02]],.018);
      p.tube(0x9d6993,[[-.24,0,.02],[-.27,-.33,.02],[-.33,-.55,.02],[-.21,-.84,.02]],.018);
    });
  }
  if(id==='arqueiro'){
    // The grip is centred between the fingers instead of on the forearm.
    // Limbs and string segments have their own pivots; the arrow's origin is
    // its nock and +Z points at the target.
    add('npc-bow','leftHand',[0,0,.116],p=>{
      p.rod(0xa7794d,[0,-.19,0],[0,.19,0],.045,.041);
      for(let i=0;i<6;i++)p.ring(0x74523e,0,-.09+i*.036,0,.043,.010,Math.PI/2);
      p.rod(d.trim,[0,.11,0],[0,.17,.015],.047,.037);
    });
    for(const side of [-1,1]){
      const name=side===1?'npc-bow-upper':'npc-bow-lower';
      const points=[[0,0,0],[0,side*.12,.08],[0,side*.25,.09],[0,side*.37,-.012],[0,side*.44,-.155]];
      add(name,'npc-bow',[0,side*.17,0],p=>{
        p.tube(0xa7794d,points,.037,16);
        p.tube(0xc5a66d,points.map(([x,y,z])=>[x-.018,y,z+.018]),.013,16);
        p.rod(d.trim,points[3],points[4],.033,.014);
        p.ring(0xd2b478,0,side*.44,-.155,.023,.008,Math.PI/2);
      });
      add(side===1?'npc-string-upper':'npc-string-lower','npc-bow',[0,side*.61,-.155],p=>{
        p.rod(0xd2b478,[0,0,0],[0,-side*.61,0],.006,.006,8);
      });
    }
    add('npc-arrow','npc-bow',[.06,.099,-.155],p=>{
      p.rod(0x976c45,[0,0,0],[0,0,.80],.012,.009);
      p.rod(STEEL,[0,0,.79],[0,0,.90],.036,.003,5);
      for(let i=0;i<3;i++){
        p.poly(0xe8c88d,0,0,.06,[[0,-.04],[.052,-.025],[.032,.08],[0,.10]],.012,.003,Math.PI/2,0,i*TAU/3);
      }
      p.ring(d.trim,0,0,.01,.018,.006);
    });
    add('cloak','upper',[0,1.32-.8,-.19],p=>{
      p.poly(0x647769,0,0,0,[[-.23,.05],[.19,.06],[.28,-.44],[.15,-.72],[-.07,-.62],[-.28,-.48]],.041,.017);
      p.tube(0x9d9a6c,[[.19,.06,.026],[.26,-.34,.026],[.28,-.44,.026],[.15,-.72,.026]],.013);
    });
  }
  return pieces;
};

// Finishing on the carried equipment remains attached to the same forearm
// pivot as the original grip. Leave the muzzle, blade point and moving parts
// at their measured positions.
const recruitRightWeapon=rightWeapon;
rightWeapon=function(p,id,d,y){
  recruitRightWeapon(p,id,d,y);
  switch(id){
    case 'marujo':
      for(const h of [-.26,-.21,.135,.177])p.cyl(0x664938,.027,y+h,.13,.036,.036,.019);
      p.rod(0x526c77,[-.157,y-.377,.152],[.027,y-.443,.152],.010,.010,6);
      p.rod(0x526c77,[.027,y-.443,.152],[.201,y-.378,.152],.010,.010,6);
      break;
    case 'cuspidor':
      p.ring(0x576b66,.028,y+.045,.24,.106,.010,Math.PI/2);
      p.ring(STEEL,.028,y+.157,.24,.068,.008,Math.PI/2);
      p.rod(0x53676a,[.116,y+.045,.24],[.094,y+.114,.24],.014,.012,8);
      break;
    case 'medico': {
      const a=[.02,y+.02,.28],b=[.02,y+.18,.49];
      for(const t of [.18,.82]){
        const at=a.map((v,i)=>THREE.MathUtils.lerp(v,b[i],t));
        const axis=V(...b).sub(V(...a)).normalize();
        const g=new THREE.TorusGeometry(.072,.009,6,16);
        g.applyQuaternion(new THREE.Quaternion().setFromUnitVectors(V(0,0,1),axis));
        p.add(g,0x728c8d,...at);
      }
      for(let i=0;i<4;i++){
        const t=.23+.13*i;
        const at=a.map((v,j)=>THREE.MathUtils.lerp(v,b[j],t));
        p.rod(0x577779,[at[0]-.023,at[1]+.056,at[2]-.043],
          [at[0]+(i%2?.003:.018),at[1]+.056,at[2]-.043],.0045,.0045,5);
      }
      break;
    }
    case 'mergulhador':
      for(const z of [.32,.50])p.ring(0xb69457,.015,y+.020,z,.055,.011);
      for(const s of [-1,1])p.rod(0xa0b5af,[.015+s*.038,y+.045,.24],[.015+s*.037,y+.045,.48],.009,.008,6);
      // Seat the gauge's base in the stock and its brass band.
      p.cyl(0x51666d,-.046,y-.035,.305,.050,.050,.025,0,Math.PI/2,10);
      p.cyl(d.trim,-.062,y-.035,.305,.037,.037,.015,0,Math.PI/2,10);
      p.ball(0x455862,-.072,y-.035,.305,.014);
      break;
    case 'ninja':
      for(const h of [.075,.12,-.095])p.cyl(0x574256,0,y+h,.126,.040,.040,.019);
      p.rod(0x657680,[0,y-.192,.165],[.014,y-.52,.164],.008,.003,6);
      break;
    case 'geada':case 'matriarca':
      for(const h of [-.25,-.20,.14,.19])p.cyl(0x514257,.014,y+h,.177,.039,.039,.016);
      p.cyl(d.trim,.014,y+.655,.177,.065,.065,.031);
      for(const s of [-1,1])p.tube(0xb5a3a1,[[.014+s*.043,y+.577,.177],
        [.014+s*.075,y+.658,.198],[.014+s*.083,y+.738,.201]],.011,6);
      break;
    case 'mineiro':
      p.ring(0x9ba4a9,0,y,.17,.151,.013);
      for(let i=0;i<4;i++){
        const a=TAU*(i+.5)/4;
        p.ball(0xc0a06e,.158*Math.sin(a),y+.158*Math.cos(a),.25,.020);
      }
      break;
    case 'capitao':
      for(const h of [-.10,.10])p.cyl(0xa77e4e,0,y+h,.13,.051,.051,.027);
      // The ferrule bridges the leather grip and the heel of the blade.
      p.cyl(d.trim,0,y+.132,.13,.062,.056,.050);
      p.rod(0x647b83,[.027,y+.18,.154],[.033,y+.56,.155],.007,.003,6);
      break;
    case 'almirante':
      p.ring(0x8e7b61,0,y,.32,.195,.019);
      p.ring(0x53636c,0,y,.494,.190,.013);
      for(let i=0;i<6;i++){
        const a=i*TAU/6;
        p.ball(0xb39458,.19*Math.sin(a),y+.19*Math.cos(a),.417,.018);
      }
      break;
    case 'apicultor':
      p.ring(0x6a5844,0,y+.06,.539,.053,.008);
      p.ring(0xe3b55c,0,y+.06,.337,.138,.008);
      p.ring(0xe3b55c,0,y+.06,.404,.132,.008);
      p.rod(0x65594b,[-.052,y+.121,.39],[-.052,y+.137,.49],.013,.012,6);
      break;
    case 'ferreiro':
      p.ring(0x8e969a,0,y,.20,.139,.014);
      p.ring(0x4e5058,0,y,.37,.141,.013);
      p.ring(0xbda381,0,y,.659,.054,.009);
      for(const s of [-1,1])p.ball(d.trim,s*.13,y+.036,.403,.023);
      break;
    case 'cartografo':
      for(const s of [-1,1])p.rod(0xc6af77,[s*.055,y+.118,.275],[s*.084,y+.113,.275],.005,.005,5);
      p.ring(0x635a47,0,y-.022,.263,.137,.009,Math.PI/2);
      break;
    case 'ilusionista':
      for(const h of [-.094,.13,.32])p.cyl(0xc8ab79,0,y+h,.117+(h+.14)*.09,.030,.030,.018);
      p.cyl(0xbf9a64,0,y+.447,.17,.031,.031,.023);
      break;
    case 'zelador':
      for(const h of [.19,.25,.32,-.20,-.27])p.cyl(0x8c6b4a,0,y+h,.14,.041,.041,.027);
      p.ring(0x53666b,0,y-.48,.15,.071,.010,Math.PI/2);
      break;
    case 'faroleiro':
      p.ring(0x463f47,0,y,.27,.187,.017);
      p.ring(0x8d725f,0,y,.43,.205,.013);
      p.ring(0xebbb73,0,y,.596,.155,.012);
      break;
  }
};
const recruitLeftWeapon=leftWeapon;
leftWeapon=function(p,id,d,y){
  const start=p.geometries.length;
  // The lantern hangs from the transverse bar in the centre of the palm.
  // Lower the housing, lens, rails and both finishing rings together.
  if(id==='faroleiro')y-=.28;
  recruitLeftWeapon(p,id,d,y);
  switch(id){
    case 'escudo': {
      // Eight edge segments reinforce the road sign without adding a second
      // shield or obstructing the diagonal insignia.
      const edge=Array.from({length:9},(_,i)=>[.360*Math.cos((i+.5)*TAU/8),
        y+.14+.379*Math.sin((i+.5)*TAU/8),.31]);
      for(let i=0;i<8;i++)p.rod(0x77858b,edge[i],edge[i+1],.010,.010,6);
      // Clear the knuckles and cuff. Both feet of the horizontal grip
      // seat in the rear plate on either side of the fist.
      for(const g of p.geometries.slice(start))g.translate(0,0,.09);
      p.rod(0x674c3e,[-.114,y,.122],[.114,y,.122],.032);
      for(const s of [-1,1]){
        p.rod(STEEL,[s*.112,y,.122],[s*.112,y,.291],.024);
      }
      break;
    }
    case 'ninja':
      for(const h of [.075,.12,-.095])p.cyl(0x574256,0,y+h,.126,.040,.040,.019);
      p.rod(0x657680,[0,y-.181,.158],[.014,y-.49,.158],.008,.003,6);
      break;
    case 'capitao':case 'almirante': {
      p.ring(0xb98d55,0,y-.087,.16,id==='almirante'?.071:.047,.008);
      // The admiral's thicker hook carries this pin on its front face.
      const z=id==='almirante'?.210:.178;
      p.rod(0xc6d2ca,[0,y-.17,z],[0,y-.245,z],.012,.010,6);
      break;
    }
    case 'ferreiro':
      p.ring(0x5e4d3f,0,y-.375,.12,.062,.013,Math.PI/2);
      for(const s of [-1,1])p.rod(0x9a946f,[s*.10,y-.537,.270],[s*.10,y-.392,.270],.009,.009,6);
      break;
    case 'faroleiro':
      p.ring(0x6b695e,0,y-.31,.16,.185,.018,Math.PI/2);
      p.ring(0xd1aa6c,0,y+.08,.16,.122,.010,Math.PI/2);
      break;
  }
};
