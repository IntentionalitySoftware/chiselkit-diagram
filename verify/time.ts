// Times the WebAssembly build through the JS host, JSON copies and all checks
// included. Writes verify/timings.json; numbers belong to the machine they came from.
import fs from "node:fs"
import os from "node:os"
import { gzipSync } from "node:zlib"
import { large } from "../research/m0/routing/large.ts"
import { cases, graphOf, review, wasm, wasmPath } from "./lib.ts"

const rank = (xs: number[], p: number) => +[...xs].sort((a, b) => a - b)[Math.ceil(p * xs.length) - 1].toFixed(2)
const clock = (n: number, f: () => any) => {
  let value: any
  f()
  const ms = Array.from({ length: n }, () => {
    const t = performance.now()
    value = f()
    return performance.now() - t
  })
  return { value, median: rank(ms, 0.5), p95: rank(ms, 0.95) }
}

const rows = cases.map((c) => {
  const host = wasm(), n = c.nodes.length >= 50 ? 5 : 20
  const made = clock(n, () => host.create(graphOf(c)))
  const doc = made.value.value.document
  // Every edge in turn, so an easy or a hard spot does not stand for the diagram.
  const splits = c.edges.slice(0, 40).map((e: any) => {
    const t = performance.now()
    host.apply(doc, review(e.id))
    return performance.now() - t
  })
  const small = clock(n, () => host.apply(doc, [{ op: "removeEdge", id: c.edges[0].id }]))
  return {
    id: c.id, nodes: c.nodes.length, edges: c.edges.length,
    create: { median: made.median, p95: made.p95 }, split: { median: rank(splits, 0.5), p95: rank(splits, 0.95), max: rank(splits, 1) },
    removeEdge: { median: small.median, p95: small.p95 }, memoryMiB: +(host.memory() / 2 ** 20).toFixed(1),
  }
})
// Near the documented size limit, on shapes the corpus does not have.
const limit = []
for (const [kind, n] of [["mixed", 110], ["mesh", 110]] as const) {
  const c: any = large(kind, n), host = wasm()
  const g = graphOf({ groups: [], ...c })
  const t = performance.now(), r: any = host.create(g), ms = performance.now() - t
  const row: any = { kind, nodes: g.nodes.length, edges: g.edges.length, create: r.ok ? +ms.toFixed(0) : r.code, memoryMiB: +(host.memory() / 2 ** 20).toFixed(1) }
  if (r.ok) {
    const t = performance.now(), s: any = host.apply(r.value.document, review(g.edges[Math.floor(g.edges.length / 2)].id))
    row.split = s.ok ? +(performance.now() - t).toFixed(0) : s.code
  }
  limit.push(row)
}
const module = fs.readFileSync(wasmPath)
const out = {
  machine: `${os.cpus()[0].model}, ${os.platform()} ${os.arch()}, Node ${process.version}`, unit: "ms",
  module: { bytes: module.length, gzip: gzipSync(module, { level: 9 }).length, imports: WebAssembly.Module.imports(new WebAssembly.Module(module)).length },
  rows, limit,
}
fs.writeFileSync(new URL("timings.json", import.meta.url), JSON.stringify(out, null, 1) + "\n")
console.table(rows.map((r) => ({ id: r.id, size: `${r.nodes}/${r.edges}`, create: r.create.median, "split median": r.split.median, "split p95": r.split.p95, "split max": r.split.max, "remove edge": r.removeEdge.median, MiB: r.memoryMiB })))
console.log(out.machine, out.module, limit)
