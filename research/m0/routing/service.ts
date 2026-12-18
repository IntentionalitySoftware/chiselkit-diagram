import {DurableObject,WorkerEntrypoint} from "cloudflare:workers"
import mod from "./du.wasm"
import {wasm,edit} from "../common.ts"
import {route} from "./router.ts"
import {large} from "./large.ts"
import cases from "./cases.json"
let api,sequence=0,born=0,calls=0,retained=0
const digest=s=>{
  let h=2166136261
  for(let i=0;i<s.length;i++)h=Math.imul(h^s.charCodeAt(i),16777619)
  return h>>>0
}
export class Gateway extends WorkerEntrypoint{
  async invoke(req){
    return this.env.DIAGRAMS.getByName(req.key).invoke(req)
  }
}
export default {fetch(){return new Response(null,{status:404})}}
export class Diagram extends DurableObject{
  constructor(ctx,env){
    super(ctx,env)
    this.number=++born
    this.db=ctx.storage.sql
    this.db.exec("CREATE TABLE IF NOT EXISTS head (id INTEGER PRIMARY KEY, tx INTEGER, state TEXT); CREATE TABLE IF NOT EXISTS journal (tx INTEGER PRIMARY KEY, operation TEXT, digest INTEGER); CREATE TABLE IF NOT EXISTS receipts (rid TEXT PRIMARY KEY, response TEXT)")
    const previous=this.db.exec("SELECT * FROM head WHERE id=1").toArray()[0]
    this.tx=previous?.tx??0
    this.current=previous?JSON.parse(previous.state):null
    this.bytes=previous?.state.length??0
    retained+=this.bytes
    this.reopened=!!previous
  }
  async invoke(req){
    const stamp={object:this.number,call:++calls,seq:++sequence,reopened:this.reopened}
    const meta=()=>({...stamp,retained,wasm:api?.size()??0,db:this.db.databaseSize})
    if(this.current&&this.current.key!==req.key)throw Error("key mismatch")
    if(req.read)return {...meta(),tx:this.tx,key:this.current?.key??null,marker:this.current?.marker,rows:this.db.exec("SELECT count(*) AS n FROM journal").one().n}
    const receipt=this.db.exec("SELECT response FROM receipts WHERE rid=?",req.rid).toArray()[0]
    if(receipt)return {...meta(),receipt:JSON.parse(receipt.response),hit:true}
    const tx=this.tx+1
    const model=this.current?.original??(req.size?large("mesh",req.size):cases.find(x=>x.id===req.graph))
    const input=tx%2===0?edit(model):model
    api??=wasm(mod)
    let r
    try{r=route(api,input)}catch(e){api=null;throw e}
    if(r.code!=="OK")return {...meta(),code:r.code,tx:this.tx,work:r.work,routed:r.routed}
    const scene=JSON.stringify(r.scene),hash=digest(scene)
    const state={key:req.key,marker:req.marker,original:model,graph:input,scene:r.scene}
    const serialized=JSON.stringify(state)
    const response=JSON.stringify({tx,key:req.key,marker:req.marker,hash,bytes:scene.length})
    this.ctx.storage.transactionSync(()=>{
      this.db.exec("INSERT OR REPLACE INTO head VALUES(1,?,?)",tx,serialized)
      this.db.exec("INSERT INTO journal VALUES(?,?,?)",tx,JSON.stringify({split:tx%2===0,at:model.split,marker:req.marker}),hash)
      this.db.exec("INSERT INTO receipts VALUES(?,?)",req.rid,response)
    })
    retained+=serialized.length-this.bytes
    this.current=state;this.bytes=serialized.length;this.tx=tx
    await this.ctx.storage.sync()
    return {...meta(),code:r.code,receipt:JSON.parse(response),scene}
  }
}
