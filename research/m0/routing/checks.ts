const eps=1e-6
const same=(x,y)=>JSON.stringify(x)===JSON.stringify(y)
const sub=([x,y],[a,b])=>[x-a,y-b],cross=([x,y],[a,b])=>x*b-y*a
const dist=(x,y)=>Math.hypot(...sub(x,y))
const round=x=>Math.round(1000*x)/1000
const pct=(arr,p)=>[...arr].sort((x,y)=>x-y)[Math.ceil(p*arr.length)-1]
const overlap=([x,y,w,h],[a,b,u,v])=>Math.abs(x-a)<(w+u)/2-eps&&Math.abs(y-b)<(h+v)/2-eps
function enters([p,q],box){
  let lo=0,hi=1
  for(let i=0;i<2;i++){
    const a=box[i]-box[i+2]/2+eps,b=box[i]+box[i+2]/2-eps,d=q[i]-p[i]
    if(d===0){if(p[i]<a||p[i]>b)return false;continue}
    const s=(a-p[i])/d,t=(b-p[i])/d
    lo=Math.max(lo,Math.min(s,t));hi=Math.min(hi,Math.max(s,t))
  }
  return hi>lo
}
const contact=([x,y],[a,b,w,h])=>Math.abs(Math.max(Math.abs(x-a)-w/2,Math.abs(y-b)-h/2))<=0.04
function rays(points,i,p){
  if(dist(p,points[i])<eps)i--
  const j=i+1<points.length&&dist(p,points[i+1])<eps?i+2:i+1
  if(i<0||j>=points.length)return []
  return [points[i],points[j]].map(q=>Math.atan2(q[1]-p[1],q[0]-p[0]))
}
function comparePaths(a,b){
  const hits=new Set()
  let shared=false
  for(let i=0;i<a.length-1;i++)for(let j=0;j<b.length-1;j++){
    const p=a[i],q=b[j],r=sub(a[i+1],p),s=sub(b[j+1],q),v=sub(q,p),d=cross(r,s)
    if(Math.abs(d)<eps){
      if(Math.abs(cross(v,r))<eps){
        const k=Math.abs(r[0])>Math.abs(r[1])?0:1
        if(Math.min(Math.max(p[k],a[i+1][k]),Math.max(q[k],b[j+1][k]))-Math.max(Math.min(p[k],a[i+1][k]),Math.min(q[k],b[j+1][k]))>eps)shared=true
      }
      continue
    }
    const t=cross(v,s)/d,u=cross(v,r)/d
    if(t< -eps||t>1+eps||u< -eps||u>1+eps)continue
    const z=p.map((x,k)=>x+t*r[k])
    const angles=[...rays(a,i,z).map(x=>[x,0]),...rays(b,j,z).map(x=>[x,1])].sort(([x],[y])=>x-y)
    if(angles.length===4&&angles.every(([x,k],i)=>{
      const [y,h]=angles[(i+1)%4]
      return h!==k&&Math.abs(Math.sin((x-y)/2))>eps
    }))hits.add(z.map(x=>x.toFixed(5)).join(","))
  }
  return [hits.size,Number(shared)]
}
export function score(c,[boxes,paths]){
  const n=c.nodes.length,b=boxes.slice(0,n),labels=[],routes=[],bad={missing:0,overlap:0,labelCollision:0,routeBox:0,routeLabel:0,shared:0,detached:0,containment:0}
  let length=0,bends=0,crossings=0,ownLabel=0,slants=0
  const valid=x=>Array.isArray(x)&&x.every(Number.isFinite)
  if(boxes.length!==n+c.groups.length||!boxes.every(valid))throw Error("bad dimensions")
  for(let i=0;i<boxes.length;i++)for(let j=0;j<i;j++){
    if(i>=n&&j<n&&c.groups[i-n].members.includes(c.nodes[j].id)){
      if([0,1].some(k=>Math.abs(boxes[i][k]-b[j][k])>(boxes[i][k+2]-b[j][k+2])/2+eps))bad.containment++
    }else if(overlap(boxes[i],boxes[j]))bad.overlap++
  }
  for(const [i,e] of c.edges.entries()){
    const [x,y,z]=paths[i]??[]
    if(e.label){
      if(!valid([x,y]))bad.missing++
      else labels.push({i,r:[x,y,e.width,e.height]})
    }
    if(!z||z.length<2||!z.every(valid)){bad.missing++;continue}
    const p=z.filter((v,j)=>!j||dist(v,z[j-1])>eps)
    if(p.length<2){bad.missing++;continue}
    if(!contact(p[0],b[c.nodes.findIndex(n=>n.id===e.a)])||!contact(p.at(-1),b[c.nodes.findIndex(n=>n.id===e.b)]))bad.detached++
    routes.push({i,p,e})
  }
  for(const [i,l] of labels.entries())for(const m of [...b,...labels.slice(0,i).map(x=>x.r)])if(overlap(l.r,m))bad.labelCollision++
  for(const [idx,{i,p,e}] of routes.entries()){
    const segs=p.slice(1).map((v,k)=>[p[k],v])
    for(const [j,[u,v]] of segs.entries()){
      length+=dist(u,v)
      if(j&&Math.abs(cross(sub(v,u),sub(u,p[j-1])))>eps)bends++
      if(Math.min(...sub(u,v).map(Math.abs))>eps)slants++
    }
    for(const [j,r] of b.entries())if(![e.a,e.b].includes(c.nodes[j].id)&&segs.some(s=>enters(s,r)))bad.routeBox++
    for(const {i:k,r} of labels)if(segs.some(s=>enters(s,r)))k===i?ownLabel++:bad.routeLabel++
    for(const other of routes.slice(0,idx)){
      const [hits,shared]=comparePaths(other.p,p)
      crossings+=hits;bad.shared+=shared
    }
  }
  const bounds=[...boxes,...labels.map(x=>x.r),...routes.flatMap(r=>r.p.map(([x,y])=>[x,y,0,0]))]
  const dims=[0,1].map(k=>Math.max(...bounds.map(r=>r[k]+r[k+2]/2))-Math.min(...bounds.map(r=>r[k]-r[k+2]/2)))
  return {crossings,bends,slants,length:round(length),area:round(dims[0]*dims[1]),bad,ownLabel}
}
export function shift(c,scene,edited){
  const e=c.edges[c.split],v=c.nodes.flatMap(({id},j)=>[e.a,e.b].includes(id)?[]:[sub(edited[0][j],scene[0][j])])
  const offset=[0,1].map(k=>pct(v.map(x=>x[k]),.5))
  const raw=v.map(x=>Math.hypot(...x)),aligned=v.map(x=>dist(x,offset))
  return {total:v.length,moved:raw.filter(x=>x>eps).length,adjustedMoved:aligned.filter(x=>x>eps).length,median:round(pct(raw,.5)),max:round(Math.max(...raw)),adjustedMax:round(Math.max(...aligned))}
}
export function assess(c,scene){
  const m=score(c,scene),[boxes,routes]=scene
  const n=c.nodes.length
  const headers=c.groups.map((g,i)=>{
    const [x,y,w,h]=boxes[n+i]
    return [x,y-h/2+12,g.label.length*7+10,16]
  })
  const labels=c.edges.flatMap((e,i)=>e.label&&routes[i]?[[routes[i][0],routes[i][1],e.width,e.height]]:[])
  const lines=routes.map(([x,y,p])=>p.slice(1).map((q,i)=>[p[i],q]))
  const bad=m.bad
  Object.assign(bad,{detached:0,nonNormal:0,arrow:0,header:0,self:0,ownLabel:m.ownLabel,slants:m.slants})
  for(const [j,h] of headers.entries()){
    const g=boxes[n+j]
    if(g[2]<h[2]||g[3]<h[3]+4)bad.header++
    for(const b of boxes.slice(0,n).concat(labels))if(overlap(h,b))bad.header++
    for(const path of lines)if(path.some(seg=>enters(seg,h)))bad.header++
  }
  const arrows=[]
  for(const [i,path] of lines.entries()){
    const e=c.edges[i]
    if(!path.length)continue
    const a=c.nodes.findIndex(z=>z.id===e.a),b=c.nodes.findIndex(z=>z.id===e.b)
    for(const [j,[p,q]] of [[a,path[0]],[b,[...path.at(-1)].reverse()]]){
      const [x,y,w,h]=boxes[j],dx=p[0]-x,dy=p[1]-y,dr=sub(q,p)
      const diamond=c.nodes[j].shape==="diamond"
      const err=diamond?Math.abs(Math.abs(dx)*2/w+Math.abs(dy)*2/h-1)*Math.min(w,h)/2:Math.abs(Math.max(Math.abs(dx)-w/2,Math.abs(dy)-h/2))
      if(err>.04)bad.detached++
      if(dr[0]*dr[1]!==0||dr[0]*dx+dr[1]*dy<=0||!diamond&&(dr[0]!==0?Math.abs(Math.abs(dx)-w/2):Math.abs(Math.abs(dy)-h/2))>.04)bad.nonNormal++
    }
    const [u,v]=path.at(-1),d=dist(v,u)
    if(d<10){bad.arrow++;continue}
    const arrow=[v[0]+5*(u[0]-v[0])/d,v[1]+5*(u[1]-v[1])/d,10,10]
    if(boxes.slice(0,n).some((r,j)=>j!==b&&overlap(arrow,r))||[...labels,...headers,...arrows].some(r=>overlap(arrow,r))||lines.some((line,j)=>j!==i&&line.some(t=>enters(t,arrow))))bad.arrow++
    arrows.push(arrow)
    for(let z=0;z<path.length;z++){
      for(let y=0;y<z-1;y++){
        const [k,h]=comparePaths(path[z],path[y])
        if(k||h)bad.self++
      }
      if(z>0&&(a!==b||z!==path.length-1)&&enters(path[z],boxes[a]))bad.self++
      if(z<path.length-1&&(a!==b||z!==0)&&enters(path[z],boxes[b]))bad.self++
    }
  }
  return {...m,valid:Object.values(bad).every(x=>x===0)}
}
