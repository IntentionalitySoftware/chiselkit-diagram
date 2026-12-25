# M1 · stable incremental editing

**A diagram can now take a small edit without being redrawn.** The core in [`crates/chiselkit-diagram`](../crates/chiselkit-diagram) places what is new, reroutes what has to change, leaves the rest at the same coordinates, and refuses with affected IDs when it cannot do that without a collision. It is headless Rust that also runs as WebAssembly.

![A Review step inserted on the rejected branch; the other boxes and lines keep their coordinates](m1-review-step.svg)

Engine output, before and after one `splitEdge` ([`verify/draw.ts`](../verify/draw.ts)). Only the split edge changed.

## Scope

In: rectangles, rounded boxes and diamonds, labeled edges, four directions, loops, parallel edges, one level of groups, seven edits, preview, undo, replay, and an explicit relayout.

Not in M1: Mermaid import or export, SVG or Canvas rendering, a CLI beyond JSON lines, storage, provenance, hosting or a user interface. The [gameplan](gameplan.md) lists some of these under M1; this milestone covers only the editing core. Groups and direction are fixed when a diagram is created.

## Contract

Every operation is a pure function from one JSON request to one JSON response. The host keeps the document.

| Operation | Result |
|---|---|
| `create` | Lays out a graph. Given a `scene`, takes that geometry over unchanged if it passes every check. |
| `preview`, `apply` | The same computation. `preview` returns only the change set. |
| `undo` | Reverses one change as a new version, keeping later work on other items. |
| `replay` | Applies a change set to exactly the version it was made against and checks the resulting digest. |
| `relayout` | Starts the layout again. The only operation that redraws the diagram, and never automatic. |
| `verify` | Checks a document's digest, references and geometry. |

Edits are `addNode`, `updateNode`, `removeNode`, `addEdge`, `updateEdge`, `removeEdge` and `splitEdge`. A batch applies in order, whole or not at all. `splitEdge` keeps the edge's ID and label on the first leg. `removeNode` refuses while edges are attached, so nothing disappears by implication. Types are in [`js/diagram.d.ts`](../js/diagram.d.ts).

A document carries `tx` and a SHA-256 `digest` of its graph and geometry. A supplied `baseTx` that is out of date returns `Conflict` with the current head. Undo returns `Conflict` when later work changed or depends on the same items.

Failures are `{ ok: false, code, message, details }` and never include a partly changed document:

| Code | Meaning |
|---|---|
| `BadRequest`, `InvalidDocument`, `NotFound`, `InvalidEdit` | The request, document, ID or edit is wrong. |
| `Conflict` | The document has moved on. |
| `LayoutUnsatisfied` | No clean arrangement was found around the existing diagram. Names the nodes and edges, with `relayout` as the remedy. |
| `WorkLimit`, `TooLarge` | The search budget or a size limit was reached. |
| `EngineUnavailable` | JavaScript host only: the WebAssembly instance trapped and was discarded. Safe to retry. |

## How an edit works

1. Unchanged boxes and lines are fixed in place. Geometry is in whole 1/64 px units.
2. A new or resized box is tried in free space near its neighbours. If that is poor, the engine also prices moving up to eight boxes out of the way. It never shifts the whole diagram.
3. Its lines are routed at right angles around boxes, labels and group titles, with bends and crossings as costs. Each label gets its own space. A line elsewhere is rerouted only when it is in the way or doing so removes crossings.
4. A separate checker examines the finished scene. It shares no state with the router, and nothing is returned until it finds no fault.

