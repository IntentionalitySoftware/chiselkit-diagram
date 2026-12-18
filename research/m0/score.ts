import fs from "node:fs"
import assert from "node:assert/strict"
const read=(k:string)=>JSON.parse(fs.readFileSync(k+".json","utf8"))
const cases=read("cases"),eps=1e-6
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
function score(c,[boxes,paths]){
  const n=c.nodes.length,b=boxes.slice(0,n),labels=[],routes=[],bad={missing:0,overlap:0,labelCollision:0,routeBox:0,routeLabel:0,shared:0,detached:0,containment:0}
  let length=0,bends=0,crossings=0,ownLabel=0,slants=0
  const valid=x=>Array.isArray(x)&&x.every(Number.isFinite)
  assert.equal(boxes.length,n+c.groups.length)
  assert(boxes.every(valid))
  for(let i=0;i<n;i++)assert.deepEqual(b[i].slice(2),[c.nodes[i].width,c.nodes[i].height])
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
    if(!contact(p[0],b[+e.a.slice(1)])||!contact(p.at(-1),b[+e.b.slice(1)]))bad.detached++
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
function shift(c,scene,edited){
  const e=c.edges[c.split],v=c.nodes.flatMap(({id},j)=>[e.a,e.b].includes(id)?[]:[sub(edited[0][j],scene[0][j])])
  const offset=[0,1].map(k=>pct(v.map(x=>x[k]),.5))
  const raw=v.map(x=>Math.hypot(...x)),aligned=v.map(x=>dist(x,offset))
  return {total:v.length,moved:raw.filter(x=>x>eps).length,adjustedMoved:aligned.filter(x=>x>eps).length,median:round(pct(raw,.5)),max:round(Math.max(...raw)),adjustedMax:round(Math.max(...aligned))}
}
const oracle=read("oracle"),hosts=read("hosts"),variants=read("variants")
function canonical(x){
  if(x.error)return x
  const sorted=a=>a.map(v=>JSON.stringify(v)).sort()
  return {dir:x.dir??x.direction,nodes:sorted(x.nodes.map(n=>[n.id,n.label,n.shape==="square"?"rect":n.shape])),edges:sorted(x.edges.map(e=>[e.a??e.from,e.b??e.to,e.label??""])),groups:sorted((x.groups??x.subgraphs??[]).map(g=>[g.id,g.label??g.title,[...(g.members??g.nodes)].sort()]))}
}
const summary={timing:{},geometry:{},semantics:[],variants:[],controls:{}}
for(const key of ["dagre","du","md","mini","parse","elk"]){
  const data=read(key+"-results")
  const rows=key==="elk"?data:data.main.rows
  if(key!=="elk"){
    const {cold,native,repeat}=data,h=hosts.runs[key]
    const warm=rows.map(r=>r.ms.slice(5))
    summary.timing[key]={raw:cold[0].raw,gzip:cold[0].gzip,cold:round(pct(cold.map(x=>x.total),.5)),load:round(pct(cold.map(x=>x.instantiateOrImportMs+x.loadCompileMs),.5)),p50:round(pct(warm[10],.5)),p95:round(pct(warm[10],.95)),large:round(pct(warm[11],.95)),native95:native?round(pct(native.rows[10].ms.slice(5),.95)):null,nativeCold:native?round(pct(native.cold,.5)):null,workerdRSS:round(h.rssBytes/2**20),wasmMiB:(h.workerd.bytes??0)/2**20,nodeRSS:round(rows.at(-1).memory.peakKB/1024),stable:rows.filter((r,i)=>r.ok&&same(r.scene,repeat.rows[i].scene)&&(!native||native.rows[i].fresh&&same(r.scene,native.rows[i].scene))&&h.chrome.result[i]&&h.workerd.result[i]).length}
  }
  if(key==="mini"||key==="parse")continue
  summary.geometry[key]=rows.map((r,i)=>({id:cases[i].id,...score(cases[i],r.scene),shift:shift(cases[i],r.scene,r.edit)}))
}
const parsed=read("parse-results").main.rows
summary.semantics=cases.map((c,i)=>({id:c.id,...Object.fromEntries(Object.entries({upstream:oracle[i].upstream,reparse:oracle[i].reparse,mini:oracle[i].ts,lean:parsed[i].scene}).map(([k,x])=>[k,same(canonical(x),canonical(c))]))}))
summary.variants=variants.map(({native,wasm},i)=>({source:oracle[i+12].source,upstream:oracle[i+12].upstream.error??true,mini:oracle[i+12].ts.error??true,lean:native.error??true,replay:same(native,wasm)}))
const ref=read("dagre-results").main.rows[0].scene
const mutate=fn=>{const x=structuredClone(ref);fn(...x);return score(cases[0],x).bad}
assert(mutate(b=>b[3]=b[2]).overlap)
assert(mutate((b,p)=>p.pop()).missing)
assert(mutate((b,p)=>p[1].splice(0,2,...b[1].slice(0,2))).labelCollision)
assert.deepEqual(comparePaths([[0,0],[2,2]],[[0,2],[2,0]]),[1,0])
assert.deepEqual(comparePaths([[0,0],[1,1],[2,2]],[[0,2],[2,0]]),[1,0])
assert.deepEqual(comparePaths([[0,0],[1,1]],[[1,1],[2,0]]),[0,0])
assert.deepEqual(comparePaths([[0,0],[2,0]],[[1,0],[3,0]]),[0,1])
summary.controls={overlap:true,missing:true,label:true,proper:true,vertex:true,touch:true,shared:true}
for(const [key,g] of Object.entries(summary.geometry)){
  const sum=(fn)=>g.reduce((x,r)=>x+fn(r),0)
  console.log(key,g.map(x=>x.crossings).join(","),"flat",sum(x=>cases.find(c=>c.id===x.id).groups.length?0:x.crossings),"moved",sum(x=>x.shift.moved),sum(x=>x.shift.adjustedMoved),sum(x=>x.shift.total),"slants",sum(x=>x.slants),"ownLabel",sum(x=>x.ownLabel))
  console.log(g.filter(r=>Object.values(r.bad).some(Boolean)).map(r=>[r.id,...Object.entries(r.bad).filter(([k,n])=>n)]))
}
console.table(summary.timing)
console.log(summary.semantics.filter(x=>!x.lean||!x.mini||!x.upstream||!x.reparse))
fs.writeFileSync("summary.json",JSON.stringify(summary,null,2))
