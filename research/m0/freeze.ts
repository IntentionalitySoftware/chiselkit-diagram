import fs from "node:fs"
const cases:any[]=[]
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
fixture("approval","Expense approval","TB","~Submit|?In policy|Approve|Revise|~Notify","0 1,1 2 yes,1 3 no,2 4,3 4",[],true,2)
fixture("retry","Checkout retry","TB","~Cart|Pay|?Paid|Retry|Ship|~Receipt","0 1,1 2,2 3 declined,3 1 again,2 4 yes,4 5",[],false,2)
fixture("catalog","Catalog read path","TB","~Web|Gateway|Catalog|Pricing|Stock|Cache|Store","0 1,1 2,1 3,1 4,2 5 hit,2 6 miss,3 6,4 6",[],false,4)
fixture("ci","Release checks","BT","Push|Build|Lint|Unit|Package|Deploy","0 1,1 2,1 3,1 4,2 5,3 5,4 5",[],true,3)
fixture("channels","Event delivery","TB","~Shop|Bus|Ledger|Search|Archive","0 1,1 2 sales,1 2 refunds,1 3 index,2 4,3 4",[],false,2)
fixture("regions","Regional ingest","TB","API|Queue|Writer|Sync|Blob|Audit","0 1,1 2,3 4,4 5",[["Online",0,1,2],["Batch",3,4,5]],true,1)
fixture("support","Support escalation","LR","~Open support request|Verify subscription entitlement|?Urgent|Route to on call engineer|Queue for next business day|Notify customer|~Close","0 1,1 2,2 3 service unavailable,2 4 workaround exists,3 5,4 5,5 6",[],true,3)
fixture("poll","Fulfillment polling","RL","Timer|Poll|?Ready|Pack|Deliver|Alarm","0 1,1 1 waiting,1 2,2 3 yes,2 5 timeout,3 4",[],false,3)
fixture("zones","Order boundaries","LR","Client|Edge|Auth|Orders|Store|Queue|Mail|Audit","0 1,1 2 token,1 3,3 4,3 5 event,5 6,2 7,5 7",[["Public",0,1],["Private",2,3,4,5,6,7]],false,4)
fixture("incident","Incident response","TB","Alert|Triage|?Impact|Page|Monitor|Mitigate|Update|?Stable|Review|Close|Ticket|Notify","0 1,1 2,2 3 high,2 4 low,3 5,3 6,4 7,5 7,6 11,7 8 yes,7 5 no,8 9,8 10,10 11,1 10",[],false,2)
for(let layers of [5,10]){
  const stages=["Client","Edge","Router","API","Cache","Writer","Queue","Worker","Index","Store"].slice(0,layers)
  const names=stages.flatMap(stage=>["Shop","Pay","Tax","Mail","CRM","ERP","Ops","Ads","Web","Log"].map(s=>`${s} ${stage}`))
  let links=[]
  for(let i=0;i<names.length-10;i++){links.push(`${i} ${i+10}`,`${i} ${10*(1+Math.floor(i/10))+(i+1+(Math.floor(i/10)%3))%10}${i%5===0?" sync":""}`)}
  fixture("mesh"+names.length,`${names.length} service endpoints`,"TB",names.join("|"),links.join(","),[],false,27)
}
fs.writeFileSync("cases.json",JSON.stringify(cases,null,2))
