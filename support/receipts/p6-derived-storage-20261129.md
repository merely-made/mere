# P6 derived-facts storage benchmark

2026-11-29. [Engine split D143 F-M4](../../design_docs/mere_docs/implementation_strategy/2026-11-07_engine_split_plan.md) compares two layouts before either ships. The [benchmark](../../crates/graph/engine/examples/p6_derived_storage/main.rs) is an example in the engine crate.

```powershell
cargo run --release --target-dir target -p mere --features query --example p6_derived_storage
cargo run --release --target-dir target -p mere --features query --example p6_derived_storage -- --check
```

## Workload

Both layouts use the production `quadstore::QuadIndex` and the same dictionary and `spareval` adapter. The separate layout has an asserted index and a derived index selected by rule digest and journal cursor. It merge-walks the matching ranges by their common order and yields an overlapping quad once. The one-index candidate has a single row per quad with asserted, withdrawn and derived membership. The benchmark stores the flags in the fixture's unused asserter slot with the existing row stride. A production one-index design needs separate visibility for asserted reads and exports and must preserve asserter and statement metadata.

The 100,000-node synthetic ring has three asserted links, four named-graph metadata quads and one withdrawn quad per node. Two source predicates independently entail the same link from their held rows. Each materialization has 50% asserted overlap among its derived quads. The timed two-hop query is `SELECT ?start ?end WHERE { ?start <urn:p6:link> ?middle . ?middle <urn:p6:link> ?end . }` over the default graph. It prepares the evaluator and consumes all bindings for a pre-parsed query. The full scan reads all live graphs and consumes every quad into a row count and checksum. Both run on already-built indexes. Each measurement alternates layout order for 11 pairs after two warm-up pairs.

## Correctness

Each large fixture checks the entire live set, treating a duplicate as a failure, and each timed result checks the expected row count or scan checksum. The hop cardinality comes from a separate sum of incoming degree times outgoing degree at each middle node. A five-cursor fixture covers all 16 bound-position masks, graph enumeration, identical triples in different graphs, asserted and history visibility, and rejection of a wrong rule digest or cursor. Withdrawing one independent support keeps a fact live. Withdrawing its last support removes it, while an unrelated inference remains. Withdrawing an assertion for a still-derived fact removes it from asserted reads while retaining it in the union. The same checks reject unfiltered concatenation, deletion of a still-supported result, retention of an orphan, and leakage of derived rows into the asserted view.

A separate SPARQL control appends an IRI introduced by a rule to the shared dictionary, verifies that asserted term IDs stay stable and checks the exact joined result in both layouts. The production seam for this is an engine-owned dictionary at a pinned cursor that can append derived terms before the evaluator receives a read. Today `IndexedDataset::from_quads` interns independently, so it would need an internal builder using that shared ID space. An independently encoded layer would require remapping before building its sorted ranges. The comparison uses the shared-ID path. Remap latency, incremental refresh and SHACL's validator overhead are outside the timed scope.

## Index capacity and result counts

| Derived quads | Asserted / derived overlap | Live union quads | Two-hop bindings | One-index bytes | Two-index bytes |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1,000 | 500 | 701,834 | 903,000 | 38,488,288 | 38,512,520 |
| 100,000 | 50,000 | 883,334 | 1,250,000 | 47,200,288 | 49,600,520 |

Capacity is `QuadIndex::memory_bytes` for the built indexes. The common dictionary, source-support storage and temporary construction allocations have separate lifetimes. Rebuilding the compact fixture at each cursor exercises support withdrawal semantics.

## Matched reads

Times are wall-clock medians with the minimum and maximum in brackets, in milliseconds. The ratio is the median of the paired two-index time divided by the one-index time.

| Derived quads | Read | One index | Separate indexes | Paired ratio | Pairs won by one index |
| ---: | --- | ---: | ---: | ---: | ---: |
| 1,000 | Two-hop SPARQL | 1,258.794 [1,004.681, 2,138.931] | 1,362.221 [962.094, 2,867.806] | 1.189× | 6/11 |
| 1,000 | Full scan | 27.922 [16.468, 39.217] | 35.614 [21.975, 60.536] | 1.582× | 9/11 |
| 100,000 | Two-hop SPARQL | 1,192.366 [1,029.205, 2,977.467] | 1,629.223 [1,267.818, 6,492.257] | 1.209× | 9/11 |
| 100,000 | Full scan | 14.409 [11.256, 25.740] | 17.067 [15.378, 21.559] | 1.191× | 9/11 |

