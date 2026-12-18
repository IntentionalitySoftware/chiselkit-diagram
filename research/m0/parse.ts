export function run(source:string){
  const lines=source.trim().split(/\r?\n/).map(l=>l.trim())
  const dir=lines.shift()?.match(/^(?:graph|flowchart)\s+(LR|RL|BT|TB)$/)?.[1]
  const nodes:any[]=[],edges:any[]=[],groups:any[]=[]
  let group:any
  const error=(line:number)=>({error:`Unsupported statement at line ${line}`})
  if(!dir)return error(1)
  for(const [i,l] of lines.entries()){
    if(!l||l.startsWith("%%"))continue
    let m=l.match(/^subgraph (\w+)\["([^"<]+)"\]$/)
    if(m&&!group){groups.push(group={id:m[1],label:m[2],members:[]});continue}
    if(l==="end"&&group){group=null;continue}
    m=l.match(/^(\w+)([\[({])"([^"<]+)"([\])}])$/)
    if(m&&["[]","()","{}"].includes(m[2]+m[4])){
      nodes.push({id:m[1],label:m[3],shape:m[2]==="{"?"diamond":m[2]==="("?"round":"rect"})
      group?.members.push(m[1]);continue
    }
    m=l.match(/^(\w+)\s*-->(?:\|([^|<]+)\|)?\s*(\w+)$/)
    if(m){edges.push({a:m[1],b:m[3],label:m[2]??""});continue}
    return error(i+2)
  }
  if(group)return error(lines.length+1)
  return {nodes,edges,groups,dir}
}
export function emit(c:any,alias=false){
  const node=n=>n.id+({round:'("',rect:'["',diamond:'{"'})[n.shape]+n.label+({round:'")',rect:'"]',diamond:'"}'})[n.shape]
  const grouped=c.groups.flatMap(g=>g.members)
  return [(alias?"graph ":"flowchart ")+c.dir,...c.nodes.filter(n=>!grouped.includes(n.id)).map(node),
    ...c.groups.flatMap(g=>[`subgraph ${g.id}["${g.label}"]`,...g.members.map(m=>node(c.nodes.find(n=>n.id===m))),"end"]),
    ...c.edges.map(e=>`${e.a} -->${e.label?"|"+e.label+"|":""} ${e.b}`)].join("\n")
}
