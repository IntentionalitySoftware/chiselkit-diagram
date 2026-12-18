import {execFileSync} from "node:child_process"
import fs from "node:fs"
import {chromium} from "playwright-core"
import {buildSync} from "esbuild"
import {emit} from "./parse.ts"
const read=p=>JSON.parse(fs.readFileSync(p,"utf8"))
const cases=read("cases.json")
const wd="node_modules/@cloudflare/workerd-darwin-arm64/bin/workerd"
const browser=await chromium.launch({executablePath:"/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",headless:true,args:["--disable-background-networking"]})
const hosts={browserVersion:browser.version(),wdVersion:execFileSync(wd,["--version"],{encoding:"utf8"}).trim(),runs:{}}
for(const key of ["dagre","du","md","mini","parse"]){
  const isJS=["dagre","mini"].includes(key),parser=["mini","parse"].includes(key)
  const input=parser?cases.map((c,i)=>emit(c,i%2===1)):cases
  const expected=read(key+"-results.json").main.rows.map(r=>r.scene)
  const code=`import {wasm,norm} from "./common.ts";${isJS?`import {run} from "./bin/${key}.mjs"`:""}
    export function check(mod,xs,expected){
      const api=${isJS?"{run}":"wasm(mod)"}
      const test=(x,i)=>JSON.stringify(norm(api.run(x)))===JSON.stringify(expected[i])
      const result=xs.map(test)
      const repeat=Array.from({length:10},()=>test(xs[10],10))
      return {result,repeat,bytes:api.size?.(),seedCalls:api.calls?.()}
    }`
  const bundle=buildSync({stdin:{contents:code,resolveDir:process.cwd()},bundle:true,format:"iife",globalName:"probe",write:false,minify:true}).outputFiles[0].text
  const page=await browser.newPage()
  await page.addScriptTag({content:bundle})
  const bs=isJS?null:fs.readFileSync("bin/"+key+".wasm").toString("base64")
  const chrome=await page.evaluate(({bs,input,expected})=>globalThis.probe.check(bs?new WebAssembly.Module(Uint8Array.from(atob(bs),c=>c.charCodeAt(0))):null,input,expected),{bs,input,expected})
  hosts.runs[key]={chrome}
  await page.close()
  fs.writeFileSync(`bin/${key}.worker.js`,(isJS?"const mod=null;":`import mod from "./${key}.wasm";`)+bundle+`\nexport default {async test(){console.log("PROBE"+JSON.stringify(probe.check(mod,${JSON.stringify(input)},${JSON.stringify(expected)})))}}`)
  fs.writeFileSync(`bin/${key}.capnp`,`using Workerd = import "/workerd/workerd.capnp";
const config :Workerd.Config = (services = [(name = "test", worker = (compatibilityDate = "2026-12-01", modules = [(name = "main.js", esModule = embed "${key}.worker.js")${isJS?"":`,(name = "${key}.wasm", wasm = embed "${key}.wasm")`}]))]);`)
}
await browser.close()
for(const [key,v] of Object.entries(hosts.runs)){
  const log=`bin/${key}.workerd.log`
  const fd=fs.openSync(log,"w")
  try{execFileSync("/usr/bin/time",["-l",wd,"test",`bin/${key}.capnp`],{stdio:["ignore",fd,fd]})}catch{}
  fs.closeSync(fd)
  const s=fs.readFileSync(log,"utf8"),match=s.match(/PROBE(\{.*\})/)
  v.workerd=match?JSON.parse(match[1]):s.slice(0,300)
  v.rssBytes=Number(s.match(/(\d+) +maximum resident/)?.[1])
  console.log(key,v.chrome.result.filter(Boolean).length,match?v.workerd.result.filter(Boolean).length:v.workerd,v.rssBytes)
}
fs.writeFileSync("hosts.json",JSON.stringify(hosts,null,2))
