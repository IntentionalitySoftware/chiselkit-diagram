// Measures the engine on M0's frozen corpus with M0's own, unmodified checks.
//
//   node verify/run.ts            everything, rewriting verify/results.json
//   node verify/run.ts --check    everything but the dense meshes' every-edge sweep,
//                                 compared with the committed results
//
// Each request runs natively and as WebAssembly, and the two responses must be
// the same bytes. Timings go to verify/timings.json and are never compared.
import fs from "node:fs"
import assert from "node:assert/strict"
import { assess, shift } from "../research/m0/routing/checks.ts"
import { edit as m0Edit } from "../research/m0/common.ts"
import { cases, quality, m0Scenes, native, wasm, graphOf, m0Form, review, reversed } from "./lib.ts"

const check = process.argv.includes("--check")
const dense = (c: any) => c.id.startsWith("mesh")
const engine = native()
const host = wasm()
let requests = 0

async function call(request: any) {
  const a = await engine.raw(request)
  const b = host.raw(request)
  assert.equal(b, a, "native and WebAssembly differ")
  requests++
  return JSON.parse(a)
}

const create = async (c: any) => (await must({ op: "create", graph: graphOf(c) })).document
async function must(request: any) {
  const r = await call(request)
  assert(r.ok, JSON.stringify(r))
  return r.value
}

type Tally = ReturnType<typeof tally>
const tally = () => ({
  edits: 0, applied: 0, refused: {} as Record<string, number>, refusals: [] as string[],
  collisions: 0, nodesMovedAtTheEdit: 0, movingUnrelatedNodes: 0, unrelatedNodesMoved: 0, reroutingUnrelatedEdges: 0, unrelatedEdgesRerouted: 0,
  addedCrossings: 0, worstAddedCrossings: 0, undoneExactly: 0,
})

/** Applies one batch, checks the result independently, and undoes it. */
async function tryEdit(t: Tally, id: string, doc: any, edits: any[]) {
  t.edits++
  const r = await call({ op: "apply", document: doc, edits, baseTx: doc.tx })
  if (!r.ok) {
    assert(["LayoutUnsatisfied", "WorkLimit", "TooLarge"].includes(r.code), JSON.stringify(r))
    t.refused[r.code] = (t.refused[r.code] ?? 0) + 1
    t.refusals.push(`${id} ${edits.map((e) => `${e.op} ${e.id ?? e.edge?.id ?? e.edge ?? e.node?.id}`).join(", ")}`)
    return null
  }
  t.applied++
  const { document: next, changes } = r.value
  const before = assess(...m0Form(doc)), after = assess(...m0Form(next))
  if (!after.valid) t.collisions++
  // Recount what moved from the two scenes, not from the engine's own summary.
  const at = (d: any, id: string) => JSON.stringify(d.scene.nodes.find((n: any) => n.id === id))
  const changed = (d: any, o: any, id: string) => JSON.stringify(d.graph.edges.find((e: any) => e.id === id)) !== JSON.stringify(o.graph.edges.find((e: any) => e.id === id))
  const touched = new Set(edits.flatMap((e) => [e.id, e.node?.id]))
  for (const e of [...doc.graph.edges, ...next.graph.edges]) if (changed(doc, next, e.id)) [e.from, e.to].forEach((n) => touched.add(n))
  const kept = doc.graph.nodes.filter((n: any) => next.graph.nodes.some((m: any) => m.id === n.id))
  const moved = new Set(kept.filter((n: any) => at(doc, n.id) !== at(next, n.id)).map((n: any) => n.id))
  const strays = [...moved].filter((n) => !touched.has(n))
  const path = (d: any, id: string) => JSON.stringify(d.scene.edges.find((n: any) => n.id === id)?.points)
  const bent = doc.graph.edges.filter((e: any) => !changed(doc, next, e.id) && !moved.has(e.from) && !moved.has(e.to) && path(doc, e.id) !== path(next, e.id))
  assert.deepEqual(changes.summary.movedUnrelatedNodes, strays)
  assert.deepEqual(changes.summary.reroutedUnrelatedEdges, bent.map((e: any) => e.id))
  assert.equal(changes.summary.crossingsAfter, after.crossings)
  t.nodesMovedAtTheEdit += moved.size - strays.length
  t.movingUnrelatedNodes += Number(strays.length > 0)
  t.unrelatedNodesMoved += strays.length
  t.reroutingUnrelatedEdges += Number(bent.length > 0)
  t.unrelatedEdgesRerouted += bent.length
  t.addedCrossings += after.crossings - before.crossings
  t.worstAddedCrossings = Math.max(t.worstAddedCrossings, after.crossings - before.crossings)
  if (changes.tx !== doc.tx) {
    const back = await must({ op: "undo", document: next, changes })
    t.undoneExactly += Number(back.document.digest === doc.digest)
  } else t.undoneExactly++
  return r.value
}

