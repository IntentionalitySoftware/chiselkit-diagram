# M0 · local feasibility evidence

16 Dec 2026 UTC. Reports: [M0](../../docs/m0-report.md), [scale](../../docs/m0-scale.md), [routing](../../docs/m0-routing.md), [license review](../../docs/m0-license-review.md). Subdirectories: [`routing/`](routing/README.md) (routing follow-up), [`scale/`](scale/) (scale sweep), [`third-party/`](third-party/INDEX.md) (collected upstream license and notice texts). This directory is a measurement harness, not a product or a parallel implementation to maintain. No service, app, credentials, host code or repo checkout is needed. The reference `summary.json` and `comparison.html` were made from the saved outputs. `protocol.md`, `cases.json` and `freeze.sha256` identify the pre-run choices. The two largest cases are intentionally synthetic, not a customer workload. The other ten are small, invented stories. No customer data.

## Reading the data

- `dagre` = TS adapter to @dagrejs/dagre; `du` = Dugong, `md` = mermaid-dagre (not the unrelated dagre_rust crate). `mini` = original TS line parser; `parse` = lean merman-core. The latter two are standalone parser probes, never linked into placement. `elk` = test data only. All boxes are immutable inputs; identical node/edge/group order. No upstream renderers.
- `*-results.json` stores cold measurements and imports, every warm elapsed time (milliseconds), scene, edit, repeat and native timings where applicable. Layout arrays are `[boxes, routes]`; nodes then groups `[cx,cy,w,h]`, edges `[labelX,labelY,[[x,y],…]]` in input order. Ignore label coordinates for empty text: Dugong returns some extra anchors where the others return null. `oracle.json` stores Mermaid sources and normalized oracle/TS/export readings. `variants.json` is the second, non-gating syntax set. `summary.json` compiles the above, `hosts.json` includes per-case and repeat checks (not production service tests). `logs/` holds measured build, native RSS and workerd outputs. `licenses.json` and `trees/` support the companion [license review](../../docs/m0-license-review.md); `third-party/` unpacks the `texts` in `licenses.json` per package and file path.
- `score.ts` can recompute the summary without installing packages or rebuilding. It asserts the controls, presence and dimensions of boxes; counts strict interior penetrations per route/obstacle, overlaps per box pair, shared collinear runs per edge pair, disconnected endpoints per edge (0.04 px contact tolerance), actual changes of heading, Euclidean path length and bounding rectangle including paths/labels. At interior vertices it requires alternating segment rays to count a crossing; endpoints and tangent touches do not count. `ownLabel` is tracked separately. No glyph/arrowhead clearance check, exact diamond intersection, repeated-point self-overlap check or group-title reservation. ELK group diagnostics only; group case `zones` contains cross-boundary links whose individual sections need not be a single continuous path. Do not include groups in the comparative crossing totals.
- The single edit splits the zero-based `split` edge via Review; original condition on leg one. Displacement is Euclidean; subtract componentwise lower median delta for adjusted movement. Excludes old endpoints, counts all nonzero rounded moves. Same-input reruns test no-op geometry, not transaction undo. Reversed object property order keeps arrays in declared traversal order. No random permutations of node arrays.

## Reproduce

Originally run on an Apple M4 mini. Work in a fresh copy of this directory; generated `bin/`, `cargo/`, `npm-cache/`, `node_modules/`, `target/` and the per-target `*-<target>.json` metadata are git-ignored and never committed. On Linux use `sha256sum -c` in place of `shasum -a 256 -c`; `build.sh` calls macOS `memory_pressure` and `/usr/bin/time -l`, and the target triples assume `aarch64-apple-darwin`. Node 24.24.0 runs the TS via type stripping. Only run heavy work with the shared mini slot, never alongside another ChiselKit build. Serialize these steps, check memory and stop on pressure. Do not start local servers. `workerd test` is an exiting test command. The browser script assumes installed Google Chrome at the macOS app path. npm dev dependencies are test-only. Use the preinstalled Rust toolchain with `wasm32-unknown-unknown`.

