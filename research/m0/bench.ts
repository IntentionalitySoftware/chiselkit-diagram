import fs from "node:fs"
import {gzipSync} from "node:zlib"
import {execFileSync} from "node:child_process"
import {wasm,edit,reverse,norm} from "./common.ts"
import {emit} from "./parse.ts"
const cases=JSON.parse(fs.readFileSync("cases.json","utf8"))
const now=()=>performance.now()
const [key,mode="run"]=process.argv.slice(2)
const parser=["parse","mini"].includes(key)
const xs=cases.map((c,i)=>parser?emit(c,i%2===1):c)
const probe=xs[10]
const child=(k:string,m:string)=>JSON.parse(execFileSync(process.execPath,["bench.ts",k,m],{encoding:"utf8",maxBuffer:8000000}))
const save=(f:string,x:any)=>fs.writeFileSync(f,JSON.stringify(x))
if(key==="all"){
  for(const name of ["dagre","du","md","mini","parse"]){
    const cold=Array.from({length:5},()=>child(name,"cold"))
    const repeat=child(name,"repeat")
    const main=child(name,"run")
    const native=["dagre","mini"].includes(name)?null:child(name,"native")
    save(`${name}-results.json`,{cold,main,repeat,native})
    console.log(name,main.rows.map(r=>r.ok),main.seedCalls)
  }
}else if(mode==="native"){
  function batch(v:any[],n:number){
    const start=now()
    const out=execFileSync(`bin/${key}`,[String(n)],{input:v.map(c=>JSON.stringify(c)).join("\n")+"\n",encoding:"utf8",maxBuffer:20000000})
    return {ms:now()-start,rows:out.trim().split("\n").map(s=>JSON.parse(s))}
  }
  const cold=Array.from({length:5},()=>batch([probe],1).ms)
  const a=batch(xs,40),b=batch(xs.map(reverse),1)
  console.log(JSON.stringify({cold,rows:a.rows.map(([ms,x],i)=>({ms,scene:norm(x),fresh:JSON.stringify(norm(x))===JSON.stringify(norm(b.rows[i][1]))}))}))
}else{
  const js=["dagre","mini"].includes(key),file=`bin/${key}.${js?"mjs":"wasm"}`
  const start=now()
  const mod=js?null:new WebAssembly.Module(fs.readFileSync(file))
  const loaded=now()
  const api=js?await import("./"+file):wasm(mod!)
  const ready=now()
  const first=api.run(probe)
  const firstDone=now()
  const stats=()=>({heap:process.memoryUsage(),peakKB:process.resourceUsage().maxRSS,pagesBytes:api.size?.()})
  if(mode==="cold"){
    const bytes=fs.readFileSync(file)
    console.log(JSON.stringify({loadCompileMs:loaded-start,instantiateOrImportMs:ready-loaded,firstMs:firstDone-ready,total:firstDone-start,raw:bytes.length,gzip:gzipSync(bytes).length,imports:mod?WebAssembly.Module.imports(mod).map(x=>x.name):[],...stats()}))
  }else{
    let rows=[]
    for(const input of xs){
      const c=mode==="repeat"?reverse(input):input
      const ref=norm(api.run(c)),expected=JSON.stringify(ref)
      let ms=[],ok=true
      for(let i=0;i<(mode==="repeat"?1:40);i++){
        const t=now(),r=api.run(c);ms.push(now()-t)
        if(JSON.stringify(norm(r))!==expected)ok=false
      }
      rows.push({scene:ref,ok,ms,edit:parser||mode==="repeat"?null:norm(api.run(edit(c))),memory:stats()})
    }
    console.log(JSON.stringify({rows,seedCalls:api.calls?.()}))
  }
}
