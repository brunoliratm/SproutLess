// Pontos de controle em metros (x, z). Cada ponta pertence a uma base.
// Reserve 1,30 m para cada lado do eixo, incluindo as curvas.
const controls = {
    vila: [[-27,7],[-19,7],[-12,11],[-5,10.5],[0,8],[0,0],[1.8,-2.8],[10,-3.7],[18,-3.7],[22,-7],[27,-7]],
    deserto: [[-30,-5],[-21.8,-5],[-21,5],[-13,9.475],[-6,3.5],[0,3.5],[4,-1.375],[11,-1.1],[17,6],[30,6]],
    neve: [[-27,10],[-16,10],[-9.275,10.2],[-4.985,5.66],[-1.5,4.8],[-1,-1.7],[4,-4.3],[13.57,-2.08],[17.295,-7.55],[15.32,-13.255],[20,-13.5],[27,-7.8]],
    neon: [[-30,-6],[-21,-6],[-18.775,-0.825],[-10,-1],[-8,4.5],[3,4.5],[4,10],[15,10],[22,6],[30,6]],
    farol: [[-27,8],[-19,8],[-13,13],[-5,13],[-3,7],[2.955,5.325],[6.49,-2.91],[12.18,-2.355],[15,-5],[20,-5],[21,-9],[27,-9]],
    ruinas: [[-27,11],[-15.55,12.6],[-12.4,5.375],[-10.125,3.725],[-4.6,1.675],[0,0],[4,5],[13,5],[22.2,2.225],[27,0.5]],
    vulcao: [[-30,-6],[-23,-6],[-20,-1],[-12,-1],[-10,3.9],[-2.89,2.96],[0.89,7.79],[7,8.5],[10,5],[17.005,5.025],[23,2],[30,2]],
    fungos: [[-27,-5],[-20,-5],[-15,0],[-6,0],[1,3],[2,11],[12,12],[20.465,10.41],[21,4],[27,4]],
    fazenda: [[-30,7],[-23,7],[-20,3.2],[-8,3.2],[-2,1.2],[1,-5],[7,-5],[13,0],[21,0],[24,-5],[30,-5]],
    canais: [[-27,-1],[-20.3,-1.5],[-17,-3.2],[-6,-3.2],[-3,3.7],[9,4],[14,-1],[19,-1],[23,5],[27,5]],
    porto: [[-30,-7],[-26.775,-7.825],[-21.45,-12.45],[-10,-12],[-0.9,-9.05],[-1,0],[11,0],[16,-3],[21,-3],[25,4],[30,4]],
    outono: [[-27,4],[-20.19,4],[-19.59,-2.6],[-11.785,-0.22],[-6.47,4.455],[3,6],[5,7.6],[12.165,8.66],[13.025,-4.105],[17.99,-5],[22,-9],[27,-9]],
};

// O centro da via faz curvas tangentes às retas. Os trilhos, a rota do
// carrinho e o minimapa usam exatamente os mesmos pontos em metros.
export function rounded(points, radius) {
    const path = [points[0]];
    let previous = 0;
    for (let i = 1; i + 1 < points.length; i++) {
        const [x,z] = points[i];
        const [ax,az] = points[i-1];
        const [bx,bz] = points[i+1];
        const a = Math.atan2(z-az, x-ax);
        const b = Math.atan2(bz-z, bx-x);
        const turn = Math.atan2(Math.sin(b-a), Math.cos(b-a));
        const cut = radius * Math.tan(Math.abs(turn)/2);
        if (cut + previous + .025 > Math.hypot(x-ax,z-az) ||
            cut + .025 > Math.hypot(bx-x,bz-z))
            throw new Error('Trecho curto demais para a curva do trilho');
        previous = cut;
        if (Math.abs(turn) < .015) { path.push([x,z]); continue; }
        const r = Math.sign(turn) * radius;
        const cx = x - cut*Math.cos(a) - r*Math.sin(a);
        const cz = z - cut*Math.sin(a) + r*Math.cos(a);
        const count = Math.ceil(Math.abs(turn) / .115);
        for (let j = 0; j <= count; j++) {
            const angle = a + turn * j / count;
            path.push([cx+r*Math.sin(angle),cz-r*Math.cos(angle)]);
        }
    }
    path.push(points.at(-1));
    return path;
}

// Mesma distância até cada bônus nos dois sentidos. Repartir um trecho não
// pode criar um segmento nulo no início da parada seguinte.
export function stations(path) {
    const meters = [0];
    for (let i=1; i<path.length; i++) {
        const [x,z] = path[i], [px,pz] = path[i-1];
        meters.push(meters[i-1] + Math.hypot(x-px,z-pz));
    }
    const total = meters.at(-1);
    const legs = [[],[],[]];
    let leg = 0;
    const fixed = p => p.map(x => +x.toFixed(5));
    for (let i=1; i<path.length; i++) {
        while (leg<2 && meters[i]>=total*(leg+1)/3) {
            const s = (total*(leg+1)/3-meters[i-1])/(meters[i]-meters[i-1]);
            const stop = path[i-1].map((x,axis) => x+s*(path[i][axis]-x));
            legs[leg++].push(fixed(stop));
        }
        if (leg===0 || meters[i]-total*leg/3 > .001)
            legs[leg].push(fixed(path[i]));
    }
    return { start:path[0], legs };
}

export const routes = Object.fromEntries(Object.entries(controls).map(([id, points]) => {
    return [id,stations(rounded(points,1.70))];
}));
