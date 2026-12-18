import {graphlib,layout} from "@dagrejs/dagre"
export function run(c:any){
  const g=new graphlib.Graph({directed:true,compound:true,multigraph:true})
  g.setGraph({rankdir:c.dir,nodesep:40,ranksep:64,edgesep:20})
  const nodes=c.nodes.concat(c.groups)
  for(const {id,width=0,height=0} of nodes)g.setNode(id,{width,height})
  for(const gr of c.groups)for(const id of gr.members)g.setParent(id,gr.id)
  for(const {a,b,id,width,height} of c.edges)g.setEdge(a,b,{width,height,minlen:1,weight:1,labelpos:"r",labeloffset:10},id)
  layout(g)
  return [nodes.map(({id})=>{const {x,y,width,height}=g.node(id);return [x,y,width,height]}),
    c.edges.map(({a,b,id})=>{const z=g.edge({v:a,w:b,name:id});return [z.x??null,z.y??null,z.points.map(p=>[p.x,p.y])]})]
}