const failing = (bad: any) => Object.fromEntries(Object.entries(bad).filter(([, v]) => v))
const pass = (m: any, cap: number | null) => m.valid && (cap === null || m.crossings <= cap)

/** M0's experiment: lay out, then split M0's chosen edge. Same graphs, sizes, edit, checks and caps. */
async function corpus() {
  const rows = []
  for (const [i, c] of cases.entries()) {
    const q = quality[i]
    const doc = await create(c)
    assert.equal(await engine.raw({ op: "create", graph: reversed(graphOf(c)) }), await engine.raw({ op: "create", graph: graphOf(c) }))
    const edits = review(c.edges[c.split].id)
    const { document: next, changes } = await must({ op: "apply", document: doc, edits })
    const [, a] = m0Form(doc), [, b] = m0Form(next)
    const before = assess(c, a), after = assess(m0Edit(c), b)
    const back = await must({ op: "undo", document: next, changes })
    const redrawn = (s: any, z: any) => s[1].filter((p: any, k: number) => k !== c.split && JSON.stringify(p[2]) !== JSON.stringify(z[1][k][2])).length
    const m1 = shift(c, a, b), m0 = q.shift
    rows.push({
      id: c.id, nodes: c.nodes.length, edges: c.edges.length,
      before: { pass: pass(before, q.before.cap), crossings: before.crossings, cap: q.before.cap, faults: failing(before.bad), bends: before.bends },
      after: { pass: pass(after, q.after.cap), crossings: after.crossings, cap: q.after.cap, faults: failing(after.bad), bends: after.bends },
      unrelatedNodes: m1.total, unrelatedNodesMoved: m1.moved,
      unrelatedEdges: c.edges.length - 1, unrelatedEdgesRerouted: redrawn(a, b),
      undone: back.document.digest === doc.digest, digest: next.digest,
      m0: {
        before: { pass: q.before.pass, valid: q.before.code === "OK", crossings: q.before.metrics.crossings },
        after: { pass: q.after.pass, valid: q.after.code === "OK", crossings: q.after.metrics.crossings },
        unrelatedNodesMoved: m0.moved, unrelatedNodesMovedAfterTranslation: m0.adjustedMoved,
        unrelatedEdgesRerouted: redrawn(m0Scenes[i].scene, m0Scenes[i].edited),
      },
    })
  }
  return rows
}

/** The same split on the 26 scenes M0's router drew without a collision, taken over exactly as they are. */
async function adopted() {
  const t = tally(), rows = []
  for (const [i, c] of cases.entries()) {
    const [boxes, paths] = m0Scenes[i].scene
    if (!assess(c, m0Scenes[i].scene).valid) continue
    const box = (id: string, [x, y, width, height]: number[]) => ({ id, x, y, width, height })
    const scene = {
      nodes: c.nodes.map((n: any, k: number) => box(n.id, boxes[k])),
      groups: c.groups.map((g: any, k: number) => box(g.id, boxes[c.nodes.length + k])),
      edges: c.edges.map((e: any, k: number) => ({
        id: e.id, points: paths[k][2],
        label: e.label ? { x: paths[k][0], y: paths[k][1], width: e.width, height: e.height } : null,
      })),
    }
    const { document } = await must({ op: "create", graph: graphOf(c), scene })
    const r = await tryEdit(t, c.id, document, review(c.edges[c.split].id))
    rows.push({
      id: c.id, crossingsBefore: r?.changes.summary.crossingsBefore, crossingsAfter: r?.changes.summary.crossingsAfter,
      m0CrossingsAfter: quality[i].after.metrics.crossings,
    })
  }
  return { ...t, rows }
}

/** Free space from box a to box b along the reading direction; negative when they overlap in it or b comes first. */
function ahead(d: string, a: any, b: any) {
  const [k, size] = d === "TB" || d === "BT" ? ["y", "height"] : ["x", "width"]
  return (d === "TB" || d === "LR" ? 1 : -1) * (b[k] - a[k]) - (a[size] + b[size]) / 2
}

