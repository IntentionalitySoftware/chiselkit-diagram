// The M0 baseline for the every-edge sweep: M0's probe, unchanged, on the same
// edits. Needs the M0 placement module, which is not committed; see
// research/m0/README.md for how to build it.
//
//   node verify/m0-every-split.ts path/to/du.wasm
import fs from "node:fs"
import { route } from "../research/m0/routing/router.ts"
import { shift } from "../research/m0/routing/checks.ts"
import { edit, wasm } from "../research/m0/common.ts"
import { cases } from "./lib.ts"

const api = wasm(new WebAssembly.Module(fs.readFileSync(process.argv[2])))
const out: any = {}
for (const c of cases) {
  const before: any = route(api, c)
  const t = { edits: 0, collisionFree: 0, unrelatedNodes: 0, unrelatedNodesMoved: 0, movedAfterTranslation: 0, movingUnrelatedNodes: 0, addedCrossings: 0, worstAddedCrossings: 0 }
  for (const [split] of c.edges.entries()) {
    const d = { ...c, split }, after: any = route(api, edit(d))
    t.edits++
    t.collisionFree += Number(after.code === "OK")
    if (c.nodes.length > new Set([c.edges[split].a, c.edges[split].b]).size) {
      const s = shift(d, before.scene, after.scene)
      t.unrelatedNodes += s.total
      t.unrelatedNodesMoved += s.moved
      t.movedAfterTranslation += s.adjustedMoved
      t.movingUnrelatedNodes += Number(s.moved > 0)
    }
    const added = after.metrics.crossings - before.metrics.crossings
    t.addedCrossings += added
    t.worstAddedCrossings = Math.max(t.worstAddedCrossings, added)
  }
  out[c.id] = t
}
fs.writeFileSync(new URL("m0-every-split.json", import.meta.url), JSON.stringify(out, null, 1) + "\n")
const sum = (k: string) => Object.entries(out).filter(([id]) => !id.startsWith("mesh")).reduce((n, [, t]: any) => n + t[k], 0)
console.log("without the dense meshes", Object.fromEntries(Object.keys(out.approval).map((k) => [k, k.startsWith("worst") ? undefined : sum(k)])))
