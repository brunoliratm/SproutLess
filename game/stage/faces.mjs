// The kits use box faces for panels, beams and trim. Where two rectangles
// occupy the very same plane, cut the later detail out of the backing face.
// This preserves the external surface, including the exact depth seen by
// hitscan and shadows. No depth offsets or extra draw calls at runtime.

function subtract(a,b,pieces) {
    const l=Math.max(a.l,b.l), r=Math.min(a.r,b.r);
    const t=Math.max(a.t,b.t), d=Math.min(a.d,b.d);
    if(l>=r || t>=d){pieces.push(a);return;}
    if(a.l<l)pieces.push({...a,r:l});
    if(a.r>r)pieces.push({...a,l:r});
    if(a.t<t)pieces.push({l,r,t:a.t,d:t});
    if(a.d>d)pieces.push({l,r,t:d,d:a.d});
}

function panel(mesh,i) {
    // BoxGeometry shares the diagonal of the two triangles (b,c).
    const {indices:idx,vertices:v}=mesh;
    if(idx[i+1]!==idx[i+3] || idx[i+2]!==idx[i+5])return;
    const a=v[idx[i]],b=v[idx[i+1]],c=v[idx[i+2]],d=v[idx[i+4]];
    const k=Math.abs(a[3])===32767?0:Math.abs(a[4])===32767?1:2;
    const u=(k+1)%3,w=(k+2)%3;
    if(Math.abs(a[k+3])!==32767 || a[u+3] || a[w+3])return;
    for(const q of [b,c,d]){
        for(let j=3;j<9;j++)if(a[j]!==q[j])return;
        if(q[k]!==a[k])return;
    }
    if(a[u]===d[u] || a[w]===d[w])return;
    if(!(a[u]===b[u] && a[w]===c[w] && d[u]===c[u] && d[w]===b[w] ||
         a[u]===c[u] && a[w]===b[w] && d[u]===b[u] && d[w]===c[w]))return;
    const rect={l:Math.min(a[u],d[u]),r:Math.max(a[u],d[u]),
        t:Math.min(a[w],d[w]),d:Math.max(a[w],d[w])};
    return {mesh,i,k,u,w,a,rect};
}

function replace(face,pieces) {
    const {mesh,i,k,u,w,a}=face;
    const idx=[];
    for(const {l,r,t,d} of pieces){
        const n=mesh.vertices.length;
        for(const [x,y] of [[l,t],[r,t],[l,d],[r,d]]){
            const q=a.slice();
            q[u]=x;q[w]=y;
            mesh.vertices.push(q);
        }
        if(a[k+3]>0)idx.push(n,n+1,n+2,n+1,n+3,n+2);
        else idx.push(n,n+2,n+1,n+2,n+3,n+1);
    }
    mesh.patches.set(i,idx);
}

export function separateFaces(parts) {
    const planes=new Map();
    for(const mesh of parts){
        const m=mesh.motion;
        if(m.speed || m.bob || m.drift || m.origin)continue;
        mesh.patches=new Map();
        for(let i=0;i+5<mesh.indices.length;i+=3){
            const face=panel(mesh,i);
            if(!face)continue;
            const {k,a}=face;
            const key=k+'|'+a[k+3]+'|'+a[k];
            if(!planes.has(key))planes.set(key,[]);
            planes.get(key).push(face);
            i+=3;
        }
    }
    for(const faces of planes.values()){
        // Sweep along the first in-plane coordinate. Keep authoring order
        // for the visible detail even across material batches.
        faces.forEach((f,n)=>f.order=n);
        faces.sort((a,b)=>a.rect.l-b.rect.l);
        for(let i=0;i<faces.length;i++){
            const a=faces[i];
            for(let j=i+1;j<faces.length && faces[j].rect.l<a.rect.r;j++){
                const b=faces[j];
                if(a.rect.d<=b.rect.t || b.rect.d<=a.rect.t)continue;
                const [base,trim]=a.order<b.order?[a,b]:[b,a];
                const pieces=[];
                for(const piece of base.pieces??[base.rect])subtract(piece,trim.rect,pieces);
                base.pieces=pieces;
            }
            if(a.pieces)replace(a,a.pieces);
        }
    }
    for(const mesh of parts){
        if(!mesh.patches?.size)continue;
        const indices=[];
        for(let i=0;i<mesh.indices.length;){
            const patch=mesh.patches.get(i);
            if(patch){indices.push(...patch);i+=6;}
            else indices.push(mesh.indices[i++]);
        }
        mesh.indices=indices;
    }
}