/** Splits every edge. On edges that ran forward, also counts where the step landed in reading order. */
async function everySplit(list: any[]) {
  const out: Record<string, Tally & { inOrder: number; beside: number; against: number }> = {}
  for (const c of list) {
    const doc = await create(c), t = (out[c.id] = { ...tally(), inOrder: 0, beside: 0, against: 0 })
    for (const e of c.edges) {
      const next = (await tryEdit(t, c.id, doc, review(e.id)))?.document
      const at = (d: any, id: string) => d.scene.nodes.find((n: any) => n.id === id)
      if (!next || ahead(c.dir, at(doc, e.a), at(doc, e.b)) < 0) continue
      const [a, step, b] = [e.a, "review", e.b].map((id) => at(next, id))
      if (ahead(c.dir, a, step) >= 0 && ahead(c.dir, step, b) >= 0) t.inOrder++
      else if (ahead(c.dir, step, a) >= 0 || ahead(c.dir, b, step) >= 0) t.against++
      else t.beside++
    }
  }
  return out
}

const LONG = "Escalate to the regional compliance team before release"
const kinds: Record<string, (g: any) => any[][]> = {
  "relabel a node": (g) => g.nodes.map((n: any) => [{ op: "updateNode", id: n.id, label: n.label + " and confirm" }]),
  "relabel a node, 55 characters": (g) => g.nodes.map((n: any) => [{ op: "updateNode", id: n.id, label: LONG }]),
  "label an edge": (g) => g.edges.map((e: any) => [{ op: "updateEdge", id: e.id, label: "needs review" }]),
  "label an edge, 55 characters": (g) => g.edges.map((e: any) => [{ op: "updateEdge", id: e.id, label: LONG }]),
  "clear an edge label": (g) => g.edges.map((e: any) => [{ op: "updateEdge", id: e.id, label: "" }]),
  "add an edge": (g) => g.nodes.map((n: any, i: number) => [{ op: "addEdge", edge: { id: "new", from: n.id, to: g.nodes[(i * 3 + 2) % g.nodes.length].id, label: i % 2 ? "also" : "" } }]),
  "add a connected node": (g) => g.nodes.map((n: any, i: number) => [{ op: "addNode", node: { id: "leaf", label: "Archive copy" } }, { op: "addEdge", edge: { id: "new", from: n.id, to: "leaf", label: i % 2 ? "copy" : "" } }]),
  "add a loose node": () => [[{ op: "addNode", node: { id: "leaf", label: "Archive copy" } }]],
  "retarget an edge": (g) => g.edges.map((e: any, i: number) => [{ op: "updateEdge", id: e.id, to: g.nodes[(i * 5 + 1) % g.nodes.length].id }]),
  "remove a node and its edges": (g) => g.nodes.map((n: any) => [...g.edges.filter((e: any) => e.from === n.id || e.to === n.id).map((e: any) => ({ op: "removeEdge", id: e.id })), { op: "removeNode", id: n.id }]),
  "insert two steps at once": (g) => g.edges.map((e: any) => [
    { op: "splitEdge", edge: e.id, node: { id: "r1", label: "Review" }, newEdge: { id: "mid" } },
    { op: "splitEdge", edge: "mid", node: { id: "r2", label: "Approved?", shape: "diamond" }, newEdge: { id: "end", label: "yes" } },
  ]),
}

async function byKind(list: any[]) {
  const out: Record<string, Tally> = Object.fromEntries(Object.keys(kinds).map((k) => [k, tally()]))
  for (const c of list) {
    const doc = await create(c)
    for (const [k, make] of Object.entries(kinds)) for (const edits of make(doc.graph)) await tryEdit(out[k], c.id, doc, edits)
  }
  return out
}

