export default {async test(ctx,env){
  const {mode,count,graph,size}=CONFIG
  const results=[]
  const invoke=async(i,rid,read=false)=>{
    const key="diagram"+i,marker="tenant"+i
    const start=Date.now()
    const r=await env.PRIVATE.invoke({key,marker,rid,read,graph,size})
    const ms=Date.now()-start
    if(r.receipt&&(r.receipt.key!==key||r.receipt.marker!==marker))throw Error("wrong receipt")
    if(read&&r.tx&&(r.key!==key||r.marker!==marker||r.rows!==r.tx))throw Error("wrong state")
    const {scene,...rest}=r
    if(scene&&scene.length!==r.receipt.bytes)throw Error("truncated scene")
    return {key,rid,ms,...rest}
  }
  const phase=async(label,n,fn,parallel=false)=>{
    const start=Date.now()
    let out=[]
    if(parallel)out=await Promise.all(Array.from({length:n},(_,i)=>fn(i)))
    else for(let i=0;i<n;i++)out.push(await fn(i))
    results.push({label,wall:Date.now()-start,out})
    return out
  }
  if(mode==="reopen"){
    await phase("rehydrate",count,i=>invoke(i,"",true))
    await phase("persisted-retry",count,i=>invoke(i,"same"))
  }else if(mode==="refuse"){
    await phase("preview",3,i=>invoke(0,"try"+i))
    await phase("read",1,i=>invoke(i,"",true))
  }else{
    await phase("first",count,i=>invoke(i,"same"))
    await phase("serial",6,i=>invoke(i%count,"serial"+i))
    await phase("burst",6,i=>invoke(i%count,"burst"+i),true)
    await phase("retry",2,i=>invoke(i%count,"same"))
    await scheduler.wait(200)
    await phase("retained",count,i=>invoke(i,"",true))
  }
  console.log("RESULT"+JSON.stringify(results))
}}
