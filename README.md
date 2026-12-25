# ChiselKit Diagram

**An editable, agent-native graph for flowcharts and service maps. Small edits stay small.**

> **Status: early engine, not a product.** The M1 core edits and lays out diagrams from native Rust or WebAssembly. There is no published package, Mermaid import or export, renderer, hosted service or user interface yet.

## The problem

Here is a checkout flow someone drew last week:

```mermaid
flowchart LR
  submit[Submit order] --> pay{Payment OK?}
  pay -- approved --> ship[Ship order]
  pay -- rejected --> notify[Notify customer]
```

Now someone asks an agent: *"put a review step on the rejected branch."* The result should be:

```mermaid
flowchart LR
  submit[Submit order] --> pay{Payment OK?}
  pay -- approved --> ship[Ship order]
  pay -- rejected --> review(Manual review)
  review --> notify[Notify customer]
```

The engine makes this edit today, and nothing else in the diagram moves:

![Engine output before and after inserting the review step](docs/m1-review-step.svg)

With today's text-first diagram tools, the agent edits Mermaid source and re-renders. Nothing tells it — or you — what actually changed: which boxes moved, which lines were rerouted, whether a label now sits on top of another edge. A teammate who connected something to `notify` a minute ago can be silently overwritten, and "undo" means pasting back old text. Layout is recomputed from scratch, so a one-line change can reshuffle the whole picture.

ChiselKit Diagram treats the diagram as a **semantic graph** instead of a picture. Nodes and edges have stable IDs, so "the rejected branch" is one edge that can be split in place, keeping its ID and condition on the first leg. An agent previews exactly what will move, applies the edit once, gets an exact diff back, and can undo it without deleting a teammate's newer work. If no collision-free arrangement is found around the existing diagram, the edit is refused with the affected IDs. A full relayout happens only when asked for.

Drawing the same scene in SVG and Canvas, and exchanging Mermaid, are planned in the [gameplan](docs/gameplan.md) and not built.

## Try it

You need Rust and Node 24; there are no packages to install.

```sh
git clone https://github.com/IntentionalitySoftware/chiselkit-diagram
cd chiselkit-diagram
cargo build --locked --release --lib --target wasm32-unknown-unknown
```

Save this as `try.mjs` in the same folder and run `node try.mjs`:

```js
import fs from "node:fs"
import { open } from "./js/diagram.mjs"

const wasm = fs.readFileSync("target/wasm32-unknown-unknown/release/chiselkit_diagram.wasm")
const diagram = open(new WebAssembly.Module(wasm))

const { document } = diagram.create({
  direction: "LR",
  nodes: [
    { id: "submit", label: "Submit order" },
    { id: "pay", label: "Payment OK?", shape: "diamond" },
    { id: "ship", label: "Ship order" },
    { id: "notify", label: "Notify customer" },
  ],
  edges: [
    { id: "start", from: "submit", to: "pay" },
    { id: "approved", from: "pay", to: "ship", label: "approved" },
    { id: "rejected", from: "pay", to: "notify", label: "rejected" },
  ],
}).value

const edit = [{
  op: "splitEdge", edge: "rejected",
  node: { id: "review", label: "Manual review", shape: "round" },
  newEdge: { id: "reviewed" },
}]
console.log(diagram.preview(document, edit).value.changes.summary)

const after = diagram.apply(document, edit, document.tx).value
const undone = diagram.undo(after.document, after.changes).value
console.log(undone.document.digest === document.digest) // true
```

Every call returns `{ ok: true, value }` or `{ ok: false, code, message, details }`. The native binary speaks the same JSON, one request per line. See [the M1 notes](docs/m1-incremental-editing.md) for the operations, failure codes and limits, and [`js/diagram.d.ts`](js/diagram.d.ts) for the types.

## How well it works

Measured on M0's 30 frozen graphs with M0's own scene checker, splitting one edge in each:

| | M0 probe | M1 engine |
|---|---:|---:|
| Clean and within the crossing cap, before and after | 19 of 30 | **30 of 30** |
| Unrelated boxes moved | 343 of 388 | **0** |
| Unrelated lines rerouted | 535 of 578 | **0** |

