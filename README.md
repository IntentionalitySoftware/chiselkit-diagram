# ChiselKit Diagram

**An editable, agent-native graph for flowcharts and service maps — currently at the research stage.**

> **Status: M0 research and plan only.** There is no engine, library, CLI or service in this repository yet. It contains the v1 plan and the M0 feasibility research behind it: harness scripts, frozen fixtures, raw results and reports. M1 (graph editing) has not been started or authorized.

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

(Both snippets are illustrations of the target edit, not output from this repository.)

With today's text-first diagram tools, the agent edits Mermaid source and re-renders. Nothing tells it — or you — what actually changed: which boxes moved, which lines were rerouted, whether a label now sits on top of another edge. A teammate who connected something to `notify` a minute ago can be silently overwritten, and "undo" means pasting back old text. Layout is recomputed from scratch, so a one-line change can reshuffle the whole picture.

ChiselKit Diagram plans to treat the diagram as a **semantic graph** instead of a picture. Nodes and edges get stable IDs, so "the rejected branch" is one edge that can be split in place, keeping its ID and condition on the first leg. The agent previews exactly what will move, commits once, gets an exact diff back, and can undo without deleting a teammate's newer work. SVG and Canvas show the same deterministically routed scene, and Mermaid is an exchange format rather than the document of record. If the layout can't be made collision-free, the plan is to refuse the edit with the affected IDs instead of shipping a known overlap. Flowcharts and service dependency diagrams come first.

This is a plan. The [gameplan](docs/gameplan.md) describes the intended document and edit contract; none of it is implemented.

## What M0 found

M0 asked whether a deterministic engine like this is feasible, and which layout foundation to build on. It measured TypeScript [Dagre](https://github.com/dagrejs/dagre) against two Rust ports compiled to WASM on twelve invented fixtures, then added scale and routing follow-ups. All runs were local, on one Apple M4 mini.

**Placement: Dugong is far faster than TS Dagre, and bigger.** Dugong 0.12.4 (MIT OR Apache-2.0, from the [Merman](https://github.com/Latias94/merman) project) is the provisional choice for node placement, pinned behind an original adapter:

| Placement only (no routing) | TS Dagre 3.1.5 | Dugong 0.12.4 WASM |
|---|---:|---:|
| 50 nodes / 80 edges, warm p95 | 7.53 ms | 0.59 ms |
| 100 nodes / 180 edges, warm p95 | 23.16 ms | 1.32 ms |
| 1,000 nodes / 1,800 edges, warm | 2,380 and 2,813 ms (two samples) | 53.3 ms median |
| Module size, gzip | 17,371 B | 222,791 B |

TypeScript Dagre remains the simpler, much smaller alternative, and both met the provisional 100 ms placement budget on the original corpus. Dugong's advantage matters when layout runs repeatedly during preview and validation, or on dense graphs. These are placement numbers on one machine, not routing speed, readability or a hosted capacity limit.

The proposed direction is a TypeScript host with one Rust/WASM domain core holding graph edits, the Mermaid adapter and future routing, plus an original, narrow Mermaid subset adapter (`flowchart`/`graph`, four directions, three shapes, labeled edges, one group level). The lean Merman parser is not adopted while its Unicode and HTML-entity data obligations are unresolved. See the [M0 report](docs/m0-report.md) and [scale addendum](docs/m0-scale.md).

**The hard parts are still open:**

- **Collision-free routing is unsolved.** No placement candidate produced collision-free geometry, and all missed the per-case crossing limits on both dense meshes. A bounded orthogonal router probe (TypeScript, experimental) passed geometry checks on 26 of 30 fixtures, but passed both gates before *and* after an edit on only 19 of 30. Long labels and dense meshes still fail, and graphs of 250+ nodes hit the work cap. See [routing](docs/m0-routing.md).
- **Small edits move too much.** Splitting one edge moved 343 of 388 unrelated boxes across the routing corpus, and all 98 unrelated nodes in the largest M0 case. Placement stability after an edit is a separate problem still to solve.
- **Hosted capacity is not measured.** A local `workerd` private-RPC and SQLite Durable Object harness is prepared but has not been run. No isolate memory, CPU or concurrency limit has been established, and none of the numbers above is a service guarantee.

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
| [`docs/gameplan.md`](docs/gameplan.md) | v1 gameplan: foundation, document and edit contract, layout verification, hosting boundary, milestones |
| [`docs/m0-report.md`](docs/m0-report.md) | M0 placement, parsing and replay results with the foundation recommendation |
| [`docs/m0-scale.md`](docs/m0-scale.md) | Scale sweep (250–2,500 nodes) and exact module sizes |
| [`docs/m0-routing.md`](docs/m0-routing.md) | Routing probe results and what Cloudflare documents about capacity |
| [`docs/m0-license-review.md`](docs/m0-license-review.md) | Dependency and attribution review of every candidate |
| [`research/m0/`](research/m0/README.md) | Harness scripts, frozen fixtures and checksums, lockfiles, scene checker, raw results, logs and rerun instructions |
| [`research/m0/third-party/`](research/m0/third-party/INDEX.md) | License and notice texts collected from the evaluated upstream packages |

The research harness pins its dependencies in `Cargo.lock` and `package-lock.json`. Mermaid, jsdom and elkjs appear there only as test-only oracles that ran in separate local processes; none of their code is included here, and elkjs must never be linked into or shipped with ChiselKit code. No compiled binaries, WASM modules, fonts or customer data are included. All fixtures are invented or synthetic.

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
