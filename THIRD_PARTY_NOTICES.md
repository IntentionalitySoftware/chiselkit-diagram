# Third-party notices

The engine in `crates/chiselkit-diagram` is original code. It links the packages below, which are not copied into this repository; anyone distributing a built binary or WebAssembly module must include their notices. Every package is used under its MIT option.

Dugong supplies initial box placement only. It is a modified Rust translation of [Dagre](https://github.com/dagrejs/dagre) 2.0.2, and dugong-graphlib of [Graphlib](https://github.com/dagrejs/graphlib) 2.2.4, both MIT, © 2012–2014 Chris Pettitt. Keep those notices along with Dugong's own.

| Package | Version | Declared license | Full texts |
|---|---|---|---|
| dugong | 0.12.4 | MIT OR Apache-2.0 | [license](research/m0/third-party/dugong@0.12.4/LICENSE-MIT), [notices](research/m0/third-party/dugong@0.12.4/THIRD_PARTY_NOTICES.md), [Dagre](research/m0/third-party/dugong@0.12.4/THIRD_PARTY_LICENSES/dagre/LICENSE) |
| dugong-graphlib | 0.12.4 | MIT OR Apache-2.0 | [license](research/m0/third-party/dugong-graphlib@0.12.4/LICENSE-MIT), [notices](research/m0/third-party/dugong-graphlib@0.12.4/THIRD_PARTY_NOTICES.md), [Graphlib](research/m0/third-party/dugong-graphlib@0.12.4/THIRD_PARTY_LICENSES/graphlib/LICENSE) |
| rustc-hash | 2.1.5 | Apache-2.0 OR MIT | [license](research/m0/third-party/rustc-hash@2.1.5/LICENSE-MIT) |
| hashbrown | 0.17.2 | MIT OR Apache-2.0 | [license](research/m0/third-party/hashbrown@0.17.2/LICENSE-MIT) |
| equivalent | 1.0.3 | Apache-2.0 OR MIT | [license](research/m0/third-party/equivalent@1.0.3/LICENSE-MIT) |
| serde_json | 1.0.157 | MIT OR Apache-2.0 | [license](research/m0/third-party/serde_json@1.0.157/LICENSE-MIT) |
| serde_core | 1.0.230 | MIT OR Apache-2.0 | [license](research/m0/third-party/serde_core@1.0.230/LICENSE-MIT) |
| itoa | 1.0.19 | MIT OR Apache-2.0 | [license](research/m0/third-party/itoa@1.0.19/LICENSE-MIT) |
| memchr | 2.8.4 | Unlicense OR MIT | [license](research/m0/third-party/memchr@2.8.4/LICENSE-MIT) |
| zmij | 1.0.23 | MIT | [license](research/m0/third-party/zmij@1.0.23/LICENSE-MIT) |

These are the exact versions and checksums reviewed in [M0](docs/m0-license-review.md). `Cargo.lock` also names serde, serde_derive, syn, quote, proc-macro2 and unicode-ident; `cargo tree` shows none of them is built.

elkjs (EPL-2.0) is neither linked nor shipped. The checks read reference crossing counts that M0 recorded from it in a separate process.
