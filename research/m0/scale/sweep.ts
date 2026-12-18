import fs from "node:fs"
import {createHash} from "node:crypto"
import {gzipSync} from "node:zlib"
import {wasm,norm} from "../common.ts"
const hash=x=>createHash("sha256").update(x).digest("hex")
const say=x=>fs.writeSync(1,JSON.stringify(x)+"\n")
const [key,kind,count]=process.argv.slice(2)
const n=Number(count),width=n/10
function input(){
  const stages=["Client","Ingress","Auth","Router","API","Service","Events","Worker","Index","Archive"]
  const nodes=[],edges=[]
  function connect(a,b,tag=""){
    const id="e"+edges.length,label=tag||(edges.length%10===0?"sync":"")
    edges.push({id,a:`n${a}`,b:`n${b}`,label,width:label?7*label.length+14:0,height:label?20:0})
  }
  for(let i=0;i<n;i++){
    const label=kind==="tree"?`Package ${i}`:`${stages[Math.floor(i/width)]} ${i%width}`
    nodes.push({id:`n${i}`,label,shape:"rect",width:Math.max(96,8*label.length+32),height:44})
    if(kind==="tree"&&i)connect(Math.floor((i-1)/4),i)
  }
  if(kind!=="tree")for(let stage=0;stage<9;stage++)for(let j=0;j<width;j++){
    const i=stage*width+j
    connect(i,i+width)
    let partner=kind==="mixed"?(7*j+11*stage+3)%width:(j+stage%3+1)%width
    if(partner===j)partner=(partner+1)%width
    connect(i,(stage+1)*width+partner)
    if(kind==="mixed"&&j%5===0){
      if(stage<7)connect(i,i+width*3,"async")
      if(stage===7)connect(i,i-width*3,"retry")
    }
  }
  return {nodes,edges,dir:"TB",groups:[]}
}
if(key==="sizes"){
  for(const k of ["dagre.mjs","du.wasm","md.wasm","mini.mjs","parse.wasm"]){
    const data=fs.readFileSync("../bin/"+k)
    say({k,bytes:data.length,gzip:gzipSync(data).length,sha256:hash(data)})
  }
}else{
  const x=input()
  const data=JSON.stringify(x)
  say({nodes:n,edges:x.edges.length,labels:x.edges.filter(e=>e.label).length,sha256:hash(data),inputBytes:data.length})
  const api=key==="dagre"?await import("../bin/dagre.mjs"):wasm(new WebAssembly.Module(fs.readFileSync("../bin/"+key+".wasm")))
  for(let i=0;i<6;i++){
    say({begin:i})
    const t=performance.now(),[boxes,routes]=api.run(x),ms=performance.now()-t
    if(boxes.length!==n||routes.length!==x.edges.length||!boxes.every(b=>b.length===4&&b.every(Number.isFinite))||!routes.every(([a,b,p],j)=>p.length>=2&&p.every(q=>q.every(Number.isFinite))&&(!x.edges[j].label||[a,b].every(Number.isFinite))))throw Error("incomplete geometry")
    const mem=process.memoryUsage()
    const scene=JSON.stringify(norm([boxes,routes]))
    say({i,ms,heapUsed:mem.heapUsed,peakRss:process.resourceUsage().maxRSS*1024,wasmBytes:api.size?.()??0,sha256:hash(scene),sceneBytes:scene.length,points:routes.reduce((tot,r)=>tot+r[2].length,0)})
  }
}