const SEED = 20261225
const STEPS = 12
/** Twelve different edits in a row on one diagram, then twelve undos. */
async function sequences(list: any[]) {
  let seed = SEED
  const pick = (n: number) => Math.floor(((seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0) / 2 ** 32) * n)
  const words = ["Review", "Legal sign-off", "Notify customer by email", "Retry", "Archive", "Escalate to the on-call engineer"]
  const t = tally(), rows = []
  for (const c of list) {
    const start = await create(c)
    let doc = start
    const done = []
    for (let i = 0; i < STEPS; i++) {
      const { nodes, edges } = doc.graph
      const e = edges[pick(edges.length)], n = nodes[pick(nodes.length)], label = words[pick(words.length)], kind = pick(6)
      const edits: any[] =
        kind < 2 ? [{ op: "splitEdge", edge: e.id, node: { id: "s" + i, label, shape: pick(4) ? "rect" : "diamond" }, newEdge: { id: "x" + i } }]
          : kind === 2 ? [{ op: "updateNode", id: n.id, label }]
            : kind === 3 ? [{ op: "updateEdge", id: e.id, label }]
              : kind === 4 ? [{ op: "addEdge", edge: { id: "x" + i, from: n.id, to: nodes[pick(nodes.length)].id, label: pick(2) ? label : "" } }]
                : [{ op: "addNode", node: { id: "s" + i, label } }, { op: "addEdge", edge: { id: "x" + i, from: n.id, to: "s" + i } }]
      const r = await tryEdit(t, `${c.id} step ${i}`, doc, edits)
      if (!r) continue
      if (r.changes.tx !== doc.tx) done.push(r.changes)
      doc = r.document
    }
    let back = doc
    for (const changes of done.reverse()) back = (await must({ op: "undo", document: back, changes })).document
    const crossings = (d: any) => assess(...m0Form(d)).crossings
    rows.push({ id: c.id, crossingsBefore: crossings(start), crossingsAfter: crossings(doc), unwound: back.digest === start.digest, digest: doc.digest })
  }
  return { seed: SEED, stepsPerDiagram: STEPS, ...t, rows }
}

const ordinary = cases.filter((c) => !dense(c))
const results: any = { corpus: await corpus() }
console.log("corpus done")
results.adoptedM0Scenes = await adopted()
results.everySplit = await everySplit(check ? ordinary : cases)
console.log("every-edge splits done")
results.editKinds = await byKind(ordinary)
console.log("edit kinds done")
results.sequences = await sequences(ordinary)
engine.close()

const rows = results.corpus
const count = (f: (r: any) => boolean) => rows.filter(f).length
const total = (f: (r: any) => number) => rows.reduce((n: number, r: any) => n + f(r), 0)
const flat = rows.filter((_: any, i: number) => !cases[i].groups.length)
results.summary = {
  m1: {
    laidOutCleanly: count((r) => r.before.pass), bothPass: count((r) => r.before.pass && r.after.pass),
    unrelatedNodesMoved: total((r) => r.unrelatedNodesMoved), unrelatedEdgesRerouted: total((r) => r.unrelatedEdgesRerouted),
  },
  m0: {
    laidOutCleanly: count((r) => r.m0.before.pass), bothPass: count((r) => r.m0.before.pass && r.m0.after.pass),
    unrelatedNodesMoved: total((r) => r.m0.unrelatedNodesMoved), unrelatedEdgesRerouted: total((r) => r.m0.unrelatedEdgesRerouted),
  },
  unrelatedNodes: total((r) => r.unrelatedNodes), unrelatedEdges: total((r) => r.unrelatedEdges),
  flatCrossings: {
    m0: [flat.reduce((n: number, r: any) => n + r.m0.before.crossings, 0), flat.reduce((n: number, r: any) => n + r.m0.after.crossings, 0)],
    m1: [flat.reduce((n: number, r: any) => n + r.before.crossings, 0), flat.reduce((n: number, r: any) => n + r.after.crossings, 0)],
  },
}
const file = new URL("results.json", import.meta.url)
if (check) {
  const saved = JSON.parse(fs.readFileSync(file, "utf8"))
  for (const c of cases.filter(dense)) delete saved.everySplit[c.id]
  assert.deepEqual(results, saved)
  console.log("matches verify/results.json")
} else fs.writeFileSync(file, JSON.stringify(results, null, 1) + "\n")
const sum = (ts: Tally[]) => ({ edits: ts.reduce((n, t) => n + t.edits, 0), applied: ts.reduce((n, t) => n + t.applied, 0), collisions: ts.reduce((n, t) => n + t.collisions, 0), undone: ts.reduce((n, t) => n + t.undoneExactly, 0) })
console.log(JSON.stringify(results.summary, null, 1))
console.log("every split", sum(Object.values(results.everySplit)), "kinds", sum(Object.values(results.editKinds)), "sequences", sum([results.sequences]))
console.log(requests, "requests, identical natively and in WebAssembly")
