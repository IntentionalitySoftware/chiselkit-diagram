import fs from "node:fs"
import {buildSync} from "esbuild"
import {gzipSync} from "node:zlib"
import {execFileSync} from "node:child_process"
import assert from "node:assert/strict"
const wd="../node_modules/@cloudflare/workerd-darwin-arm64/bin/workerd"
const bundle=buildSync({entryPoints:["service.ts"],bundle:true,format:"esm",target:"es2022",external:["cloudflare:workers","./du.wasm"],minify:true,write:false}).outputFiles[0].text
fs.writeFileSync("worker.js",bundle)
const wasm=fs.readFileSync("../bin/du.wasm")
const sizes={js:bundle.length,gzip:gzipSync(bundle).length,wasm:wasm.length,wasmGzip:gzipSync(wasm).length}
const root=fs.mkdtempSync("trial-")
const table=[]
function trial(mode,graph,count,rep,size=0){
  const press=+execFileSync("memory_pressure",["-Q"],{encoding:"utf8"}).match(/(\d+)%/)[1]
  if(press<30)throw Error("pressure")
  const config={mode,graph,count,rep,size}
  const caller=buildSync({entryPoints:["caller.ts"],bundle:true,format:"esm",define:{CONFIG:JSON.stringify(config)},write:false}).outputFiles[0].text
  fs.writeFileSync("caller.js",caller)
  const disk=`${root}/${graph}-${count}-${rep}-${size}`
  fs.mkdirSync(disk,{recursive:true})
  fs.writeFileSync("test.capnp",`using Workerd = import "/workerd/workerd.capnp";
const config :Workerd.Config = (services=[
(name="caller",worker=(compatibilityDate="2026-12-01",modules=[(name="caller.js",esModule=embed "caller.js")],bindings=[(name="PRIVATE",service=(name="diagrams",entrypoint="Gateway"))])),
(name="diagrams",worker=(compatibilityDate="2026-12-01",modules=[(name="worker.js",esModule=embed "worker.js"),(name="du.wasm",wasm=embed "du.wasm")],bindings=[(name="DIAGRAMS",durableObjectNamespace=(className="Diagram"))],durableObjectNamespaces=[(className="Diagram",uniqueKey="diagram",enableSql=true)],durableObjectStorage=(localDisk="disk"))),
(name="disk",disk=(path="${disk}",writable=true))]);`)
  const fd=fs.openSync("runtime.log","w")
  const start=performance.now()
  let error
  try{execFileSync("/usr/bin/time",["-l",wd,"test","test.capnp"],{timeout:10000,stdio:["ignore",fd,fd]})}catch(e){error=e}
  const wall=performance.now()-start
  fs.closeSync(fd)
  const text=fs.readFileSync("runtime.log","utf8")
  if(error||!text.includes("RESULT"))throw Error(text.slice(0,900))
  const phases=JSON.parse(text.match(/RESULT(\[.*\])/)[1])
  const [,real,user,sys]=text.match(/([\d.]+) real\s+([\d.]+) user\s+([\d.]+) sys/)
  const rec={...config,wall,real:+real,user:+user,sys:+sys,rss:+text.match(/(\d+)\s+maximum resident/)[1],phases}
  const all=phases.flatMap(p=>p.out)
  if(mode==="normal"){
    assert(all.filter(r=>r.receipt&&!r.hit).length===count+12)
    assert(all.filter(r=>r.hit&&r.receipt.tx===1).length===2)
    assert.equal(new Set(all.map(r=>r.object)).size,count)
    assert.equal(new Set(all.map(r=>r.seq)).size,all.length)
    assert(phases.at(-1).out.every(r=>r.tx===1+12/count))
  }else if(mode==="reopen"){
    assert(phases[0].out.every(r=>r.reopened&&r.tx===1+12/count))
    assert(phases[1].out.every(r=>r.hit&&r.receipt.tx===1))
  }else{
    assert.equal(phases.at(-1).out[0].tx,0)
  }
  console.log(mode,graph,count,size,rep,wall.toFixed(1),real,user,sys,Math.round(rec.rss/1048576),phases.map(r=>r.wall).join("/"))
  table.push(rec)
  fs.writeFileSync("capacity.json",JSON.stringify({sizes,table},null,2))
}
fs.copyFileSync("../bin/du.wasm","du.wasm")
const smoke=process.argv.includes("smoke")
for(let rep=0;rep<(smoke?1:3);rep++){
  for(const count of [1,6]){
    trial("normal","platform",count,rep)
    trial("reopen","platform",count,rep)
  }
}
if(!smoke){
  trial("normal","approval",1,0)
  trial("refuse","mesh50",1,0)
  trial("refuse","mesh100",1,0)
  for(const size of [250,500,1000])trial("refuse","scale",1,0,size)
}
