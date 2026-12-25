// Draws engine output. Run directly, it rewrites docs/m1-review-step.svg.
import fs from "node:fs"
import { wasm } from "./lib.ts"

const esc = (s: string) => s.replace(/[&<>"]/g, (c) => `&#${c.charCodeAt(0)};`)
const rect = (b: any, more: string) => `<rect x="${b.x - b.width / 2}" y="${b.y - b.height / 2}" width="${b.width}" height="${b.height}" ${more}/>`
const text = (x: number, y: number, t: string, more = "") => `<text x="${x}" y="${y}" dy=".34em" ${more}>${esc(t)}</text>`

/** One scene as SVG content, with IDs in `marked` drawn as new. */
export function scene(doc: any, marked: string[] = []) {
  const { graph: g, scene: s } = doc
  const groups = s.groups.map((b: any, i: number) => rect(b, 'rx="9" fill="none" stroke="#667" stroke-dasharray="6 4"') + text(b.x, b.y - b.height / 2 + 12, g.groups[i].label, 'font-size="11" fill="#445"'))
  const lines = s.edges.map((r: any) => {
    const [x, y] = r.points.at(-1), [u, v] = r.points.at(-2)
    const dx = Math.sign(u - x), dy = Math.sign(v - y)
    const head = `${x},${y} ${x + 10 * dx + 5 * dy},${y + 10 * dy + 5 * dx} ${x + 10 * dx - 5 * dy},${y + 10 * dy - 5 * dx}`
    const ink = marked.includes(r.id) ? "#1558c0" : "#556"
    return `<polyline points="${r.points.join(" ")}" fill="none" stroke="${ink}" stroke-width="${marked.includes(r.id) ? 2.2 : 1.6}"/><polygon points="${head}" fill="${ink}"/>`
  })
  const labels = s.edges.map((r: any, i: number) => (r.label ? text(r.label.x, r.label.y, g.edges[i].label, 'font-size="11" fill="#234a7a"') : ""))
  const nodes = s.nodes.map((b: any, i: number) => {
    const n = g.nodes[i], isNew = marked.includes(n.id)
    const look = `fill="${isNew ? "#e2edff" : "#fff"}" stroke="${isNew ? "#1558c0" : "#334"}" stroke-width="${isNew ? 2.4 : 1.4}"`
    const [w, h] = [b.width / 2, b.height / 2]
    const shape = n.shape === "diamond" ? `<polygon points="${b.x},${b.y - h} ${b.x + w},${b.y} ${b.x},${b.y + h} ${b.x - w},${b.y}" ${look}/>` : rect(b, `rx="${n.shape === "round" ? 10 : 3}" ${look}`)
    return shape + text(b.x, b.y, n.label)
  })
  return [...groups, ...lines, ...nodes, ...labels].join("\n")
}

/** [left, top, right, bottom] of everything drawn. */
export function bounds(doc: any) {
  const boxes = [...doc.scene.nodes, ...doc.scene.groups, ...doc.scene.edges.flatMap((r: any) => [...(r.label ? [r.label] : []), ...r.points.map(([x, y]: number[]) => ({ x, y, width: 0, height: 0 }))])]
  const edge = (k: string, size: string, sign: number) => Math[sign < 0 ? "min" : "max"](...boxes.map((b) => b[k] + (sign * b[size]) / 2))
  return [edge("x", "width", -1), edge("y", "height", -1), edge("x", "width", 1), edge("y", "height", 1)]
}

export const sheet = (w: number, h: number, body: string) =>
  `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${w} ${h}" width="${w}" height="${h}" font-family="ui-monospace, Menlo, Consolas, monospace" font-size="13" text-anchor="middle"><rect width="100%" height="100%" fill="#fff"/>\n${body}\n</svg>\n`

if (import.meta.main) {
  const host = wasm()
  const made: any = host.create({
    direction: "LR",
    nodes: [
      { id: "submit", label: "Submit order" }, { id: "pay", label: "Payment OK?", shape: "diamond" },
      { id: "ship", label: "Ship order" }, { id: "notify", label: "Notify customer" },
    ],
    edges: [
      { id: "start", from: "submit", to: "pay" }, { id: "approved", from: "pay", to: "ship", label: "approved" },
      { id: "rejected", from: "pay", to: "notify", label: "rejected" },
    ],
  })
  const before = made.value.document
  const { document: after, changes }: any = (host.apply(before, [
    { op: "splitEdge", edge: "rejected", node: { id: "review", label: "Manual review", shape: "round" }, newEdge: { id: "reviewed" } },
  ]) as any).value
  const [l, t, r, b] = [bounds(before), bounds(after)].reduce((p, q) => [Math.min(p[0], q[0]), Math.min(p[1], q[1]), Math.max(p[2], q[2]), Math.max(p[3], q[3])])
  const [w, h] = [r - l + 32, b - t + 32]
  const place = (y: number, title: string, body: string) =>
    `<text x="16" y="${y + 18}" text-anchor="start" font-weight="bold">${title}</text><g transform="translate(${16 - l} ${y + 44 - t})">${body}</g>`
  fs.writeFileSync(new URL("../docs/m1-review-step.svg", import.meta.url), sheet(w, 2 * h + 56, place(0, "Before", scene(before)) + place(h + 28, "After splitEdge on “rejected”", scene(after, ["review", "rejected", "reviewed"]))))
  console.log(JSON.stringify(changes.summary))
}