These figures came from the Cargo-built example. `cargo build --offline --locked --release --target-dir target -p mere --features query --example p6_derived_storage --jobs 2` passed with Rust and Cargo 1.100.0, published Eidetic `955c1344`, published Dramatis `0b74e7da` and Oxigraph `ba9a2ae3`. The Windows 11 x64 host has a Ryzen 9 7940HS, 16 logical CPUs and 32 GiB of RAM. Host samples throughout the run measured 100% aggregate CPU use and 12–36 active `rustc` or `link` processes. The timings describe this loaded host, and the overlapping two-hop ranges limit claims about that query. The live scan checksums were `5791870539529465042` and `5788794539655164565`.

A repeat using the final source compiled directly with `rustc -C opt-level=3` and Cargo-built release libraries also favored one index. That run had 90–100% aggregate CPU use with two or three active compiler or linker processes. The paired ratio was 1.077× and 1.134× for the two-hop query (one index faster in 9/11 and 8/11 pairs) and 1.363× and 1.376× for the scan (one index faster in all 11 pairs at each density). Scan medians were 10.022 and 12.671 ms for one index and 14.214 and 17.160 ms for two. The earlier pilot showed the same median ordering. Both direct runs used Eidetic `4f3fc7f8`, whose `quadstore` subtree `a94639f71763f56234819f8f0ffd53ebf3e065de` is identical at `955c1344`, and Oxigraph `ba9a2ae3`.

### Rerun with the accepted lock

The normal locked Cargo release example passed `--check` and both 100,000-node cases on the same lock that passed the dependency-bans gate below. The lock also selected blake3 1.8.8 and `thiserror` 2.0.21 for the Oxigraph crates. The binary SHA-256 was `3c994c36c0a688570b1056352a927ea1d1a3edad0cc77437c9a805b2fb7030be`. Host samples during the matched run showed 61–100% aggregate CPU use and zero to three active compiler or linker processes.

| Derived quads | Read | One index | Separate indexes | Paired ratio | Pairs won by one index |
| ---: | --- | ---: | ---: | ---: | ---: |
| 1,000 | Two-hop SPARQL | 874.958 [756.192, 1,094.219] | 867.210 [796.027, 1,075.444] | 1.053× | 6/11 |
| 1,000 | Full scan | 10.191 [9.407, 18.033] | 13.302 [12.642, 21.209] | 1.342× | 11/11 |
| 100,000 | Two-hop SPARQL | 1,043.184 [932.564, 1,094.510] | 1,180.076 [1,025.513, 1,386.259] | 1.148× | 11/11 |
| 100,000 | Full scan | 10.383 [7.679, 12.173] | 15.174 [11.259, 16.933] | 1.463× | 11/11 |

The sparse two-hop query was effectively tied. The one-index arm was faster in all measured pairs for the dense query and both full scans. Row counts and scan checksums matched the earlier run.

## Decision

The most consistent one-index gain is a full scan about 3–8 ms shorter under the sampled conditions. Index capacity savings rise from about 24 KB in the sparse case to 2.4 MB in the dense case. The benchmark recommendation was to use separate indexes with shared IDs while full union scans were infrequent, given the asserted-view changes one index requires. Mark chose “Use one index with asserted and derived markers” (engine split D275). The production implementation needs to carry that choice through the indexed views, exports and support withdrawal. Construction and incremental maintenance remain unmeasured.

## Build and repository checks

The original ignored lock used the exact Eidetic revision recorded in the resolved note for `27492c76d`. That revision's pack parser rejected the published engine's `[vocabulary.label-defaults]` even when building the existing `inspect` example. Refreshing Eidetic and Dramatis to their published revisions passed the normal locked example build and resolved a mixed-revision lock that had combined the old `sporran` dependency list with its newer manifest. Both cargo-deny 0.20.2 and 0.22.2 reproduced that metadata panic before the source rows were aligned.

The configured `cargo deny check bans` then reached dependency evaluation and exited 2 on duplicate `constant_time_eq`, `thiserror` and `thiserror-impl`. The same command exited 2 on the same three groups with the exact published `27492c76d` engine manifest and refreshed lock. The candidate manifest adds one Cargo example target.

Replaying the full resolved note from `5f6a522d3` passed the configured gate. Cargo normalized the comments while retaining all 665 package records and their dependencies. A precise Dramatis update then rebound compatible registry edges and failed the gate. Preserving the passing note's edges and changing just its six Dramatis source entries to published `0b74e7da` passed `cargo metadata --offline --locked --all-features` and the configured bans gate. Both commands left the candidate lock at SHA-256 `c6959cdffff4bf2b0cbbe449ac0cab79bcc34a91826ab2435e30e813f5cbdefc`.

Mere's configured pre-commit checks passed on that lock, including the line ceiling, the generated decision index, workspace Clippy, query-enabled Mere Clippy and dependency bans. The landing lock contains the same 665 package records and selected dependencies. Its SHA-256 is `c0a17bc2ac5b83087b61abda07a7e9ac60d9d427a8fa34f3b0b2959779ff1006` after extracting the Cargo payload from the Git note wrapper. Locked all-feature metadata passed without rewriting it.
