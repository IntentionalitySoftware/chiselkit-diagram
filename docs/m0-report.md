# M0 feasibility report

16 Dec 2026 UTC. Placement, parsing and license screening for the [gameplan](gameplan.md). Follow-ups: [scale](m0-scale.md), [routing](m0-routing.md), [license review](m0-license-review.md).

## Outcome

**Recommend a TypeScript host with one Rust domain core, using pinned Dugong 0.12.4 + dugong-graphlib 0.12.4 for placement only.** Keep graph edits, the original narrow Mermaid adapter and future routing together there. No second TS engine, no wholesale Merman fork. The reason is measured headroom, not an assumption that WASM wins: Dugong took 0.59 ms vs TS Dagre’s 7.53 ms at 50/80, 1.32 vs 23.16 ms at 100/180, including JSON copies. It required no WASM imports and kept the polling loop attached. Neither candidate delivers collision-free geometry.

[Six paired examples and edit previews](../research/m0/comparison.html) · [Reproducible evidence](../research/m0/) · [License review](m0-license-review.md) · [Results](../research/m0/summary.json)

**Placement, not routing.** Apple M4/16 GiB, macOS arm64, Node 24.24.0. Warm nearest-rank p95 over 35 samples after 5 discarded per fixture. Cold median of 5 fresh Node processes, module load through first 50/80 placement, excluding Node startup. Native p95 includes Rust JSON I/O but not process startup. Memory column is whole local workerd peak RSS, **not a 128 MB isolate pass**.

| Candidate | 50/80 p95 ms | 100/180 p95 ms | Cold ms | Native 50/80 ms | Raw / gzip bytes | workerd MiB |
|---|---:|---:|---:|---:|---:|---:|
| TS Dagre 3.1.5 | 7.532 | 23.156 | 16.07 | — | 50,386 / 17,371 | 70.4 |
| Dugong WASM | 0.594 | 1.317 | 8.88 | 0.337 | 641,777 / 222,791 | 67.8 |
| mermaid-dagre 0.1.5 WASM | 5.841 | 13.774 | 17.17 | 3.701 | 558,389 / 172,756 | 79.5 |

TS is the credible lower-complexity alternative: both satisfy the provisional 100 ms **placement** budget, and TS skips WASM failure handling, builds in 0.36 s and saves 205 KB gzip. Dugong’s public low-level API is explicitly not separately supported. Its advantage matters if layout runs repeatedly during preview/validation or on dense graphs. It does not prove a faster router. mermaid-dagre gave identical visible geometry to Dugong on 12 originals, but required an entropy shim for WASM and has weaker upstream notice coverage.

**Replay and resources.** All candidates reproduced 12/12 normalized scenes across repeated calls, reversed property order in fresh processes, Chrome 159, local workerd 1.20261214.1 and Rust native where applicable. TS / Dugong / challenger Node process peaks were 251 / 100 / 111 MiB over the longer timing run; sampled JS heap highs 89.7 / 10.6 / 11.1 MiB. Different heap policies and run lengths matter. workerd retained WASM memory of 1.69 / 4.44 MiB for the two ports. No Brain, concurrent sessions, router, Bun, production limit enforcement or hosted performance measured.

**Quality.** Same dimensions, spacing, labels and orientation; 1/64 px, synthetic font metrics. All 12 placed, no missing labels, box overlaps or label-box/label-label collisions. All four designated simple cases had zero crossings. On ten flat cases the totals were TS 411, each Rust port 409, test-only ELK 375: all under 110% in aggregate, **all failed ELK + 1 individually on both meshes**. At 50/80: 112 / 116 / 116 vs 98; at 100/180: 298 / 292 / 292 vs 277. Unrelated box/label penetrations across the corpus: TS 78/13, each Rust 84/9, ELK 0/0. TS also detached a labeled right-to-left self-loop. Checker controls passed; shape clipping, arrowheads, header and glyph clearance remain unverified.

After splitting one edge, 176/194 unrelated nodes moved in TS and 175/194 in each port (163/161 after median translation removal). The largest fixture dominates: all 98 moved, with adjusted maximum displacement 1,282 px in TS vs 2,793 px in Dugong. **Estimate only:** budget 2–4 engineer-weeks for an initial bounded orthogonal router, label slots, clearance checks and edit-stability work; remeasure before any end-to-end promise. If dense stability is required immediately, narrow scope rather than claim these paths suffice.

**Parsing.** Both the TS subset probe and defaults-off `merman-core/lean-flowchart` matched Mermaid 12.4.1 on direction, shape, IDs, text, groups, endpoints and multiplicity for all 12 canonical inputs; upstream accepted all TS re-exports with the same semantics. Lean also accepted inline chains, `TD` and alternate edge labels that the TS probe rejected. It accepted out-of-scope styles, rejected callbacks/HTML, and the displayed malformed-edge error lacked a line. At 50/80 TS vs lean WASM p95 was 0.063 vs 0.516 ms, gzip 736 vs 403,570 bytes; different grammars and return models. **Do not adopt lean yet:** WHATWG entity-data and Unicode terms need review beyond MIT/Apache. No ELK in lean. The Dugong slice has MIT choices on all ten resolved packages, including the JSON adapter; preserve Merman and translated Dagre/Graphlib notices. Final binary and font clearance still required.

## Status

Scratch-only M0: no product code, service, deployment or M1 work. The owner’s selection is required before proceeding. This report recommends a foundation, not approval to implement it.

## Build cost

One local machine only. Initial serial native/WASM builds in seconds: Dugong 7.36/5.30, challenger 7.40/8.58, lean 11.31/7.78, sharing caches. Narrow rebuilds 0.34–0.59 s each. Native binaries 938,528 / 785,360 / 1,362,160 bytes (not distributed; sizes and SHA-256 in [`binaries.txt`](../research/m0/binaries.txt)).

## Lesson

An aggregate crossing pass concealed both dense failures. Keep per-case gates and edit displacement alongside latency. Archive includes frozen inputs, checksums, exact dependency trees, attribution texts, raw timing/scene data, logs, checker and rerun scripts.
