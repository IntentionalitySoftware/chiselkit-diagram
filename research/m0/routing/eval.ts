import fs from "node:fs"
import assert from "node:assert/strict"
import {wasm,norm,edit,reverse} from "../common.ts"
import {assess,score,shift} from "./checks.ts"
import {route} from "./router.ts"
import {large} from "./large.ts"
const api=wasm(new WebAssembly.Module(fs.readFileSync("../bin/du.wasm")))
const cases=JSON.parse(fs.readFileSync("cases.json","utf8")),oracle=JSON.parse(fs.readFileSync("elk-results.json","utf8"))
const data=[],scenes=[]
const check=(c,s)=>{
  const a=route(api,c),b=route(api,reverse(c))
  assert.deepEqual(a,b)
  const base=norm(api.run(c))
  const ref=score(c,s).crossings
  const cap=c.simple?0:c.groups.length?null:ref+1
  const {scene,...stats}=a
  return {base,scene,summary:{...stats,raw:assess(c,base),ref,cap,pass:a.code==="OK"&&(cap===null||a.metrics.crossings<=cap)}}
}
for(const [i,c] of cases.entries()){
  const a=check(c,oracle[i].scene),b=check(edit(c),oracle[i].edit)
  data.push({id:c.id,n:c.nodes.length,e:c.edges.length,simple:c.simple,groups:c.groups.length,before:a.summary,after:b.summary,shift:shift(c,a.base,b.base)})
  scenes.push({id:c.id,base:a.base,scene:a.scene,edited:b.scene})
  console.log(c.id,a.summary.code,a.summary.metrics?.crossings,a.summary.ref,a.summary.fallback?.length,b.summary.code,JSON.stringify(Object.fromEntries(Object.entries(a.summary.metrics?.bad??{}).filter(([k,v])=>v))))
}
const controls={}
const mutate=(k,fn)=>{
  const c=cases[0],s=structuredClone(scenes[0].scene)
  fn(...s)
  const bad=assess(c,s).bad
  assert(bad[k]>0,k);controls[k]=bad[k]
}
mutate("missing",(b,p)=>p.pop())
mutate("overlap",b=>b[2]=b[3])
mutate("labelCollision",(b,p)=>p[1].splice(0,2,...b[2].slice(0,2)))
mutate("routeBox",(b,p)=>p[0][2].splice(1,0,b[2].slice(0,2)))
mutate("routeLabel",(b,p)=>p[0][2].splice(1,0,p[1].slice(0,2)))
mutate("arrow",(b,p)=>p[1].splice(0,2,p[0][2].at(-1)[0],p[0][2].at(-1)[1]-5))
mutate("detached",(b,p)=>p[0][2][0][1]+=6)
mutate("shared",(b,p)=>p[2][2]=p[1][2])
fs.writeFileSync("scenes.json",JSON.stringify(scenes))
const bench=[]
for(const c of [cases[0],cases[14],cases[10],cases[11],large("mesh",250),large("mesh",500),large("mesh",1000),large("mixed",500)]){
  const times=[],cpu=[]
  let a
  for(let i=0;i<(c.nodes.length<=100?26:4);i++){
    const t=performance.now(),start=process.cpuUsage()
    const z=route(api,c)
    const bytes=JSON.stringify(z)
    const diff=process.cpuUsage(start)
    times.push(performance.now()-t);cpu.push((diff.user+diff.system)/1000)
    if(i)assert.equal(bytes,a);a=bytes
  }
  const {code,work,routed}=JSON.parse(a)
  bench.push({id:c.id??c.edges.length,n:c.nodes.length,e:c.edges.length,code,work,routed,times,cpu,bytes:a.length,retained:api.size(),rss:process.resourceUsage().maxRSS*1024})
  console.log(c.nodes.length,code,routed,work,times.slice(-3))
}
fs.writeFileSync("quality.json",JSON.stringify({data,bench,controls},null,2))