[Dugong](https://github.com/Latias94/merman) 0.12.4 supplies initial box positions behind the `Placer` trait in [`place.rs`](../crates/chiselkit-diagram/src/place.rs). Its edge paths are discarded.

## Results against M0

`verify/run.ts` uses M0's 30 frozen graphs, its unmodified scene checker and its crossing caps. M0 is its routing probe, which laid the diagram out again after each edit.

| Splitting M0's chosen edge, 30 graphs | M0 | M1 |
|---|---:|---:|
| Clean first layout, within the crossing cap | 21 | **30** |
| Also clean and within the cap after the edit | 19 | **29** |
| Unrelated boxes moved, of 388 | 343 | **0** |
| Unrelated lines rerouted, of 578 | 535 | **0** |
| Crossings in the 26 ungrouped graphs, before → after | 525 → 575 | **317 → 317** |

The one miss is `cart`, which goes from 1 to 2 crossings against a cap of 1. It has no collision.

The cases M0 named:

| Case | M0 | M1 |
|---|---|---|
| Long labels: `support`, `import` | Collisions in the first layout of both, and in `import` after the edit | Clean before and after, no crossings |
| `rollout`, 25 boxes | 0 → 10 crossings | 0 → 0 |
| `platform`, 49 boxes | 0 → 9 crossings, all 47 unrelated boxes moved | 0 → 0, none moved |
| `mesh50`, 50 boxes and 80 lines | Collisions; 152 → 168 crossings | Clean; 75 → 74 |
| `mesh100`, 100 boxes and 180 lines | Collisions; 356 → 368 crossings | Clean; 239 → 239 |

One edge per graph can flatter an engine, so the same run tries much more:

| Edits | Applied | Collisions | Undone exactly | Unrelated boxes moved |
|---|---:|---:|---:|---:|
| Split every edge of all 30 graphs | 608 of 608 | 0 | 608 | 0 |
| Ten other kinds of edit and a double split, on the 28 ordinary graphs | 3,250 of 3,258 | 0 | 3,250 | 0 |
| Twelve random edits in a row on each of the 28 (fixed seed) | 336 of 336 | 0 | 336 | 1 |

- **Refusals.** All eight are `LayoutUnsatisfied` in `audit`, where a group is hemmed in by others and has no room to grow.
- **Crossings.** Splitting every edge of the ordinary graphs added 49 crossings over 348 edits, at most 2 at once. M0's probe added 563 and moved 5,524 of 6,844 unrelated boxes ([`m0-every-split.json`](../verify/m0-every-split.json)). On the dense meshes one split added up to 14.
- **Lines elsewhere.** Those 348 splits rerouted 21 unrelated lines and moved 41 boxes at the ends of the split edge. The change set reports both.
- **Scenes drawn elsewhere.** The engine took over M0's 26 collision-free scenes unchanged and split each one with no unrelated box moved and no crossing added. It rerouted two unrelated lines.
- **Repeatability.** All 8,643 responses were the same bytes from the native binary and the WebAssembly module, and reversing the property order of each input graph did not change its first layout.

Per-case data is in [`verify/results.json`](../verify/results.json).

## Size and speed

One run on an AMD EPYC Linux machine with Node 24, through the JavaScript host with JSON copies and all checks included. These are observations, not guarantees. Full table: [`verify/timings.json`](../verify/timings.json).

| Graph | First layout, median | Split an edge, median | Slowest split |
|---|---:|---:|---:|
| `approval`, 5 boxes / 5 lines | 0.7 ms | 7 ms | 9 ms |
| `rollout`, 25 / 31 | 2.6 ms | 7 ms | 69 ms |
| `platform`, 49 / 66 | 5.7 ms | 7 ms | 372 ms |
| `mesh50`, 50 / 80 | 1,330 ms | 150 ms | 1,748 ms |
| `mesh100`, 100 / 180 | 1,402 ms | 93 ms | 1,619 ms |

The WebAssembly module is 942,489 bytes, or 341,006 gzipped, with no imports. The largest instance held 12.4 MiB.

## Limits

- At most 120 nodes and 250 edges. Larger documents return `TooLarge`.
- Dense graphs are slow. The gameplan's target of 100 ms for 50 nodes and 80 edges is not met on `mesh50`.
- Repeated edits without a relayout accumulate crossings: twelve random edits took `platform` from 0 to 8 and `cart` from 1 to 7. A host may want to offer `relayout`.
- Default sizes assume a fixed-width font. A host that draws in another font must pass its own measured sizes.
- Byte equality was checked between x86-64 Linux and WebAssembly in Node. Browsers, `workerd` and other processors were not tested.
- The graphs are invented and most are small. They are not a sample of real users' diagrams.

## Reproduce

Needs Rust (pinned in `rust-toolchain.toml`) and Node 24. No packages to install.

```sh
cargo test --locked
cargo build --locked --release
cargo build --locked --release --lib --target wasm32-unknown-unknown
node verify/run.ts --check   # everything but every split of the dense meshes, compared with results.json
node verify/run.ts           # everything, rewriting results.json; about 8 minutes
node verify/time.ts          # rewrites timings.json
node verify/draw.ts          # rewrites the drawing above
```

`verify/m0-every-split.ts` recomputes the M0 side of the every-edge comparison and needs M0's placement module, built as described in [`research/m0`](../research/m0/README.md).