The M1 engine spaces its first layout more widely than M0 did, to leave room for later steps. At M0's spacing it scored 29 and still moved nothing unrelated.

Across 4,202 attempted edits of twelve kinds and in random sequences, 4,194 applied, none produced a collision, and every one undid exactly. The other eight were refused, all in one diagram whose groups are packed too tightly to grow. Native and WebAssembly responses were byte-identical.

The main limits: 120 nodes and 250 edges, about 1.7 seconds for the first layout of a dense graph, and crossings that build up over many edits until you ask for a relayout. [Full results and limits](docs/m1-incremental-editing.md).

## What M0 found

M0 was the feasibility research before the engine. It asked whether a deterministic engine like this is feasible, and which layout foundation to build on. It measured TypeScript [Dagre](https://github.com/dagrejs/dagre) against two Rust ports compiled to WASM on twelve invented fixtures, then added scale and routing follow-ups. All runs were local, on one Apple M4 mini.

**Placement: Dugong is far faster than TS Dagre, and bigger.** Dugong 0.12.4 (MIT OR Apache-2.0, from the [Merman](https://github.com/Latias94/merman) project) was chosen for node placement, and M1 pins it behind an original adapter:

| Placement only (no routing) | TS Dagre 3.1.5 | Dugong 0.12.4 WASM |
|---|---:|---:|
| 50 nodes / 80 edges, warm p95 | 7.53 ms | 0.59 ms |
| 100 nodes / 180 edges, warm p95 | 23.16 ms | 1.32 ms |
| 1,000 nodes / 1,800 edges, warm | 2,380 and 2,813 ms (two samples) | 53.3 ms median |
| Module size, gzip | 17,371 B | 222,791 B |

TypeScript Dagre remains the simpler, much smaller alternative, and both met the provisional 100 ms placement budget on the original corpus. Dugong's advantage matters when layout runs repeatedly during preview and validation, or on dense graphs. These are placement numbers on one machine, not routing speed, readability or a hosted capacity limit.

The direction is a TypeScript host with one Rust/WASM domain core holding graph edits, routing and the Mermaid adapter, plus an original, narrow Mermaid subset adapter (`flowchart`/`graph`, four directions, three shapes, labeled edges, one group level). The lean Merman parser is not adopted while its Unicode and HTML-entity data obligations are unresolved. See the [M0 report](docs/m0-report.md) and [scale addendum](docs/m0-scale.md).

**What M0 left open:**

- **Collision-free routing.** No placement candidate produced collision-free geometry, and all missed the per-case crossing limits on both dense meshes. A bounded orthogonal router probe (TypeScript, experimental) passed geometry checks on 26 of 30 fixtures, but passed both gates before *and* after an edit on only 19 of 30. Long labels and dense meshes failed, and graphs of 250+ nodes hit the work cap. M1 routes all 30 without a collision; graphs above its size limit are refused. See [routing](docs/m0-routing.md).
- **Small edits moved too much.** Splitting one edge moved 343 of 388 unrelated boxes across the routing corpus, and all 98 unrelated nodes in the largest M0 case. This is what M1 set out to fix.
- **Hosted capacity is still not measured.** A local `workerd` private-RPC and SQLite Durable Object harness is prepared but has not been run. No isolate memory, CPU or concurrency limit has been established, and none of the numbers above is a service guarantee.

## Explore the research

The quickest way in is the two visual comparisons. They are self-contained HTML files; clone the repository and open them in a browser:

- [`research/m0/comparison.html`](research/m0/comparison.html) — six paired placement examples with edit previews.
- [`research/m0/routing/routing.html`](research/m0/routing/routing.html) — the routing probe, before and after an edge split.

To check the published evidence without installing anything, verify the frozen inputs and recompute the summary from the saved raw results (Node 24 runs the TypeScript directly):

```sh
git clone https://github.com/IntentionalitySoftware/chiselkit-diagram
cd chiselkit-diagram/research/m0
shasum -a 256 -c freeze.sha256   # on Linux: sha256sum -c freeze.sha256
node score.ts
```

`score.ts` rewrites `summary.json`; it should match the committed file. A full rerun of the benchmarks rebuilds the Rust and WASM probes and assumes macOS on Apple silicon — see [`research/m0/README.md`](research/m0/README.md) for the steps and measurement limits, and [`research/m0/routing/README.md`](research/m0/routing/README.md) for the routing follow-up.

## What's in the repository

| Path | Contents |
|---|---|
| [`crates/chiselkit-diagram/`](crates/chiselkit-diagram) | The engine: graph edits, layout, routing, scene checks, change sets |
| [`js/`](js) | JavaScript host for the WebAssembly module, with types |
| [`verify/`](verify) | Comparison with M0, timings and their recorded results |
| [`docs/m1-incremental-editing.md`](docs/m1-incremental-editing.md) | M1 contract, method, results and limits |
| [`docs/gameplan.md`](docs/gameplan.md) | v1 gameplan: foundation, document and edit contract, layout verification, hosting boundary, milestones |
| [`docs/m0-report.md`](docs/m0-report.md) | M0 placement, parsing and replay results with the foundation recommendation |
| [`docs/m0-scale.md`](docs/m0-scale.md) | Scale sweep (250–2,500 nodes) and exact module sizes |
| [`docs/m0-routing.md`](docs/m0-routing.md) | Routing probe results and what Cloudflare documents about capacity |
| [`docs/m0-license-review.md`](docs/m0-license-review.md) | Dependency and attribution review of every candidate |
| [`research/m0/`](research/m0/README.md) | Harness scripts, frozen fixtures and checksums, lockfiles, scene checker, raw results, logs and rerun instructions |
| [`research/m0/third-party/`](research/m0/third-party/INDEX.md) | License and notice texts collected from the evaluated upstream packages |

The engine links Dugong and a few small crates; [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md) lists them. The research harness pins its dependencies in `Cargo.lock` and `package-lock.json`. Mermaid, jsdom and elkjs appear there only as test-only oracles that ran in separate local processes; none of their code is included here, and elkjs must never be linked into or shipped with ChiselKit code. No compiled binaries, WASM modules, fonts or customer data are included. All fixtures are invented or synthetic.

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT) at your option. See [`LICENSE`](LICENSE). Third-party texts under `research/m0/third-party/` and `research/m0/md-LICENSE-*` remain under their own terms.

---

## ChiselKit

ChiselKit is a family of headless, deterministic document and tool engines built for both AI agents and people:

- [ChiselKit Brain](https://github.com/IntentionalitySoftware/chiselkit-brain) — Optional TypeScript runtime for journals, snapshots, undo, and external jobs.
- [ChiselKit Calendar](https://github.com/IntentionalitySoftware/chiselkit-calendar) — Headless RFC 5545 calendar, recurrence, time-zone, and slot-finding engine.
- [ChiselKit Deck](https://github.com/IntentionalitySoftware/chiselkit-deck) — Early prototypes for measured-fit slide layouts and editable PPTX/PDF export.
- [ChiselKit Diagram](https://github.com/IntentionalitySoftware/chiselkit-diagram) — Feasibility research and plan for semantic graph editing and layout.
- [ChiselKit Doc](https://github.com/IntentionalitySoftware/chiselkit-doc) — Headless Word and Markdown review engine with proposals and replay.
- [ChiselKit Ledger](https://github.com/IntentionalitySoftware/chiselkit-ledger) — Phase 0 contract and verified fixtures for double-entry accounting.
- [ChiselKit Plan](https://github.com/IntentionalitySoftware/chiselkit-plan) — Stage 0 specification and verified reference for project scheduling.
- [ChiselKit Sheet](https://github.com/IntentionalitySoftware/chiselkit-sheet) — Headless Rust/WASM spreadsheet engine compatible with Excel formulas.
- [ChiselKit Video](https://github.com/IntentionalitySoftware/chiselkit-video) — Headless timeline editor prototype with deterministic render planning.
