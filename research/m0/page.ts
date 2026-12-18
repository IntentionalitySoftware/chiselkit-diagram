import fs from "node:fs"
import {edit} from "./common.ts"
const read=k=>JSON.parse(fs.readFileSync(k+".json","utf8"))
const cases=read("cases"),summary=read("summary"),keys=["dagre","du","md"],names=["TS / Dagre","Rust / Dugong","Rust / mermaid-dagre"]
const rows=keys.map(k=>read(k+"-results").main.rows)
const desc=[
  "Dagre puts Approve on the right. Both ports put it on the left. The graph alone does not determine branch order.",
  "All three send the retry path up the left. The sloped arrows leave the decision’s rectangular bounds, not its diamond. Shape-aware endpoints still need work.",
  "Look at Stock and Catalog. The ports swap the outer services but preserve the two paths into Store. Adding Review on the cache leg does not move any unrelated box.",
  "Read from the bottom. Lint and Package trade sides, while Unit stays centered. Zero crossings do not guarantee a stable reading order.",
  "The two messages into Ledger keep separate labels. Both ports move Search to the right, shrinking the original bounding area by about 15%.",
  "Both groups keep their own members. Adding a step to Online leaves the disconnected Batch chain in place. The titles here are annotations, not reserved header space."
]
function svg(c,s,uid,mode="full"){
  const [b,paths]=s
  const rect=([x,y,w,h],attrs)=>`<rect x="${x-w/2}" y="${y-h/2}" width="${w}" height="${h}" ${attrs}/>`
  const text=(x,y,t,cls="")=>`<text x="${x}" y="${y}" dy=".33em" class="${cls}">${t}</text>`
  const groups=c.groups.map((g,i)=>{
    const r=b[c.nodes.length+i]
    return rect(r,'class="group" rx="9"')+text(r[0],r[1]-r[3]/2+16,g.label,"tag")
  }).join("")
  const lines=paths.map(([x,y,p],i)=>{
    if(mode==="loop"&&i!==1)return ""
    const q=p.filter(([x,y],i)=>!i||x!==p[i-1][0]||y!==p[i-1][1])
    return `<polyline points="${q.join(" ")}" marker-end="url(#tip${uid})" class="${mode==="loop"&&i===1?"fail":""}" />`
  }).join("")
  const labels=paths.map(([x,y],i)=>{
    if(mode==="loop"&&i!==1)return ""
    const e=c.edges[i]
    return e.label?rect([x,y,e.width,e.height],'class="label"')+text(x,y,e.label,"tag"):""
  }).join("")
  const nodes=c.nodes.map((n,i)=>{
    if(mode==="loop"&&i!==1)return ""
    const r=b[i],[x,y,w,h]=r
    const shape=n.shape==="diamond"?`<polygon points="${x},${y-h/2} ${x+w/2},${y} ${x},${y+h/2} ${x-w/2},${y}"/>`:rect(r,`rx="${n.shape==="round"?h/2:3}"`)
    return `<g class="${n.id==="review"?"added":""}">${shape}${text(x,y,n.label)}</g>`
  }).join("")
  const bb=[...b,...paths.flatMap(([x,y,p],i)=>[...(c.edges[i].label?[[x,y,c.edges[i].width,c.edges[i].height]]:[]),...p.map(([a,b])=>[a,b,0,0])])]
  const [x,y]=[0,1].map(k=>Math.min(...bb.map(r=>r[k]-r[k+2]/2))-12)
  const [w,h]=[0,1].map(k=>Math.max(...bb.map(r=>r[k]+r[k+2]/2))+12-(k?y:x))
  const view=mode==="loop"?"503 12 236 185":`${x} ${y} ${w} ${h}`
  return `<svg role="img" aria-label="${c.title} ${names[+uid.at(-1)]}" viewBox="${view}" style="max-width:${mode==="loop"?310:w*1.15}px"><defs><marker id="tip${uid}" markerWidth="6" markerHeight="6" refX="6" refY="3" orient="auto"><path d="M0 0L6 3L0 6Z" fill="var(--muted-1)"/></marker></defs>${groups}${lines}${nodes}${labels}</svg>`
}
const grid=(i,edited=false,mode="full")=>`<div class="grid"${edited?" hidden":""}>${keys.map((k,j)=>{
  const x=summary.geometry[k][i],s=rows[j][i][edited?"edit":"scene"]
  return `<figure><h3>${names[j]}</h3><p class="metric">${mode==="loop"?(x.bad.detached?"Detached loop":"Both ends attached"):edited?`${x.shift.moved} of ${x.shift.total} moved · max ${Math.round(x.shift.max)} px`:`${x.crossings} crossings · ${x.bends} bends`}</p>${svg(edited?edit(cases[i]):cases[i],s,`s${i}${Number(edited)}${j}`,mode)}</figure>`
}).join("")}</div>`
const sections=desc.map((t,i)=>`<section id="case-${i+1}"><p class="kicker">0${i+1} / 06</p><h2>${cases[i].title}</h2><p class="intro">${t}</p><div class="tabs"><button aria-pressed="true">Original</button><button id="edit${i}" aria-pressed="false">Insert Review</button></div>${grid(i)}${grid(i,true)}</section>`).join("")
const perf=keys.map((k,i)=>{
  const t=summary.timing[k],g=summary.geometry[k]
  return `<tr><td>${names[i]}</td><td>${t.p95.toFixed(2)} ms</td><td>${t.large.toFixed(2)} ms</td><td>${g[10].crossings} / ${g[11].crossings}</td><td>${g[10].bad.routeBox} / ${g[11].bad.routeBox}</td></tr>`
}).join("")
fs.writeFileSync("comparison.html",`<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>ChiselKit Diagram: layout comparisons</title><style>
/* capy:page */
.grid{display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:18px;margin:18px 0 6px}.grid[hidden]{display:none}.grid figure{text-align:center;margin:0;min-width:0}.grid h3{font-size:15px;margin:0}.metric{font-size:13px;color:var(--muted-1);margin:3px 0 14px;font-variant-numeric:tabular-nums}.grid svg{display:block;width:100%;height:auto;margin:auto}.grid text{text-anchor:middle;font:13px Menlo,monospace;fill:var(--text)}.grid .tag{font:11px Menlo,monospace;fill:var(--primary-ink)}.grid polyline,.grid .group{fill:none;stroke:var(--muted-1);stroke-width:1.6}.grid .group{stroke-dasharray:5 4;stroke:var(--muted-3)}.grid g rect,.grid polygon{stroke:var(--primary-ink);fill:var(--bg);stroke-width:1.4}.grid .added rect{fill:var(--primary-soft);stroke-width:2.6}.grid .label{fill:var(--bg)}.grid .fail{stroke:var(--danger, var(--text));stroke-width:2.6}.grid figure:first-child g rect,.grid figure:first-child polygon{stroke:var(--muted-1)}.kicker+h2{margin-top:6px}.page section{margin-top:46px}.page section:first-of-type{margin-top:22px}.intro{max-width:78ch}.tabs{margin:6px 0} @media(max-width:820px){.grid{grid-template-columns:1fr;gap:30px}.grid figure{width:100%;max-width:420px;margin:auto}} @media print{.grid{grid-template-columns:repeat(3,minmax(0,1fr))}.tabs{display:none}.page section{break-inside:avoid}}
</style></head><body><main class="page wide"><header class="doc-head"><p class="kicker">ChiselKit Diagram / M0</p><h1 class="title">Three layouts, six everyday edits</h1><p class="lede">Dugong placed 50 nodes and 80 edges in <strong>0.59 ms at p95</strong>, including the WASM boundary. Its visible geometry matched the other Rust port on all 12 originals. Neither port solves routing.</p>
<p class="byline">Select Insert Review to split one edge. Movement excludes its endpoints and uses the original scene origin. Each drawing fits its own bounds.</p></header>
${sections}
<section id="risks"><h2>Where the layout breaks</h2><p class="intro">This crop shows a right-to-left polling loop. Dagre 3.1.5 draws the waiting path below Poll without touching it. Both ports connect it. These are raw placement paths, not corrected curves.</p>${grid(7,false,"loop")}
<h2>Dense graphs expose a shared problem</h2><p class="intro">Each pair below reads 50 nodes / 100 nodes. ELK’s test-only orthogonal routes crossed 98 / 277 times and entered no unrelated boxes. All three candidates miss the per-case cap of one extra crossing on both graphs.</p>
<div class="table"><table><thead><tr><th>Placement</th><th>50 p95</th><th>100 p95</th><th>Crossings</th><th>Route–box hits</th></tr></thead><tbody>${perf}</tbody></table></div>
<p class="note">On the larger graph all 98 unrelated nodes moved after the split. Removing median translation still leaves 98 moving with Dugong and 96 with Dagre. Stable order and obstacle-aware routing need separate tests.</p></section>
<footer>Source for every figure: CHIS-118 fixed M0 corpus, 16 December 2026 UTC. Dagre 3.1.5, Dugong 0.12.4, mermaid-dagre 0.1.5. Node 24.24 on Apple M4, 35 warm samples per fixture. Supplied text boxes, 1/64 px normalization. Arrowheads and group captions are display annotations. No browser text measurement, no final router.</footer></main>
<script>document.querySelectorAll('.tabs').forEach(bar=>{const btns=bar.querySelectorAll('button'),panels=bar.parentElement.querySelectorAll('.grid');btns.forEach((b,i)=>b.onclick=()=>btns.forEach((v,j)=>{v.setAttribute('aria-pressed',String(i===j));panels[j].hidden=i!==j}))})</script></body></html>`)
