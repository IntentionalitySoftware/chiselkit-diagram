export function edit(c:any){
  const x=structuredClone(c),e=x.edges[x.split]
  x.nodes.push({id:"review",shape:"rect",label:"Review",width:96,height:44})
  const g=x.groups.find(g=>g.members.includes(e.a)&&g.members.includes(e.b))
  g?.members.push("review")
  x.edges.push({id:"last",a:"review",b:e.b,width:0,height:0,label:""})
  e.b="review"
  return x
}
export const norm=(x:any):any=>Array.isArray(x)?x.map(norm):typeof x==="number"?Math.round(x*64)/64:x
export const reverse=(x:any):any=>Array.isArray(x)?x.map(reverse):x&&typeof x==="object"?Object.fromEntries(Object.entries(x).reverse().map(([k,v])=>[k,reverse(v)])):x
export function wasm(mod:WebAssembly.Module){
  const enc=new TextEncoder(),dec=new TextDecoder()
  const imports:any={}
  let api:any,seed=118,calls=0
  for(const {module,name} of WebAssembly.Module.imports(mod)){
    imports[module]??={}
    imports[module][name]=(...args:number[])=>{
      if(name.includes("getRandomValues")){
        calls++
        const arr=new Uint8Array(api.memory.buffer,args[0],args[1])
        for(let i=0;i<arr.length;i++)arr[i]=(seed=(Math.imul(seed,1664525)+1013904223)>>>0)>>>24
        return
      }
      throw Error("unbound "+name)
    }
  }
  api=new WebAssembly.Instance(mod,imports).exports
  return {size:()=>api.memory.buffer.byteLength,calls:()=>calls,run(c:any){
    const bytes=enc.encode(JSON.stringify(c)),p=api.alloc(bytes.length)
    new Uint8Array(api.memory.buffer,p,bytes.length).set(bytes)
    const out=api.process(p,bytes.length)
    api.release(p,bytes.length)
    const addr=Number(out&0xffffffffn),len=Number(out>>32n)
    const result=dec.decode(new Uint8Array(api.memory.buffer,addr,len))
    api.release(addr,len)
    return JSON.parse(result)
  }}
}
