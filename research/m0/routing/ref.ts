import ELK from "elkjs/lib/elk.bundled.js"
import fs from "node:fs"
import {norm,edit} from "../common.ts"
const elk=new ELK()
const cases=JSON.parse(fs.readFileSync("cases.json","utf8"))
async function scene(c){
  const opt={"elk.algorithm":"layered","elk.direction":({BT:"UP",TB:"DOWN",LR:"RIGHT",RL:"LEFT"})[c.dir],"elk.edgeRouting":"ORTHOGONAL","elk.spacing.nodeNode":"40","elk.layered.spacing.nodeNodeBetweenLayers":"64","elk.spacing.edgeEdge":"20","elk.layered.spacing.edgeEdgeBetweenLayers":"20","elk.hierarchyHandling":"INCLUDE_CHILDREN","elk.randomSeed":"118","elk.edgeLabels.placement":"CENTER"}
  const nodes=c.nodes.map(({id,width,height})=>({id,width,height}))
  const children=[...nodes.filter(n=>!c.groups.some(g=>g.members.includes(n.id))),...c.groups.map(g=>({id:g.id,children:nodes.filter(n=>g.members.includes(n.id)),layoutOptions:opt}))]
  const edges=c.edges.map(({id,a,b,label,width,height})=>({id,sources:[a],targets:[b],labels:label?[{text:label,width,height}]:[]}))
  const r=await elk.layout({id:"root",layoutOptions:opt,children,edges})
  let boxes={},paths={}
  function collect(n,x=0,y=0){
    x+=n.x??0;y+=n.y??0;boxes[n.id]=[x+n.width/2,y+n.height/2,n.width,n.height]
    for(const m of n.children??[])collect(m,x,y)
  }
  collect(r)
  for(const e of r.edges){
    const b=boxes[e.container??"root"],x=b[0]-b[2]/2,y=b[1]-b[3]/2
    const l=e.labels?.[0]
    paths[e.id]=[l?l.x+x+l.width/2:null,l?l.y+y+l.height/2:null,e.sections.flatMap(s=>[s.startPoint,...(s.bendPoints??[]),s.endPoint].map(p=>[p.x+x,p.y+y]))]
  }
  return norm([[...c.nodes,...c.groups].map(n=>boxes[n.id]),c.edges.map(e=>paths[e.id])])
}
const out=JSON.parse(fs.readFileSync("../elk-results.json","utf8"))
for(const c of cases.slice(12))out.push({scene:await scene(c),edit:await scene(edit(c))})
fs.writeFileSync("elk-results.json",JSON.stringify(out))
