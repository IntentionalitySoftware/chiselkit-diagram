# ChiselKit Diagram

**Status: research only. There is no engine, library or service in this repository yet.** It holds the approved v1 plan and the M0 feasibility research behind it. M1 (graph editing) has not been started or authorized.

The goal is an editable, agent-native graph rather than a Mermaid renderer: an agent should be able to say "put a review step on the rejected branch", preview exactly what moves, commit once and undo without overwriting a teammate, with SVG and Canvas showing the same deterministically routed scene. Flowcharts and service dependency diagrams come first.

## Recommended direction (from M0)

- **TypeScript host.** The Worker, Durable Object and generated contract stay TypeScript, as across the ChiselKit suite.
- **One Rust/WASM domain core** holding graph edits, the Mermaid adapter and future routing. No second TS engine and no wholesale fork of an upstream renderer.
- **Dugong 0.12.4 + dugong-graphlib 0.12.4 for placement only**, pinned behind our own adapter (MIT OR Apache-2.0, MIT chosen). On the test machine it placed 50 nodes / 80 edges in 0.59 ms warm p95 versus 7.53 ms for TS Dagre, and 1,000 / 1,800 in a 53.3 ms warm median. Its WASM module is 641,777 B raw / 222,791 B gzip versus 50,386 / 17,371 B for TS Dagre. These are placement numbers only.
- **An original, narrow Mermaid subset adapter** (`flowchart`/`graph`, four directions, three shapes, labeled edges, one group level). The lean Merman parser is not adopted while its Unicode and HTML-entity data obligations are unresolved.

## Open problems

- **Routing.** No candidate produces collision-free geometry, and all missed both dense per-case crossing limits. A bounded orthogonal TS router probe passed geometry checks on 26 of 30 fixtures but both gates before and after an edit on only 19 of 30; long labels and dense meshes still fail, and graphs of 250+ nodes hit the work cap.
- **Edit stability.** Splitting one edge moved most unrelated nodes (343 of 388 across the routing corpus, all 98 in the largest M0 case). Placement stability after small edits is unsolved.
- **Hosted capacity is not measured.** A local `workerd` private-RPC and SQLite Durable Object harness is prepared but has not been run. No isolate memory, CPU or concurrency limit has been established, and none of the numbers above is a service guarantee.

## Layout

| Path | Contents |
|---|---|
| [`docs/gameplan.md`](docs/gameplan.md) | v1 gameplan: foundation, document and edit contract, layout verification, hosting boundary, milestones |
| [`docs/m0-report.md`](docs/m0-report.md) | M0 placement, parsing and replay results with the foundation recommendation |
| [`docs/m0-scale.md`](docs/m0-scale.md) | Scale sweep (250–2,500 nodes) and exact module sizes |
| [`docs/m0-routing.md`](docs/m0-routing.md) | Routing probe results and what Cloudflare documents about capacity |
| [`docs/m0-license-review.md`](docs/m0-license-review.md) | Dependency and attribution review of every candidate |
| [`research/m0/`](research/m0/README.md) | Harness scripts, frozen fixtures and checksums, lockfiles, scene checker, raw results, logs and rerun instructions |
| [`research/m0/comparison.html`](research/m0/comparison.html), [`research/m0/routing/routing.html`](research/m0/routing/routing.html) | Self-contained visual comparisons (open locally in a browser) |
| [`research/m0/third-party/`](research/m0/third-party/INDEX.md) | License and notice texts collected from the evaluated upstream packages |

The research harness pins its dependencies in `Cargo.lock` and `package-lock.json`. Mermaid, jsdom and elkjs appear there only as test-only oracles that ran in separate local processes; none of their code is included here, and elkjs must never be linked into or shipped with ChiselKit code. No compiled binaries, WASM modules, fonts or customer data are included. All fixtures are invented or synthetic.

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT) at your option. See [`LICENSE`](LICENSE). Third-party texts under `research/m0/third-party/` and `research/m0/md-LICENSE-*` remain under their own terms.