```sh
shasum -a 256 -c freeze.sha256
node score.ts
export CARGO_HOME="$PWD/cargo" CARGO_BUILD_JOBS=2 npm_config_cache="$PWD/npm-cache"
npm ci --ignore-scripts --no-audit --no-fund
cargo fetch --locked
for f in du md parse; do
  for t in aarch64-apple-darwin wasm32-unknown-unknown; do
    cargo metadata --offline --locked --format-version 1 --features "$f" --filter-platform "$t" > "$f-$t.json"
    cargo tree --offline --locked --features "$f" --target "$t" -e normal,build -f '{p} [{f}]' > "$f-$t.txt"
  done
done
node audit.mjs
sh build.sh
node_modules/.bin/esbuild dagre.ts --bundle --format=esm --minify --outfile=bin/dagre.mjs
node_modules/.bin/esbuild parse.ts --bundle --format=esm --minify --outfile=bin/mini.mjs
node bench.ts all
node oracle.ts
node elk.ts
node extra.ts
node hosts.ts
node score.ts
node page.ts
```

Compare regenerated `summary.json` with the original. `node freeze.ts` regenerates the fixed JSON if needed. `audit.mjs` expects the two included upstream license files, originally fetched from https://raw.githubusercontent.com/cmwright/mermaid-rs/4fdbc833a9ac6c8f0f437e047fe0b9bd509b4f09/ with names LICENSE-MIT and LICENSE-APACHE, stored with an `md-` prefix. `page.ts` writes the page with a stylesheet marker that a local inlining helper (not part of this repository) replaced. For a standalone HTML rebuild, reuse the style before `.grid{display:grid;grid-template-columns:repeat(3,minmax(0,1fr))` in the saved HTML in place of the page marker. The render itself has no external dependencies.

## Measurement limits

- One machine, one fixed sequence per candidate. Warm Node p95: nearest rank of last 35 of 40 calls per case. Initial call on mesh50 and one reference per fixture; equality checks outside the timer can affect GC state. Native times include Rust parse of JSON bytes, construction, layout and JSON output, exclude stdio. Five fresh native child launch→reply+exit timings are separate. Node cold medians: module file read/compile/instantiate or dynamic JS import through first mesh50 return; excludes starting Node, includes lazy execution, uses normal filesystem caching. No optimizer pass. Browser and local workerd verified parity, not timing equivalence. For mermaid-dagre a test-only import shim feeds the `getRandomValues` request from a deterministic 32-bit LCG seeded 118 and rejects other live imports. Native ahash uses its defaults. No claim this is an approved production WASM ABI.
- TS runs on objects; Rust WASM includes JSON stringify, UTF-8 encode, allocate/copy, parse, placement, serialize, decode, free and JS parse. Same output contract, not identical bytes or a tuned binary protocol. No-op/host parity checks compare JSON of normalized 1/64 px geometry; parser checks compare deterministic model output. Parser timings are not head-to-head grammar throughput: lean returns much richer metadata. The guard tests cover acceptance, not all source spans, sanitizer behavior or parse recovery.
- `workerd` uses one isolated process per candidate, embedded corpus and expected answers, a full pass + ten mesh50 repeats. macOS `/usr/bin/time -l` gives process-wide peak RSS in bytes, **not** enforced 128 MB isolate heap; `WebAssembly.Memory` reports retained pages, not JavaScript memory. Node reports process peak RSS in KiB, samples of heap after cases and separate WASM pages. Different run lengths and collection thresholds matter. Native RSS uses a fresh process, two calls per case. Do not add independent process peaks or interpret as production limits.
- First serial Rust build timings share cached dependency artifacts in order du, md, parse; compilation only, not downloads. A harness-only initial allocation defect (`vec![0;n]` inferred wider than bytes) caused first WASM smoke-test traps at free. Corrected to explicit `u8`, rebuilt each and reran the whole matrix. All scores use corrected binaries. `logs/first/` records initial build costs, `logs/` the narrow rebuild. This was not an upstream failure. JS esbuild timings include launching the CLI, not typechecking. Native and WASM binary lengths and SHA-256 are in `binaries.txt`; no binaries shipped.
