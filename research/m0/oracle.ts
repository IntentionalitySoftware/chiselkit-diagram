import fs from "node:fs"
import {JSDOM} from "jsdom"
import {emit,run} from "./parse.ts"
const {window}=new JSDOM("<html><body></body></html>")
Object.assign(globalThis,{window,document:window.document,DOMPurify:window.DOMPurify})
const {default:m}=await import("mermaid")
m.initialize({startOnLoad:false,securityLevel:"strict",htmlLabels:false})
const cases=JSON.parse(fs.readFileSync("cases.json","utf8"))
const inputs=cases.map((c,i)=>emit(c,i%2===1)).concat([
  "flowchart LR\nA[Client] --> B[Server] --> C[DB]",
  "graph TD\nA -->|yes| B",
  "flowchart TB\nn0[\"A\"]\nn1[\"B\"]\nn0 -- ready --> n1",
  "flowchart LR\nn0[\"Web\"]\nstyle n0 fill:#eee",
  "flowchart LR\nn0[\"Web\"]\nclick n0 callback",
  "flowchart LR\nn0[\"<b>Web</b>\"]",
  "flowchart TB\nn0[\"Start\"]\nn0 -->"
])
async function get(src){
  try{
    const {db}=await m.mermaidAPI.getDiagramFromText(src)
    return {dir:db.getDirection(),nodes:[...db.getVertices()].map(([id,n])=>({id,label:n.text,shape:n.type})),edges:db.getEdges().map(e=>({a:e.start,b:e.end,label:e.text??""})),groups:db.getSubGraphs().map(g=>({id:g.id,label:g.title,members:g.nodes}))}
  }catch(e){return {error:String(e).slice(0,250)}}
}
const out=[]
for(const source of inputs){
  const ts=run(source)
  out.push({source,upstream:await get(source),ts,reparse:ts.error?null:await get(emit(ts))})
}
fs.writeFileSync("oracle.json",JSON.stringify(out))
