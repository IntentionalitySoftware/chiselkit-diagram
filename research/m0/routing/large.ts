export function large(kind:string,n:number){const width=n/10
  const stages=["Client","Ingress","Auth","Router","API","Service","Events","Worker","Index","Archive"]
  const nodes=[],edges=[]
  function connect(a,b,tag=""){
    const id="e"+edges.length,label=tag||(edges.length%10===0?"sync":"")
    edges.push({id,a:`n${a}`,b:`n${b}`,label,width:label?7*label.length+14:0,height:label?20:0})
  }
  for(let i=0;i<n;i++){
    const label=kind==="tree"?`Package ${i}`:`${stages[Math.floor(i/width)]} ${i%width}`
    nodes.push({id:`n${i}`,label,shape:"rect",width:Math.max(96,8*label.length+32),height:44})
    if(kind==="tree"&&i)connect(Math.floor((i-1)/4),i)
  }
  if(kind!=="tree")for(let stage=0;stage<9;stage++)for(let j=0;j<width;j++){
    const i=stage*width+j
    connect(i,i+width)
    let partner=kind==="mixed"?(7*j+11*stage+3)%width:(j+stage%3+1)%width
    if(partner===j)partner=(partner+1)%width
    connect(i,(stage+1)*width+partner)
    if(kind==="mixed"&&j%5===0){
      if(stage<7)connect(i,i+width*3,"async")
      if(stage===7)connect(i,i-width*3,"retry")
    }
  }
  return {nodes,edges,dir:"TB",groups:[]}
}
