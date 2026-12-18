import fs from "node:fs"
import {edit} from "../common.ts"
const read=k=>JSON.parse(fs.readFileSync(k+".json","utf8"))
const {data}=read("quality"),scenes=read("scenes"),cases=read("cases")
function svg(c,s,name,uid,reject){
  const [b,paths]=s
  const rr=([x,y,w,h],attr)=>`<rect x="${x-w/2}" y="${y-h/2}" width="${w}" height="${h}" ${attr}/>`
  const text=(x,y,t,cls="")=>`<text x="${x}" y="${y}" dy=".33em" class="${cls}">${t}</text>`
  const groups=c.groups.map((g,i)=>{
    const r=b[c.nodes.length+i]
    return rr(r,'class="group" rx="9"')+text(r[0],r[1]-r[3]/2+12,g.label,"tag")
  }).join("")
  const lines=paths.map(([x,y,p],i)=>{
    const q=p.filter(([x,y],i)=>!i||x!==p[i-1][0]||y!==p[i-1][1])
    return `<polyline points="${q.join(" ")}" marker-end="url(#tip${uid})" class="${reject.includes(c.edges[i].id)?"fail":""}" />`
  }).join("")
  const labels=paths.map(([x,y],i)=>{
    const e=c.edges[i]
    return e.label?rr([x,y,e.width,e.height],reject.includes(e.id)?'class="badlabel"':'class="label"')+text(x,y,e.label,"tag"):""
  }).join("")
  const nodes=c.nodes.map((n,i)=>{
    const r=b[i],[x,y,w,h]=r
    const shape=n.shape==="diamond"?`<polygon points="${x},${y-h/2} ${x+w/2},${y} ${x},${y+h/2} ${x-w/2},${y}"/>`:rr(r,`rx="${n.shape==="round"?10:3}"`)
    return `<g class="${n.id==="review"?"added":""}">${shape}${text(x,y,n.label)}</g>`
  }).join("")
  const bb=[...b,...paths.flatMap(([x,y,p],i)=>[...(c.edges[i].label?[[x,y,c.edges[i].width,c.edges[i].height]]:[]),...p.map(([a,b])=>[a,b,0,0])])]
  const [x,y]=[0,1].map(k=>Math.min(...bb.map(r=>r[k]-r[k+2]/2))-12)
  const [w,h]=[0,1].map(k=>Math.max(...bb.map(r=>r[k]+r[k+2]/2))+12-(k?y:x))
  return `<figure><h3>${name}</h3><div class="diagram"><svg role="img" aria-label="${c.title} ${name}" viewBox="${x} ${y} ${w} ${h}" style="width:${w}px;max-width:none"><defs><marker id="tip${uid}" markerUnits="userSpaceOnUse" markerWidth="10" markerHeight="10" refX="10" refY="5" orient="auto"><path d="M0 0L10 5L0 10Z" fill="var(--muted-1)"/></marker></defs>${groups}${lines}${nodes}${labels}</svg></div></figure>`
}
const desc=[
  [0,"A reserved exit leaves room for both branch labels. The raw paths stop on the decision’s rectangular bounds, not its actual sides."],
  [1,"Both paths retain the retry loop on the left. The proposal makes its return to Pay perpendicular and keeps the label outside the lane."],
  [4,"Two messages reach Ledger without sharing a segment. Assigning distinct ports before choosing label slots matters here."],
  [5,"The Batch chain stays in place. Insert Review to see a local change inside Online, with no movement in the other group."],
  [7,"The loop still connects after routing. The return crosses one neighboring line, so this is not a planar drawing."],
  [6,"The long service-unavailable label lands across its own path. This trace is rejected, never accepted as a clean edit. Splitting the branch changes the available space."],
  [9,"Clear boxes are not enough. Two crossings against ELK’s zero fail the per-case cap. This graph would get past the geometry check but fails corpus review."],
  [10,"The 50-node mesh is a rejection, not a fast success. The red fallback marks an unresolved route. Scroll horizontally to inspect the original scale."]
]
const sections=desc.map(([i,t],k)=>{
  const row=data[i],s=scenes[i],c=cases[i]
  const panel=(changed=false)=>{
    const m=changed?row.after:row.before,h=changed?edit(c):c
    const label=m.code!=="OK"?"Rejected trace":m.pass?"Geometry accepted":"Crossing gate failed"
    return `<div class="panel${c.dir==="LR"||c.dir==="RL"||i===10?" widepair":""}" ${changed?"hidden":""}>${changed?"":svg(c,s.base,"Dugong placement",`b${i}`,[])}${svg(h,changed?s.edited:s.scene,`${label} · ${m.metrics.crossings} crossings`,`${changed?"a":"r"}${i}`,m.fallback)}<p class="detail">${changed?`${row.shift.moved} of ${row.shift.total} unrelated boxes moved, maximum ${Math.round(row.shift.max)} px. `:""}ELK reference: ${m.ref} crossings. ${m.metrics.bad.shared} shared route pairs. ${m.metrics.bad.routeLabel+m.metrics.bad.ownLabel} route–label hits.</p></div>`
  }
  return `<section id="${c.id}"><p class="kicker">0${k+1} / 08</p><h2>${c.title}</h2><p class="intro">${t}</p><div class="tabs"><button aria-pressed="true">Compare original</button><button id="edit${i}" aria-pressed="false">Insert Review</button></div>${panel()}${panel(true)}</section>`
}).join("")
const table=data.map(({id,n,e,before:x,after:y,shift:v},i)=>`<tr><td>${cases[i].title}</td><td>${n} / ${e}</td><td>${x.raw.crossings} / ${x.metrics.crossings} / ${x.ref}</td><td>${x.pass?"Pass":x.code==="OK"?"Crossings":"Refused"}</td><td>${y.pass?"Pass":y.code==="OK"?"Crossings":"Refused"}</td><td>${v.moved} / ${v.total}</td></tr>`).join("")
fs.writeFileSync("routing.html",`<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Routing the same placements</title><style>
/* capy:page */
.panel{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:16px;margin:20px 0}.panel[hidden]{display:none}.panel figure{min-width:0;margin:0;text-align:center}.panel h3{font-size:15px;margin:0 0 14px}.panel.widepair,.panel[hidden]+.panel:not([hidden]){grid-template-columns:minmax(0,1fr)}.detail{grid-column:1/-1;text-align:center;font-size:14px;color:var(--muted-1)}.panel .diagram{overflow-x:auto;padding:0}.panel svg{display:block;height:auto;margin:auto}.panel text{text-anchor:middle;font:13px Menlo,monospace;fill:var(--text)}.panel .tag{font:11px Menlo,monospace;fill:var(--primary-ink)}.panel polyline,.panel .group{stroke:var(--muted-1);stroke-width:1.7;fill:none}.panel .group{stroke-dasharray:6 4}.panel g rect,.panel polygon{stroke:var(--primary-ink);fill:var(--bg);stroke-width:1.4}.panel .added rect{stroke-width:3;fill:var(--primary-soft)}.panel .label{fill:var(--bg)}.panel .fail,.panel .badlabel{stroke:var(--bad,light-dark(#b72626,#ff8a80));stroke-width:2.5}.panel .badlabel{fill:var(--primary-soft);stroke-width:1}.page section{margin-top:42px}.kicker+h2{margin-top:5px}.intro{max-width:80ch} @media(max-width:840px){.panel{grid-template-columns:minmax(0,1fr)}} </style></head><body>
<main class="page wide"><header class="doc-head"><p class="kicker">ChiselKit Diagram / Local feasibility</p><h1 class="title">Clearer paths, but not collision-free yet</h1><p class="lede"><strong>21 of 30</strong> originals passed the geometry and per-case crossing checks. Four were rejected and five more had too many crossings. Only 19 passed both before and after a one-edge edit.</p><p class="byline">Dugong placement against a bounded orthogonal routing experiment. Scroll wide diagrams at full scale. Insert Review shows the edited proposal alone.</p></header>${sections}
<section id="all"><h2>All 30 diagrams</h2><p class="intro">Crossings read as raw / proposed / ELK. Movement excludes the split edge’s endpoints. A rejected trace is included for diagnosis only. Grouped cases have diagnostic ELK counts.</p><div class="table"><table><thead><tr><th>Graph</th><th>Nodes / edges</th><th>Crossings</th><th>Original</th><th>Split</th><th>Moved</th></tr></thead><tbody>${table}</tbody></table></div></section>
<footer>Source for all figures: CHIS-118 routing follow-up, 16 Dec 2026 UTC. Dugong 0.12.4, fixed synthetic metrics, 1/64 px, elkjs 0.12.2 reference outputs only. Boxes, label footprints and 10 px arrowheads are geometric checks, not a guarantee of font or raster fidelity.</footer></main>
<script>document.querySelectorAll('.tabs').forEach(bar=>{const buttons=bar.querySelectorAll('button'),panels=bar.parentElement.querySelectorAll('.panel');buttons.forEach((b,i)=>b.onclick=()=>buttons.forEach((v,j)=>{v.setAttribute('aria-pressed',String(i===j));panels[j].hidden=i!==j}))})</script></body></html>`)
