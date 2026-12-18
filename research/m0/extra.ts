import fs from "node:fs"
import {execFileSync} from "node:child_process"
import {wasm} from "./common.ts"
const cases=JSON.parse(fs.readFileSync("cases.json","utf8")),o=JSON.parse(fs.readFileSync("oracle.json","utf8"))
for(const k of ["du","md","parse"]){
  const a=k==="parse"?o.map(x=>x.source):cases
  const input=a.map(x=>JSON.stringify(x)).join("\n")+"\n"
  const fd=fs.openSync(`bin/${k}.rss.log`,"w")
  const rows=execFileSync("/usr/bin/time",["-l",`bin/${k}`,"2"],{input,encoding:"utf8",stdio:["pipe","pipe",fd],maxBuffer:5000000}).trim().split("\n").map(s=>JSON.parse(s)[1])
  fs.closeSync(fd)
  if(k==="parse"){
    const g=wasm(new WebAssembly.Module(fs.readFileSync("bin/parse.wasm")))
    fs.writeFileSync("variants.json",JSON.stringify(rows.slice(12).map((x,i)=>({native:x,wasm:g.run(a[i+12])}))))
  }
}
