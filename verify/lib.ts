import fs from "node:fs"
import { spawn } from "node:child_process"
import { createInterface } from "node:readline"
import { open } from "../js/diagram.mjs"

const root = new URL("..", import.meta.url).pathname
const m0 = root + "research/m0/routing/"
const read = (path: string) => JSON.parse(fs.readFileSync(path, "utf8"))

/** The frozen M0 corpus, ELK references and recorded M0 scores. */
export const cases: any[] = read(m0 + "cases.json")
export const elk: any[] = read(m0 + "elk-results.json")
export const quality: any[] = read(m0 + "quality.json").data
export const m0Scenes: any[] = read(m0 + "scenes.json")

export const wasmPath = root + "target/wasm32-unknown-unknown/release/chiselkit_diagram.wasm"
export const nativePath = root + "target/release/chiselkit-diagram"
export const wasm = () => open(new WebAssembly.Module(fs.readFileSync(wasmPath)))

/** The native binary as one long-lived process: a request in, the raw response line out. */
export function native() {
  const child = spawn(nativePath, { stdio: ["pipe", "pipe", "inherit"] })
  const lines = createInterface({ input: child.stdout })[Symbol.asyncIterator]()
  return {
    async raw(request: unknown): Promise<string> {
      child.stdin.write(JSON.stringify(request) + "\n")
      const { value, done } = await lines.next()
      if (done) throw Error("the native engine exited")
      return value
    },
    close: () => child.stdin.end(),
  }
}

export function graphOf(c: any) {
  return {
    direction: c.dir,
    nodes: c.nodes.map((n: any) => ({
      ...n,
      group: c.groups.find((g: any) => g.members.includes(n.id))?.id ?? null,
    })),
    edges: c.edges.map((e: any) => ({
      id: e.id, from: e.a, to: e.b, label: e.label,
      ...(e.label ? { labelWidth: e.width, labelHeight: e.height } : {}),
    })),
    groups: c.groups.map(({ id, label }: any) => ({ id, label })),
  }
}

/** A document in the shape M0's checks read: [case, scene]. */
export function m0Form(doc: any, simple = false): [any, any] {
  const { graph: g, scene: s } = doc
  const c = {
    dir: g.direction, simple, split: 0,
    nodes: g.nodes,
    edges: g.edges.map((e: any) => ({ id: e.id, a: e.from, b: e.to, label: e.label, width: e.labelWidth, height: e.labelHeight })),
    groups: g.groups.map((k: any) => ({ ...k, members: g.nodes.filter((n: any) => n.group === k.id).map((n: any) => n.id) })),
  }
  const box = (b: any) => [b.x, b.y, b.width, b.height]
  return [c, [[...s.nodes, ...s.groups].map(box), s.edges.map((r: any) => [r.label?.x ?? null, r.label?.y ?? null, r.points])]]
}

/** The M0 edit: a 96 x 44 Review step on one edge. */
export const review = (edge: string) => [
  { op: "splitEdge", edge, node: { id: "review", label: "Review", width: 96, height: 44 }, newEdge: { id: "last" } },
]

/** Reverses object key order, to show it does not matter. */
export const reversed = (x: any): any =>
  Array.isArray(x) ? x.map(reversed)
    : x && typeof x === "object" ? Object.fromEntries(Object.entries(x).reverse().map(([k, v]) => [k, reversed(v)])) : x
