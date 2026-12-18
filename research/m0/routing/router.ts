import {norm} from "../common.ts"
import {assess} from "./checks.ts"
const eq=(p,q)=>p[0]===q[0]&&p[1]===q[1]
function clean(points){
  const out=[]
  for(const q of points){
    const last=out.at(-1),a=out.at(-2)
    if(last&&eq(last,q))continue
    if(a&&((a[0]===q[0]&&last[0]===q[0])||(a[1]===q[1]&&last[1]===q[1])))out.pop()
    out.push(q)
  }
  return out
}
function bounds(p,q){
  return [Math.min(p[0],q[0]),Math.min(p[1],q[1]),Math.max(p[0],q[0]),Math.max(p[1],q[1])]
}
const rect=([x,y,w,h],p=0)=>[x-w/2-p,y-h/2-p,x+w/2+p,y+h/2+p]
const hit=(a,b)=>a[0]<=b[2]&&a[2]>=b[0]&&a[1]<=b[3]&&a[3]>=b[1]
const parallel=(a,b)=>a[0]===a[2]?b[0]===b[2]:b[1]===b[3]
export function propose(c,base){
  const [boxes,old]=base
  const flip=c.dir==="LR"||c.dir==="RL"
  const pt=([x,y])=>flip?[y,x]:[x,y]
  const box=([x,y,w,h])=>flip?[y,x,h,w]:[x,y,w,h]
  const n=c.nodes.length,bs=boxes.slice(0,n).map(box),nodes=new Map(c.nodes.map((x,i)=>[x.id,i]))
  const obs=bs.map(b=>rect(b,5))
  for(const [i,g] of c.groups.entries()){
    const [x,y,w,h]=boxes[n+i]
    obs.push(rect(box([x,y-h/2+12,g.label.length*7+10,16]),2))
  }
  const used=[],ports=new Map(),out=[],fallback=[]
  let work=0
  function port(i,sign,peer,k){
    const key=i+":"+sign
    if(!ports.has(key))ports.set(key,[])
    const p={i,sign,peer,k,pos:null}
    ports.get(key).push(p)
    return p
  }
  const list=c.edges.map((e,k)=>{
    const i=nodes.get(e.a),j=nodes.get(e.b)
    const s=i===j?1:Math.sign(bs[j][1]-bs[i][1])||1
    return {e,k,i,j,s,a:port(i,s,bs[j][0],k),b:port(j,-s,bs[i][0],k)}
  })
  for(const group of ports.values()){
    group.sort((a,b)=>a.peer-b.peer||a.k-b.k)
    for(const [j,p] of group.entries()){
      const [x,y,w,h]=bs[p.i],dx=Math.round((j-(group.length-1)/2)*Math.min(20,(w-22)/Math.max(1,group.length-1)))
      p.pos=[x+dx,y+p.sign*h/2*(c.nodes[p.i].shape==="diamond"?1-Math.abs(dx)*2/w:1)]
    }
  }
  const escapes=list.flatMap(({a,b,s})=>[a,b].map((port,t)=>{
    const [x,y]=port.pos
    return bounds([x-4,y],[x+4,y+(t?-1:1)*s*24])
  }))
  for(const {e,k,i,j,s,a,b} of list){
    const p=a.pos,q=b.pos,A=p[1]+s*14,B=q[1]-s*14
    const candidates=[]
    if(i!==j&&(B-A)*s>=0){
      const mid=(A+B)/2
      for(const off of [0,8,-8,16,-16,24,-24,32,-32]){
        const y=mid+off
        if((y-A)*s>=0&&(B-y)*s>=0)candidates.push(clean([p,[p[0],y],[q[0],y],q]))
      }
    }
    const l=Math.min(bs[i][0]-bs[i][2]/2,bs[j][0]-bs[j][2]/2)
    const r=Math.max(bs[i][0]+bs[i][2]/2,bs[j][0]+bs[j][2]/2)
    const via=old[k][2].slice(1,-1).map(x=>pt(x)[0])
    for(const x of new Set([...via,l-18,r+18,l-38,r+38,(p[0]+q[0])/2])){
      if(x!==p[0]&&x!==q[0])candidates.push(clean([p,[p[0],A],[x,A],[x,B],[q[0],B],q]))
    }
    let best=Infinity,result=null
    const [w,h]=flip?[e.height,e.width]:[e.width,e.height]
    const arrow=rect([q[0],q[1]-s*5,10,10])
    outer:for(const path of candidates){
      let cost=path.length*18
      const seg=path.slice(1).map((v,t)=>bounds(path[t],v))
      if((path[1][1]-p[1])*s<10||(q[1]-path.at(-2)[1])*s<10)continue
      for(const [u,line] of seg.entries()){
        cost+=line[2]-line[0]+line[3]-line[1]
        work+=obs.length+used.length
        if(work>8000000)return {budget:true,work,routed:k}
        for(let z=0;z<obs.length;z++){
          if(z===i&&u===0||z===j&&u===seg.length-1)continue
          if(hit(line,obs[z]))continue outer
        }
        for(const prev of used)if(hit(line,prev)){
          if(parallel(line,prev))continue outer
          cost+=90
        }
      }
      if(cost>=best)continue
      work+=used.length
      if(work>8000000)return {budget:true,work,routed:k}
      if(used.some(z=>hit(z,arrow)))continue
      let label=null
      if(e.label){
        const spots=[]
        for(const [x1,y1,x2,y2] of seg){
          const x=(x1+x2)/2,y=(y1+y2)/2
          if(y1===y2)spots.unshift([x,y-h/2-5],[x,y+h/2+5])
          else{
            const dir=Math.sign(q[0]-p[0])||1
            spots.push([x+dir*(w/2+6),y],[x-dir*(w/2+6),y])
          }
        }
        spots.push(pt(old[k]))
        for(const pos of spots){
          const area=rect([...pos,w,h],2)
          work+=obs.length+used.length+escapes.length
          if(work>8000000)return {budget:true,work,routed:k}
          if(hit(area,arrow)||seg.some(z=>hit(area,z))||obs.some(z=>hit(area,z))||used.some(z=>hit(area,z))||escapes.some(z=>hit(area,z)))continue
          if(!seg.some(t=>hit(rect([...pos,w,h],12),t)))continue
          label=pos;break
        }
        if(!label)continue
      }
      best=cost;result={path,seg,label}
      if(path.length===2)break
    }
    if(!result){
      fallback.push(e.id)
      const path=candidates[0]
      result={path,seg:path.slice(1).map((v,t)=>bounds(path[t],v)),label:e.label?pt(old[k]):null}
    }
    const {path,seg,label}=result
    used.push(...seg)
    obs.push(arrow)
    if(label)obs.push(rect([...label,w,h],2))
    out.push([...(label?pt(label):[null,null]),path.map(pt)])
  }
  return {scene:norm([boxes,out]),fallback,work,routed:list.length}
}
export function route(api,c){
  if(c.nodes.length>1000||c.edges.length>2000)return {code:"TooLarge"}
  const base=norm(api.run(c))
  const proposal=propose(c,base)
  if(proposal.budget)return {code:"WorkLimit",...proposal}
  const metrics=assess(c,proposal.scene)
  return {code:proposal.fallback.length||!metrics.valid?"LayoutUnsatisfied":"OK",metrics,...proposal}
}
