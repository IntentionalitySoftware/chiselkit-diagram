# M0 addendum · scale and bytes

**Dugong’s placement module is 641,777 bytes raw and 222,791 gzip (627 / 218 KiB).** Reusing that exact WASM file, 1,000 nodes / 1,800 edges took a median **53.3 ms** including the TS boundary. The 2,500-node tree took only 14.7 ms. Shape matters more than a node count alone. These are placement timings, not a rendering, routing or hosted limit.

### What was measured

Numbers are **warm median milliseconds / peak Node process RSS in MiB**. Five timed calls after one discarded first call per cell, except †. Same frozen M0 adapters and dimensions, separate serial processes on the M4 mini, Node 24.24.0. No builds or browser runs.

| Synthetic dependency graph | Nodes / edges | TS Dagre | Dugong WASM | mermaid-dagre WASM |
|---|---:|---:|---:|---:|
| Service tiers | 250 / 450 | 146.9 / 240 | 6.2 / 98 | 69.7 / 113 |
| Service tiers | 500 / 900 | 572.5 / 265 | 17.2 / 101 | 251.4 / 124 |
| Service tiers | 1,000 / 1,800 | 2,596.2† / 289 | 53.3 / 112 | 1,074.7 / 145 |
| Cross-service events and retries | 500 / 980 | 918.7 / 345 | 29.0 / 107 | 488.9 / 152 |
| Package fan-out tree | 2,500 / 2,499 | 227.0 / 349 | 14.7 / 123 | 342.0 / 171 |

† **First and only stop:** Dagre on the 1,000-node mesh finished the first call (2,386 ms) and two timed calls (2,380 and 2,813 ms), then the 10 CPU-second **process** cap stopped the fourth call at 9.8 s wall time. It did not fail to place that graph. No measured maximum, p95 or production capacity claim. All 87 completed calls returned finite box and path geometry; 1/64 px scene hashes repeated exactly within each engine/case. No quality or cross-host rerun on these sizes.

Ten tiers of 25, 50 or 100 services each have a same-lane and rotated shared dependency to the next tier (1.8 edges/node). The tangled variant permutes peers, skips three tiers on 70 async links and adds 10 reverse retries (1.96 edges/node). The tree has up to four children per package. Every tenth ordinary edge is labeled; 45 / 90 / 180 / 170 / 250 labels respectively. Single connected graphs, no groups. The two 500-node cases returned 2,700 vs 5,156 route points, explaining some of the extra work.

Time includes construction, layout and scene output; WASM also includes JSON encode, copy both ways, decode and release. Excludes module startup and validation. Each process had 320 MiB V8 old-space and 128 MiB WASM linear-memory ceilings, 512 MiB sampled RSS watchdog and 12 s wall / 10 s CPU budget. RSS is the higher of Node’s high-water mark and external sampling, including the runtime. Retained WASM memory at 1,000 nodes: Dugong 7.1 MiB, challenger 31.5 MiB; at 2,500: 11.8 / 52.3 MiB. **None is a 128 MB workerd isolate test.** Original workerd results cover only the original corpus.

### Exact size boundary

Re-read the saved files, verified SHA-256 against M0 and recomputed gzip using Node zlib defaults. Dagre 3.1.5 **50,386 / 17,371** bytes includes its minified ESM adapter and Graphlib. Dugong 0.12.4 **641,777 / 222,791** and mermaid-dagre 0.1.5 **558,389 / 172,756** are separate stripped release WASM modules including graph library, Rust JSON adapter, allocator and exports. Excludes the TS caller/import shim, Brain, editing, router, renderer, data, fonts, oracles and distribution notices. Lean Merman parser **1,128,601 / 403,570** bytes is a separate unselected module, not part of Dugong. No combined product binary measured.

### What upstream actually exercises

- [Dugong full layout](https://github.com/Latias94/merman/blob/9e9639507f18958b6155eea9548a4b1d66b41148/crates/dugong/benches/dugong/layout.rs#L7-L130): 5–160 layers × 10 nodes, max **1,600 / 2,226**, 14 links per layer transition. Graph build excluded. Width 4,096 and 6,400 parallel links are component benchmarks, not end-to-end. [Controlled tests](https://github.com/Latias94/merman/blob/9e9639507f18958b6155eea9548a4b1d66b41148/crates/dugong/tests/layout_test.rs#L420-L507) include a 250-node chain and a 240-node star in ten groups.
- [TS Dagre large benchmark](https://github.com/dagrejs/dagre/blob/5217ed5eebcafd859dea05c9061e86315f2af41f/src/bench.ts#L57-L183): **675 / 795–845**, 25 batches of 27 unit boxes, backbones and branches, inter-batch links plus 50 deduplicated random attempts; not compound groups. Rank and layout benchmarks are separate.
- [mermaid-dagre layout bench](https://github.com/cmwright/mermaid-rs/blob/4fdbc833a9ac6c8f0f437e047fe0b9bd509b4f09/crates/dagre-rust/benches/layout_bench.rs#L108-L138): inspected the three reduced inputs [8/4](https://github.com/cmwright/mermaid-rs/blob/4fdbc833a9ac6c8f0f437e047fe0b9bd509b4f09/tests/test_loop/example2_mermaidjs_dagre_input_reduced.json), [33/24](https://github.com/cmwright/mermaid-rs/blob/4fdbc833a9ac6c8f0f437e047fe0b9bd509b4f09/tests/test_loop/example5_mermaidjs_dagre_input_reduced.json) and [40/32](https://github.com/cmwright/mermaid-rs/blob/4fdbc833a9ac6c8f0f437e047fe0b9bd509b4f09/tests/test_loop/example7_mermaidjs_dagre_input_reduced.json); latter two include 11 group nodes each. These are source counts, not reproduced upstream performance numbers or global maxima.

[`scale-results.json`](../research/m0/scale/scale-results.json) contains all call times, input/output hashes, memory and binary sizes. The scripts live in [`research/m0/scale/`](../research/m0/scale/), next to the M0 `common.ts`. First regenerate the untracked `research/m0/bin/` as described in the [M0 rerun instructions](../research/m0/README.md); then, from `scale/`, verify `node sweep.ts sizes` and run `python3 run.py` on an idle machine. The script skips existing result files. No product changes.
