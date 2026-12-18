import fs from "node:fs"
import path from "node:path"
import crypto from "node:crypto"
const read=p=>fs.readFileSync(p,"utf8"),json=p=>JSON.parse(read(p))
const sha=x=>crypto.createHash("sha256").update(x).digest("hex")
const lock=Object.fromEntries(read("Cargo.lock").split("[[package]]").slice(1).map(p=>[p.match(/name = "(.*)"/)[1]+"@"+p.match(/version = "(.*)"/)[1],p.match(/checksum = "(.*)"/)?.[1]]))
const packages={},texts={}
function notices(dir){
  const result={}
  for(let file of fs.readdirSync(dir,{recursive:true})){
    if(!/(license|copyright|notice|legal\.txt|copying)/i.test(file)||!fs.statSync(path.join(dir,file)).isFile())continue
    const text=read(path.join(dir,file))
    texts[sha(text)]=text
    result[file]=sha(text)
  }
  return result
}
for(const f of ["du","md","parse"])for(const t of ["aarch64-apple-darwin","wasm32-unknown-unknown"]){
  const k=f+"-"+t,m=json(k+".json")
  for(const p of m.packages.filter(p=>p.name!=="probe")){
    const id=p.name+"@"+p.version,dir=path.dirname(p.manifest_path)
    const archive=dir.replace("/registry/src/","/registry/cache/")+".crate"
    if(sha(fs.readFileSync(archive))!==lock[id])throw Error(id)
    const a=packages[id]??={license:p.license,sha256:lock[id],upstream:p.repository,revision:fs.existsSync(dir+"/.cargo_vcs_info.json")?json(dir+"/.cargo_vcs_info.json").git.sha1:null,notices:notices(dir),features:{}}
    a.features[k]=m.resolve.nodes.find(n=>n.id===p.id).features
  }
}
for(const [k,v] of Object.entries(json("package-lock.json").packages)){
  if(k&&!v.dev)packages[k.slice(13)+"@"+v.version]={license:v.license,integrity:v.integrity,url:v.resolved,notices:notices(k)}
}
const p=packages["mermaid-dagre@0.1.5"]
for(const file of ["md-LICENSE-MIT","md-LICENSE-APACHE"]){
  p.notices["upstream-root/"+file.slice(3)]=sha(read(file))
  texts[sha(read(file))]=read(file)
}
fs.writeFileSync("licenses.json",JSON.stringify({packages,texts},null,2))
console.log("packages",Object.keys(packages).length,"missing notices",Object.keys(packages).filter(k=>!Object.keys(packages[k].notices).length))
