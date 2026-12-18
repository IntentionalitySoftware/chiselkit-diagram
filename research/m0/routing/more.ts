import fs from "node:fs"
const cases:any[]=JSON.parse(fs.readFileSync("../cases.json","utf8"))
function fixture(id:string,title:string,dir:string,text:string,links:string,groups:any[]=[],simple=false,split=0){
  const nodes=text.split("|").map((s,i)=>{
    const shape=s.startsWith("?")?"diamond":s.startsWith("~")?"round":"rect",label=s.replace(/^[?~]/,"")
    return {id:`n${i}`,label,shape,width:shape==="diamond"?Math.max(132,16*label.length+32):Math.max(96,8*label.length+32),height:shape==="diamond"?80:44}
  })
  const edges=links.split(",").map((s,i)=>{
    let [a,b,...l]=s.split(" "),label=l.join(" ")
    if(!nodes[+a]||!nodes[+b])throw Error(s)
    return {id:`e${i}`,a:`n${a}`,b:`n${b}`,label,width:label?label.length*7+14:0,height:label?20:0}
  })
  cases.push({id,title,dir,nodes,edges,simple,split,groups:groups.map(([label,...m],i)=>({id:`g${i}`,label,members:m.map(x=>"n"+x)}))})
}
fixture("identity","Account recovery","LR","Start|Email|Verify|Reset|Finish","0 1,1 2 link,2 3,3 4",[],true,1)
fixture("invoice","Invoice matching","TB","Import|?Match|Post|Escalate|File|Archive","0 1,1 2 valid,1 3 mismatch,3 4,2 5,4 5",[],true,2)
fixture("images","Image variants","RL","Upload|Resize|Small|Medium|Large|Bucket","0 1,1 2,1 3,1 4,2 5,3 5,4 5",[],true,1)
fixture("vacation","Vacation request","TB","Apply|Manager|?Approved|Book|Amend|HR|Notify","0 1,1 2,2 3 yes,2 4 no,4 0,3 5,5 6",[],false,3)
fixture("shipment","Shipment tracking","LR","Order|Pack|Ship|Track|Delivered|Support","0 1,1 2,2 3,3 3 waiting,3 4 signed,3 5 delayed",[],false,4)
fixture("oncall","On-call dispatch","TB","Ingest|Filter|Page|Email|Chat|Audit|Incident","0 1,1 2 sev1,1 3 sev2,1 4 sev3,2 5,3 5,4 5,2 6,6 4",[],false,4)
fixture("events","Billing events","LR","Order|Topic|Ledger|Email|Audit|CRM","0 1,1 2 payment,1 2 refund,1 3,2 4,3 4,1 5",[],false,2)
fixture("infra","Service boundaries","TB","Mobile|Proxy|Search|Cart|Redis|DB|Audit","0 1,1 2,1 3,2 4,3 4,3 5,5 6",[["Edge",0,1],["Core",2,3,4,5,6]],false,2)
fixture("backups","Backup jobs","BT","File|Zip|Blob|DB|Export|Vault|Verify","0 1,1 2,3 4,4 5,2 6,5 6",[],true,3)
fixture("audit","Regional exports","TB","West|Mask|Blob|East|Scrub|Lake|EU|Check|Store","0 1,1 2,3 4,4 5,6 7,7 8",[["West",0,1,2],["East",3,4,5],["Europe",6,7,8]],true,3)
fixture("mail","Mail delivery","TB","Submit|Queue|Worker|?Sent|Log|Backoff|Dead letter|Requeue","0 1,1 2,2 3,3 4 yes,3 5 later,5 1 retry,5 6 exhausted,6 7,7 2 manual",[],false,4)
fixture("gateway","API fanout","TB","Portal|Ingress|Auth|Search|Billing|Team|Media|Chat|Logs|Cache|DB","0 1,1 2,1 3,1 4,1 5,1 6,1 7,2 8,3 9,4 10,5 10,6 9,7 8,4 8,3 10",[],false,3)
fixture("import","Upload validation","LR","Receive|Validate column names|?Valid|Display invalid row details|Normalize currencies|Commit transactions|Email summary","0 1,1 2,2 3 missing required field,2 4 all checks passed,4 5,5 6,3 6",[],true,2)
fixture("cart","Checkout dependencies","TB","App|Web|API|Inventory|Profile|Payments|Fraud|Dispatch|Ledger|Notify|Queue|Orders","0 2,1 2,2 3,2 4,2 5,5 6,6 4,5 8,3 7,7 9,8 10,9 10,2 11,11 8,11 7",[],false,4)
for(const [id,title,layers,width] of [["reports","Analytics pipelines",4,4],["rollout","Regional deployment",5,5],["packages","Package graph",6,6],["platform","Tenant data sync",7,7]] as const){
  const names=Array.from({length:layers*width},(_,i)=>["Source","Ingest","Filter","Queue","Write","Read","Report"][Math.floor(i/width)]+" "+(i%width+1))
  const links=[]
  for(let i=0;i<(layers-1)*width;i++){
    links.push(`${i} ${i+width}`)
    if((i+1)%width&&i%3!==2)links.push(`${i} ${i+width+1}${i%5===0?" delta":""}`)
  }
  fixture(id,title,"TB",names.join("|"),links.join(","),[],false,3)
}
fs.writeFileSync("cases.json",JSON.stringify(cases))
