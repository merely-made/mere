# The indexed dataset: the engine's query store (design brief)

**Date**: 2026-11-09
**Status**: design brief from a Mark session; D1 to D5 ruled the same day. Mark ruled "Let's measure, and do the indexed dataset after" (2026-11-09); §1 is the measurement, §2 to §5 the design as ruled, §6 the forks as they were asked, Decisions the answers. Implemented under the quad index plan: P1 and P2 landed 2026-11-10; the P2 table is in §1. The quadratic property append that the measurement also found is a separate session (Mark, 2026-11-09, "Separate session"), not this brief.
**Related**: the [engine split plan](../implementation_strategy/2026-11-07_engine_split_plan.md) (The engine's stages, Model and Query rows; Constraints, "Measure before the join moves"; P5, "Oxigraph's component crates stay upstream behind the engine's dataset and loader interfaces"), the [conformance ledger](../testing/2026-11-09_conformance_ledger.md) (SPARQL rows; the adapter layer "not scorable"), the [link model](2026-10-15_link_model.md) (what an assertion retains), the [statement kernel brief](2026-06-19_statement_kernel_brief.md) (the kernel as a statement store), the [linked-data platform lessons brief](../research/2026-11-06_linked_data_platform_lessons_brief.md) (the pack model that names predicates), doctrine Stack 1, Stack 3 and Stack 6.

## 1. The measurement

Instrument: `crates/graph/graph-kernel/examples/adapter_scale.rs` (package `mere-kernel`, features `query,fixtures`, since engine split P5 L3, because it builds a kernel graph; `crates/graph/engine` in P5 L2 and `crates/graph/linked-data` before; release only, behind the `query` feature; landed on main 2026-11-09). It builds a chain graph of N nodes, each with one semantic statement to the next node and one literal property, which projects to 8 quads per node, and times four queries through today's adapter (`linked_data::query::sparql`) and through the same quads materialized into an `oxrdf::Dataset` and evaluated by the same `spareval`. Row counts agreed in every cell.

| nodes | quads | query | adapter | materialized `oxrdf::Dataset` | ratio |
|---|---|---|---|---|---|
| 1k | 8,000 | bound predicate, count | 26 ms | 0.9 ms | 30× |
| 1k | 8,000 | point lookup, one subject | 26 ms | 0.1 ms | 260× |
| 1k | 8,000 | two-hop join, count | 21.6 s | 2.8 ms | 7,700× |
| 1k | 8,000 | full scan, count | 44 ms | 3.4 ms | 13× |
| 10k | 80,000 | bound predicate, count | 228 ms | 5 ms | 45× |
| 10k | 80,000 | point lookup, one subject | 222 ms | 0.1 ms | 2,000× |
| 10k | 80,000 | two-hop join, count | not run (projected 40 min) | | |
| 10k | 80,000 | full scan, count | 434 ms | 40 ms | 11× |

Materializing the dataset cost 94 ms at 1k and 827 ms at 10k.

The cause is in `crates/graph/linked-data/src/query/dataset.rs`. `GraphDataset` implements `spareval::QueryableDataset` with `InternalTerm = Term` and an `internal_quads_for_pattern` that re-runs `dataset_quad_iter(graph)` over the whole graph for every pattern evaluation, cloning terms and deduplicating through a `HashSet`. A point lookup therefore costs the same as a predicate scan, and a join pays that scan once per binding: 1,000 bindings × 26 ms is the 21.6 s. The history entry point, `sparql_with_history`, already materializes an `oxrdf::Dataset` and so already runs at the right-hand column's speed; only the live path is slow.

The 100k scale was not reached because building the graph is itself quadratic. Per phase at 500 / 1k / 2k nodes: `add_node` 1 / 2 / 3 ms, `assert_semantic_statement` 3 / 8 / 14 ms, `append_node_properties` 150 / 920 / 3,236 ms, and 257 s at 10k. `literal_handle_available` (`crates/graph/graph-kernel/src/graph/resource_properties.rs`) walks every held literal and every semantic statement per append to check a statement id is unused, deserializing each resource's properties facet as it goes. That went to its own session and landed on Mere main on 2026-11-10 (`handle_index.rs`, a derived statement-handle index; `append_node_properties` 7 / 16 / 36 / 101 ms at 1k / 2k / 4k / 10k); the 100k row is below.

### 2026-11-10: the indexed dataset (quad index plan P2)

Same instrument, release, 1k and 10k only (100k waits on the kernel session). The borrowed adapter is deleted, so its column is gone. Columns: `sparql()`, which now builds an `IndexedDataset::for_graph` on every call; a held `IndexedDataset` built once and read with `sparql_on`; the same quads materialized into an `oxrdf::Dataset`, kept for parity. Row counts agreed in every cell across all three.

| nodes | quads | query | `sparql()` per call | held `IndexedDataset` | materialized `oxrdf::Dataset` |
|---|---|---|---|---|---|
| 1k | 8,000 | bound predicate, count | 35.8 ms | 0.26 ms | 3.8 ms |
| 1k | 8,000 | point lookup, one subject | 34.2 ms | 0.09 ms | 0.05 ms |
| 1k | 8,000 | two-hop join, count | 36.1 ms | 1.3 ms | 3.7 ms |
| 1k | 8,000 | full scan, count | 42.8 ms | 1.6 ms | 3.8 ms |
| 10k | 80,000 | bound predicate, count | 358 ms | 1.4 ms | 4.7 ms |
| 10k | 80,000 | point lookup, one subject | 359 ms | 0.09 ms | 0.05 ms |
| 10k | 80,000 | two-hop join, count | 370 ms | 9.6 ms | 30.6 ms |
| 10k | 80,000 | full scan, count | 411 ms | 7.6 ms | 38.2 ms |

Index build (`for_graph`: projection walk, interning, six orderings) 38 ms at 1k and 329 ms at 10k, against materialization's 85 ms and 923 ms in the same run. `memory_bytes()` (the quad index, not the dictionary's terms) 384,168 bytes at 1k and 3,840,168 at 10k. Against §4 at 10k: point lookup 0.09 ms (target under 1 ms), two-hop join 9.6 ms (under 50 ms), bound predicate 1.4 ms and full scan 7.6 ms (within 2× of 5 ms and 40 ms), build 329 ms (within 2× of 827 ms), index 3.8 MB (under 10 MB). All met. A `sparql()` call costs about one index build. A host that queries per frame holds the dataset and rebuilds on `is_current` (plan D3). Graph build in this run: 2.6 s at 1k and 266 s at 10k, nearly all `append_node_properties`, as above.


### 2026-11-10: 100k nodes, with the kernel's statement-id index landed

Same instrument and columns as above, release, one run of `adapter_scale 100000` (800,000 quads). Row counts agreed in every cell.

| nodes | quads | query | `sparql()` per call | held `IndexedDataset` | materialized `oxrdf::Dataset` |
|---|---|---|---|---|---|
| 100k | 800,000 | bound predicate, count | 2.92 s | 8.9 ms | 54 ms |
| 100k | 800,000 | point lookup, one subject | 3.09 s | 0.19 ms | 0.28 ms |
| 100k | 800,000 | two-hop join, count | 3.48 s | 61 ms | 205 ms |
| 100k | 800,000 | full scan, count | 2.93 s | 66 ms | 362 ms |

Index build 3.03 s; `memory_bytes()` 38,400,168 (48 bytes per quad, the six ordinal orderings plus the base row); materialization 8.64 s. The per-call `sparql()` column is the rebuild, about 3 s, which is why a consumer holds the dataset (plan D3) and why the rebuild-per-revision ruling (D4) says "then measure": at this scale a rebuild on every edit is not interactive, and the refresh numbers of P3 decide incremental maintenance.

Graph build 89.6 s: `add_node` 0.3 s, `append_node_properties` 1.03 s (linear now), `assert_semantic_statement` 88.2 s. The last is the next kernel finding: 7 / 20 / 62 / 376 ms at 1k / 2k / 4k / 10k, faster than linear, its cause unconfirmed when its session opened (Mark, 2026-11-10: "Open a session to fix it now").


### 2026-11-11: 100k again, with the kernel's pair lookup landed

`assert_semantic_statement` no longer scans every resource relation per call (Mere main `42f5a2f4f`; 6.8 / 13.1 / 35.0 / 69.3 ms at 1k / 2k / 4k / 10k, from 7 / 20 / 62 / 376 ms). One run of `adapter_scale 10000 100000`, release.

| nodes | graph build | `add_node` | `assert_semantic_statement` | `append_node_properties` |
|---|---|---|---|---|
| 10k | 0.14 s | 18 ms | 56 ms | 67 ms |
| 100k | 2.02 s | 0.34 s | 0.86 s | 0.82 s |

The 100k graph build was 89.6 s the day before and would have been hours on 2026-11-09. At 100k over the held index: point lookup 0.13 ms, bound predicate 6.7 ms, two-hop join 48 ms, full scan 57 ms; index build 1.93 s, 38.4 MB; materialization 6.47 s. The rebuild is now the same size as building the graph itself, so P3's refresh measurement starts from about 2 s per rebuild at this scale.

### P5 baseline (pre-fold), 2026-11-12

The engine split plan's P5 asks that "load, mutation, projection refresh and frame cost are measured against the P0 baseline". P0 recorded no performance baseline, so this is the baseline: the commit before the fold, Mere `0fad5b831` with the instrument extended (`adapter_scale` now also times per-edit assert and withdraw, the refresh after one edit, and the engine's share of a frame; the engine code is unchanged, and Mere main's next commit, `d12080e63`, is docs only). It is also the measurement the quad index plan's P3 owes. Release build, debug info off, rustc 1.100.0 (2026-11-09), Windows 11, AMD Ryzen 9 7940HS (16 threads), 31 GB. Five runs of `adapter_scale 10000 100000`; each figure is the median of the five runs' medians (a run's own reps: 51 for assert, withdraw and steady frames; 21 rebuilds at 10k, 7 at 100k). The machine was not quiet: two other lanes were building, 25 to 54% of the CPU busy before each run and 2 to 9 cargo or rustc processes after, and the instrument is single-threaded. Read the spread (the receipts hold the per-run figures) before reading a ratio. Raw tables: the engine split plan's receipts, "2026-11-12: P5 baseline, pre-fold".

Load (one run's graph build, `add_node` plus `assert_semantic_statement` plus `append_node_properties`; index build is the first `IndexedDataset::for_graph`):

| nodes | quads | graph build | index build | `memory_bytes()` |
|---|---|---|---|---|
| 10k | 80,000 | 186 ms | 241 ms | 3.84 MB |
| 100k | 800,000 | 2.31 s | 3.29 s (a warm rebuild is 2.6 s, below) | 38.4 MB |

Mutation and refresh, one edit on the built graph (an edit is one new statement on a pair with none, or the withdrawal of one):

| measure | 10k | 100k |
|---|---|---|
| assert, per edit | 0.004 ms | 0.010 ms |
| withdraw, per edit | 0.12 ms | 5.0 ms |
| `is_current`, stale or fresh | under 0.001 ms | under 0.001 ms |
| rebuild of the held index after an assert | 243 ms | 2.61 s |
| rebuild after a withdrawal | 233 ms | 2.66 s |
| edit, then `is_current`, then rebuild (total, after assert) | 243 ms | 2.61 s |

Engine share of a frame, headless (the edit itself is the host's action and is not in it):

| frame | 10k | 100k |
|---|---|---|
| steady: `is_current` plus coverage note plus one held point lookup | 0.011 ms | 0.017 ms |
| steady: `is_current` plus one held two-hop join | 5.8 ms | 72 ms |
| after one edit: `is_current`, rebuild, point lookup | 258 ms | 2.67 s |
| after one edit: `is_current`, rebuild, two-hop join | 262 ms | 2.87 s |

No pass or fail threshold is set (the frame budget stays with P8). What the numbers say: an unchanged frame costs the query and nothing else, because `is_current` is a counter compare; a frame after an edit costs one full rebuild, which at 10k is about 15 times a 60 Hz frame and at 100k about 160 times; and the rebuild is the whole refresh cost, since the edit and the check are microseconds. Withdrawal is the one kernel cost that scales badly (0.12 ms at 10k, 5.0 ms at 100k: 40 times for 10 times the nodes), found here and not chased in this lane; the quiet rerun below has the fix. The two-hop join at 100k, 72 ms steady, is over a frame by itself (46 ms on the quiet machine, still over).

### P5 baseline, quiet rerun, 2026-11-12

The same five runs of `adapter_scale 10000 100000` on a quiet machine, twice: the baseline commit, Mere `0f641d525`, and the withdraw fix, `cf674aded` (withdraw finds a statement's owners through the handle index instead of scanning every edge). Host: ThinkPad L14 Gen 1, Fedora, AMD Ryzen 3 PRO 4450U (8 threads), rustc 1.100.0, release, debug info off, nothing else running (load average 1.0 to 1.5 before each run, the instrument's own thread). Each figure is the median of five run medians; most rows' five medians are within 4% of each other; the widest are the steady scans and joins (up to 16%) and the rows under 0.1 ms, where the log's two-decimal rounding dominates. This is the slower CPU, so read it beside itself, not against the Windows table. Raw logs: `Code/testing/engine-split/p5_thinkpad_0f641d525.log` and `p5_thinkpad_cf674aded.log`.

| measure | 10k, `0f641d525` | 10k, `cf674aded` | 100k, `0f641d525` | 100k, `cf674aded` |
|---|---|---|---|---|
| graph build | 160 ms | 161 ms | 1.72 s | 1.71 s |
| index build | 202 ms | 204 ms | 2.23 s | 2.24 s |
| assert, per edit | 0.0043 ms | 0.0042 ms | 0.0050 ms | 0.0050 ms |
| withdraw, per edit | 0.36 ms | 0.0013 ms | 4.59 ms | 0.0013 ms |
| `is_current`, stale or fresh | under 0.001 ms | under 0.001 ms | under 0.001 ms | under 0.001 ms |
| refresh after an assert (rebuild) | 213 ms | 213 ms | 2.47 s | 2.48 s |
| refresh after a withdrawal (rebuild) | 213 ms | 214 ms | 2.48 s | 2.50 s |
| frame, steady point lookup | 0.011 ms | 0.011 ms | 0.011 ms | 0.011 ms |
| frame, steady two-hop join | 4.5 ms | 4.4 ms | 46 ms | 46 ms |
| frame after one edit, point lookup | 221 ms | 222 ms | 2.63 s | 2.65 s |
| frame after one edit, two-hop join | 221 ms | 221 ms | 2.55 s | 2.56 s |

What changes with quiet: withdrawal on the baseline grows 13 times for 10 times the nodes (the busy machine showed 40), still a scan; after the fix it is flat at 1.3 µs, below an assert. Every other row moves by less than its spread between the two commits, so the fix touched only withdrawal. The steady two-hop join at 100k is 46 ms, not 72: the busy machine had inflated it. The refresh after one edit is still a full rebuild, 213 ms at 10k and 2.5 s at 100k, which is what the quad index plan's P4 (incremental maintenance, its D9) answers. These are the pre-fold rows the P5 post-fold measurement is compared against.

### P5 post-fold, 2026-11-12

The same five runs on the same quiet ThinkPad at Mere `50fec1537`, after the fold: the model and resource graph in `mere`, the kernel composed over it, the `mere-rdf` shim deleted (engine split P5 L3 to L5). The instrument moved with its code to `crates/graph/graph-kernel/examples/adapter_scale.rs` (package `mere-kernel`, features `query,fixtures`) and measures the same things. Compared against `cf674aded`, the last pre-fold commit, so the withdraw fix is in both columns. Raw log: `Code/testing/engine-split/p5_thinkpad_50fec1537_postfold.log`.

| measure | 10k, pre-fold `cf674aded` | 10k, post-fold `50fec1537` | 100k, pre-fold | 100k, post-fold |
|---|---|---|---|---|
| graph build | 161 ms | 163 ms | 1.71 s | 1.72 s |
| index build | 204 ms | 206 ms | 2.24 s | 2.27 s |
| `memory_bytes()` | 3.84 MB | 3.84 MB | 38.4 MB | 38.4 MB |
| assert, per edit | 0.0042 ms | 0.0042 ms | 0.0050 ms | 0.0051 ms |
| withdraw, per edit | 0.0013 ms | 0.0012 ms | 0.0013 ms | 0.0013 ms |
| `is_current`, stale or fresh | under 0.001 ms | under 0.001 ms | under 0.001 ms | under 0.001 ms |
| refresh after an assert (rebuild) | 213 ms | 216 ms | 2.48 s | 2.50 s |
| refresh after a withdrawal (rebuild) | 214 ms | 216 ms | 2.50 s | 2.49 s |
| frame, steady point lookup | 0.011 ms | 0.011 ms | 0.011 ms | 0.011 ms |
| frame, steady two-hop join | 4.4 ms | 4.4 ms | 46 ms | 45 ms |
| frame after one edit, point lookup | 222 ms | 224 ms | 2.65 s | 2.65 s |
| frame after one edit, two-hop join | 221 ms | 223 ms | 2.56 s | 2.57 s |

The fold costs nothing a person would see. Every row is within 1.5% of its pre-fold value, the index is the same size to the byte, and the edits and the currency check are unchanged. The one consistent shift is about 1% on the index build and the rebuild after an edit, both of which now walk the kernel's surfaces and the engine's resources through the `RdfSource` seam. That is at the edge of the spread and is not chased, because P4 of the quad index plan replaces the rebuild.

### Quad index P4, incremental refresh, 2026-11-12

The same five runs on the same quiet ThinkPad at Mere `f57371773` (chartulary 0.3.1, Eidetic `1371574`), after the quad index plan's P4: `IndexedDataset::refresh` re-projects only the sources an edit touched and applies the difference to the index; a rebuild stays as the fallback. `adapter_scale` gains the incremental rows, and the rebuild rows are now the fallback's cost. Load average 1.0 to 1.7 before each run; every row's five medians within 4%. Raw log: `Code/testing/engine-split/qip4_thinkpad_f57371773.log`. The development machine's numbers for the same rows are in the quad index plan's P4 progress lines (after an assert 0.47 ms at 100k).

| measure | 10k, P5 post-fold `50fec1537` | 10k, P4 `f57371773` | 100k, P5 post-fold | 100k, P4 |
|---|---|---|---|---|
| index build | 206 ms | 223 ms | 2.27 s | 2.49 s |
| per-source record (`refresh_bytes`) | none | 3.00 MB | none | 27.2 MB |
| refresh after an assert | 216 ms (rebuild) | 0.078 ms | 2.50 s (rebuild) | 1.71 ms |
| refresh after a withdrawal | 216 ms (rebuild) | 0.075 ms | 2.49 s (rebuild) | 1.44 ms |
| refresh after a title edit | rebuild | 0.017 ms | rebuild | 0.60 ms |
| refresh after a re-tag | rebuild | 0.23 ms | rebuild | 1.57 ms |
| refresh after a URL edit (no rows moved) | rebuild | 0.008 ms | rebuild | 0.010 ms |
| fallback rebuild after an assert | 216 ms | 234 ms | 2.50 s | 2.65 s |
| frame after one edit with a rebuild, two-hop join | 223 ms | 254 ms | 2.57 s | 2.92 s |

An edit that a person waits on now costs microseconds to under 2 ms instead of a quarter to two and a half seconds: about 1,500 times less at 100k on this machine. It grows faster than the node count (22 times for 10 times the nodes after an assert), because each insert shifts six ordinal arrays of about 3 MB, which runs into this machine's memory bandwidth. The faster development machine stays under 1 ms, and quad index D10 records both. The bookkeeping costs 27.2 MB beside the 38.4 MB index (+71%) and slows the fallback rebuild by 7 to 14%, both accepted in D10.

### 2026-12-23: millions of statements (standards and scale plan, L1 to L4)

Instrument: `crates/graph/engine/examples/scale.rs`, release: `cargo run --release -p mere --features query --example scale -- 1 5`. It makes N-Quads up (people who know each other, documents with authors, years, venues, long titles and references, one group in ten in one of 200 named graphs, one document in ten with a statement about a statement), loads the text and asks the queries. The answers agree in every row. The path's "before" is the old index with the new terms, because the first program asked about another document.

Before: the index of 2026-11-12, one table and six lists of row numbers, terms in a `Dictionary`, a reader that collects every quad. After: rows packed in blocks, terms packed, and `mere::load`. Machine: Y-PC, a laptop of 2014 with two cores (i7-4510U), Linux, rustc 1.100.0, nothing else running.

| | 1 million before | after | 5 million before | after |
|---|---|---|---|---|
| load | 2.84 s | 0.92 s | 17.58 s | 5.37 s |
| the loaded dataset | 157 MB | 38 MB | 713 MB | 191 MB |
| of it, the index | 48 MB | 16 MB | 240 MB | 80 MB |
| most while loading, without the text | 382 MB | 58 MB | 2,993 MB | 287 MB |
| longest wait to stop a load | can't be stopped | 2.6 ms | can't be stopped | 8.2 ms |
| copy the index | 4.8 ms | 0.01 ms | 109 ms | 0.06 ms |
| first 100 rows of everything | 0.05 ms | 0.06 ms | 0.05 ms | 0.07 ms |
| count everything | 91 ms | 88 ms | 457 ms | 458 ms |
| count the different authors | 17.6 ms | 12.1 ms | 97.8 ms | 63.2 ms |
| one thing | 0.02 ms | 0.02 ms | 0.02 ms | 0.02 ms |
| two hops, count | 111 ms | 95 ms | 591 ms | 494 ms |
| join from the rarest pattern, count | 133 ms | 105 ms | 800 ms | 591 ms |
| path of any length, count | 0.44 ms | 0.39 ms | 0.25 ms | 0.10 ms |
| group, count and average | 93 ms | 75 ms | 507 ms | 396 ms |
| filter on a number, count | 17.1 ms | 14.4 ms | 86.4 ms | 73.5 ms |
| filter on a text, count | 26.8 ms | 16.1 ms | 136 ms | 83 ms |
| sort, first 100 | 128 ms | 69 ms | 865 ms | 440 ms |
| count by graph | 27.7 ms | 15.6 ms | 137 ms | 78 ms |
| longest wait to stop a join | 53 ms | 28 ms | 288 ms | 133 ms |
| longest wait to stop a sort | 1.58 s | 1.44 s | 9.94 s | 8.75 s |
| longest wait to stop a group | 304 ms | 272 ms | 1.01 s | 1.44 s |

What was still slow after L4 is the evaluator's part: a join that starts from the wrong side (L5, below), a sort and a group that can't be stopped, and about 90 ns for every row that passes through (L6).

Single edits, at 800,000 rows (100,000 statements with their seven rows each), before and after, `quads_apply` in Eidetic, same machine: adding a statement 1.37 ms and 0.13 ms; withdrawing one 0.005 ms and 0.09 ms; 112,500 quads of one predicate 1.70 ms and 1.22 ms. At 10 million rows the new index adds a statement in 0.18 ms. Eidetic's `2026-11-09_chartulary_g3_quads.md` has the whole table.

### 2026-12-23: joins planned from counts, and ten million statements (standards and scale plan, L5)

Same instrument, same laptop. The dataset now tells the planner how many quads a pattern has. At 1 and 5 million the join from the rarest pattern takes 0.2 and 0.5 ms (105 and 595 before) and stops within 0.03 ms (27 and 135 before). The filter on a number takes 12.4 and 64.8 ms (14.6 and 74.8). The first 100 rows of everything take 0.02 ms longer, which is the planning. The other rows are within 8 % of the table above.

30 more queries, over 1 million made-up statements and 2 million of dblp, were each timed with the chosen plan and with about 26 others that random counts lead to. The chosen plan took 1.03 to 1.07 times as long as the best one in the median, and 4.75 times at worst (1.7 ms).

Ten million statements, on the ThinkPad (T-PC, Ryzen 3 PRO 4450U, four cores, 15 GB, Linux). `--file` reads N-Triples: here the first 10 million statements of dblp's own dump, with nine queries of its own. "Before" is the index and the loader of 2026-11-12. Other builds ran on the machine then, so those columns give the size of a number and not its last digit. "After" is L2 to L5 on a quiet machine. Memory was measured on the made-up data.

| 10 million statements | made up, before | after | dblp, before | after |
|---|---|---|---|---|
| load | 37.3 s | 5.86 s | 42.0 s | 3.94 s |
| the loaded dataset | 1,426 MB | 384 MB | | |
| of it, the index | 480 MB | 162 MB | | |
| most while loading, without the text | 5,987 MB | 576 MB | | |
| longest wait to stop a load | can't be stopped | 43 ms | can't be stopped | 22 ms |
| first 100 rows of everything | 0.07 ms | 0.05 ms | 0.05 ms | 0.05 ms |
| count everything | 1.45 s | 0.69 s | 1.09 s | 0.76 s |
| count the different authors | 227 ms | 106 ms | 152 ms | 53 ms |
| two hops, count | 1.86 s | 0.93 s | 87 ms | 17 ms |
| join from the rarest pattern, count | 3.33 s | 0.68 ms | 651 ms | 9.9 ms |
| path of any length, count | 0.34 ms | 0.09 ms | | |
| group, count and average | 2.20 s | 0.70 s | 175 ms | 136 ms |
| filter on a number, count | 327 ms | 102 ms | 47 ms | 26 ms |
| filter on a text, count | 512 ms | 124 ms | 86 ms | 37 ms |
| sort, first 100 | 4.15 s | 0.86 s | 630 ms | 163 ms |
| count by graph | 250 ms | 129 ms | | |
| longest wait to stop a join | 463 ms | 0.02 ms | 334 ms | 0.03 ms |
| longest wait to stop a sort | 85 s | 17.7 s | 31.2 s | 17.1 s |
| longest wait to stop a group | 2.30 s | 3.03 s | 3.71 s | 2.35 s |

### 2026-12-23: sorts, groups and counts (standards and scale plan, L6)

Same instrument, same ThinkPad, nearly quiet. "Before" is the column "after" of the last table. Everything that a join, a sort, a group, a `DISTINCT` or a path keeps is now copied into large pieces that are counted, and each loop over them looks for a cancellation. Counts and lists of different values come from the index. Rows of the last table that are missing here are as they were.

| 10 million statements | made up, before | after | dblp, before | after |
|---|---|---|---|---|
| count everything | 0.69 s | 5.1 ms | 0.76 s | 5.2 ms |
| count the different authors | 106 ms | 8.6 ms | 53 ms | 3.9 ms |
| count by graph | 129 ms | 0.4 ms | | |
| two hops, count | 0.93 s | 0.55 s | 17 ms | 17 ms |
| group, count and average | 0.70 s | 0.39 s | 136 ms | 59 ms |
| sort, first 100 | 0.86 s | 0.12 s | 163 ms | 36 ms |
| longest wait to stop a sort | 17.7 s | 0.3 ms | 17.1 s | 0.4 ms |
| longest wait to stop a group | 3.03 s | 0.02 ms | 2.35 s | 0.02 ms |

A stopped query answers first and then frees what it kept: 0.12 to 0.14 s for the sort of all 10 million, 0.04 to 0.08 s for the group. At 5 million, on the laptop of 2014, two hops take 273 ms (461 before), the group 191 ms (352), the first 100 rows of the sort 77 ms (444), and a stopped sort 0.4 ms (8.9 s).

A wait is tried at five moments and can miss a longer one. So a copy of the evaluator noted the time between any two looks at the token, for 18 queries over the made-up statements, while other builds ran on the machine. In 15 of them it was 6 ms at most. `MINUS` had 8.8 ms and `OPTIONAL` 9.5 ms once each, to free a table after the last row. A `GROUP_CONCAT` of hundreds of megabytes into one cell had 112 ms.

**2026-12-30, D24 and D28.** Reran the same 18 shapes on ten million
generated statements on T-PC, timing successive checks and, separately, an
external request to stop. The largest gap was 9.518 ms for MINUS.
GROUP_CONCAT took at most 6.524 ms between checks (313 rows, largest cell
61,509,242 bytes). In the separate stop runs the greatest delay to detection
was 147 µs, and to the error 161 µs, before freeing the iterator. The first
100 rows took 192 µs with instrumentation. A cross product and a property
path ran to the 15 s measurement ceiling. This is a measurement, not a bound
on wall time under arbitrary scheduler load.

### 2026-12-23: a person's map after an edit (standards and scale plan, L8)

`adapter_scale 10000 100000` in Graphshell, release, on the same ThinkPad, nearly quiet, medians of three runs. A page has eight statements. "Before" is Graphshell `bd3fbe12` with Mere `c6cdcbd9c`: the holder of the index built all of it again after an edit. "After", it reads what the edit touched, and the index still equals a fresh one.

| | 10,000 pages, before | after | 100,000 pages, before | after |
|---|---|---|---|---|
| find one page after an edit | 154 ms | 0.08 ms | 1.90 s | 0.10 ms |
| two hops after an edit | 157 ms | 2.97 ms | 1.91 s | 21 ms |
| the same two hops without an edit | 2.14 ms | 2.86 ms | 21.7 ms | 21 ms |
| first build | 150 ms | 56 ms | 1.85 s | 0.57 s |

Reading an edit takes 0.05 ms for a new statement, 0.07 for a withdrawn one, 0.19 for another tag, 0.015 for a title or an address and 0.003 for a page that goes. At 100,000 pages these are 0.06, 0.08, 0.22, 0.015 to 0.017 and 0.003. The first edit after a build takes 7 ms there, because the record of the sources grows once. The index takes 0.8 and 8.3 MB, and the record of what each page contributed 3.0 and 27 MB. "After" builds on four cores where "before" used one.

The two hops at 10,000 pages are slower than in a fresh index, because hundreds of scattered edits have split its blocks. Neighbours that are small are merged again, so it goes no further.

### 2026-12-25: shapes over millions of statements (standards and scale plan, L9)

Instrument: `crates/graph/shacl/examples/shacl_scale`, release, over the made-up statements of `scale`. One million have 71,449 people and as many documents, and 64,359 of each are in the graph that is checked. Each row checks one shape for all of these people or all of these documents, and the seven properties are for both. "Before" is Mere `91a43a043`, with every node checked by Rudof, on T-PC with other builds running. "After" is a quick check over the index's numbers that leaves only wrong nodes to Rudof, on the laptop of 2014 (Y-PC, i7-4510U, two cores, 7.8 GB, Linux), nearly quiet. The time to end after a stop is the longest of seven moments.

| | 1 million, before | after | findings | 10 million, after | findings | most memory | ends after a stop |
|---|---|---|---|---|---|---|---|
| count of one property | 603 ms | 15.9 ms | 0 | 153 ms | 0 | 389 MB | 0.3 ms |
| datatype and length | 736 ms | 19.9 ms | 0 | 223 ms | 0 | 389 MB | 0.1 ms |
| range of a number | 892 ms | 20.0 ms | 0 | 209 ms | 0 | 660 MB | 0.1 ms |
| pattern | 638 ms | 19.3 ms | 0 | 217 ms | 0 | 550 MB | 0.1 ms |
| one of 125 numbers | 4.03 s | 16.3 ms | 0 | 179 ms | 0 | 550 MB | 0.1 ms |
| one of two shapes | 537 ms | 14.4 ms | 0 | 152 ms | 0 | 601 MB | 0.1 ms |
| class of each value | 2.65 s | 241 ms | 29,367 | 2.55 s | 293,270 | 755 MB | 20 ms |
| path of two steps | 1.01 s | 63.9 ms | 5,182 | 778 ms | 53,658 | 571 MB | 3.7 ms |
| a shape for each value | 2.28 s | 128 ms | 13,471 | 1.62 s | 140,837 | 660 MB | 4.7 ms |
| a query for each node | 1.93 s | 1.34 s | 0 | 14.8 s | 0 | 552 MB | 0.4 ms |
| a third of the nodes are wrong | 1.89 s | 118 ms | 21,553 | 1.43 s | 216,203 | 720 MB | 6.2 ms |
| seven properties at once | 14.3 s | 733 ms | 86,782 | 8.86 s | 890,061 | 1,503 MB | 14 ms |
| a shape that refers to itself | | 762 ms | 108,842 | 8.53 s | 1,085,457 | 1,791 MB | 31 ms |
| the same over circles | | 167 ms | 5,840 | 2.01 s | 56,354 | 1,362 MB | 17 ms |

- The statements themselves take 46 and 383 MB. A finding takes about 1.3 KB, and Rudof's report as RDF, which is only made when it is asked for, several times that. The seven properties at 1 million took 3,268 MB before, and take 188 MB.
- At 1 million the longest wait after a stop was 45 ms, with the seven properties, and 38 ms with the shape that refers to itself. The others ended within 4 ms.
- On T-PC the seven properties take 753 ms and 245 MB, and the shape that refers to itself 572 ms.
- The first 2 million lines of dblp's dump against `dblp.ttl`, three shapes of ours with 13 properties for its publications, signatures and identifiers: 668 ms, 13,655 findings, 104 MB, and 39 ms after a stop.

### 2026-12-25: ShEx over millions of statements (standards and scale plan, S11)

Instrument: `crates/graph/shex/examples/shex_scale`, release, over the same statements and on the same laptop as L9, quiet. A row with the name of one in L9 asks for the same, as far as ShEx can say it. "Rudof's engine" is the one of our fork for every node, and it has the same findings. Each row over 10 million statements ran in a process of its own. The time to end after a stop is the longest of seven moments or, where that is longer, the longest time in which the check did not ask whether to go on.

| | 1 million, Rudof's engine | the quick check | findings | 10 million, the quick check | findings | most memory | ends after a stop |
|---|---|---|---|---|---|---|---|
| count of one property | 542 ms | 19.0 ms | 0 | 182 ms | 0 | 389 MB | 0.1 ms |
| datatype and length | 641 ms | 24.6 ms | 0 | 267 ms | 0 | 389 MB | 0.1 ms |
| class of each value | 3.96 s | 152 ms | 25,966 | 1.46 s | 259,805 | 798 MB | 20.3 ms |
| range of a number | 864 ms | 24.2 ms | 0 | 234 ms | 0 | 389 MB | 0.1 ms |
| pattern | 2.96 s | 25.9 ms | 0 | 226 ms | 0 | 390 MB | 0.1 ms |
| one of 125 numbers | 2.30 s | 23.5 ms | 0 | 214 ms | 0 | 389 MB | 0.1 ms |
| a shape for each value | 2.72 s | 66.3 ms | 12,825 | 890 ms | 133,997 | 595 MB | 31.1 ms |
| one of two shapes | 1.14 s | 31.3 ms | 0 | 286 ms | 0 | 389 MB | 0.2 ms |
| a third of the nodes are wrong | 1.47 s | 47.6 ms | 21,553 | 560 ms | 216,203 | 727 MB | 17.2 ms |
| seven properties at once | 11.1 s | 315 ms | 42,666 | 3.67 s | 438,487 | 1,144 MB | 19.9 ms |
| a shape that refers to itself | 2.57 s | 69.9 ms | 0 | 676 ms | 0 | 392 MB | 0.1 ms |
| the same over circles | 5.68 s | 220 ms | 58,519 | 3.02 s | 586,311 | 1,488 MB | 13.5 ms |
| a closed shape | 893 ms | 24.3 ms | 0 | 246 ms | 0 | 389 MB | 0.1 ms |
| two rules for one property | 960 ms | 41.7 ms | 1 | 402 ms | 0 | 389 MB | 0.2 ms |
| values that fit both rules | 955 ms | 178 ms | 1 | 1.60 s | 0 | 389 MB | 0.2 ms |
| a shape that extends another | 2.17 s | 37.4 ms | 1 | 414 ms | 0 | 389 MB | 0.2 ms |
| a shape that extends another for each value | 5.36 s | 84.0 ms | 12,825 | 1.05 s | 133,997 | 595 MB | 2.0 ms |
| all that refers to something | | 22.7 ms | 0 | 603 ms | 0 | 391 MB | 1.9 ms |
| one node with very many values | | 8.9 ms | 0 | 72.4 ms | 0 | 389 MB | 0.1 ms |
| one node with very many wrong values | | 2.9 ms | 1 | 27.3 ms | 1 | 389 MB | 0.0 ms |
| circles without a fault | | 102 ms | 0 | 1.26 s | 0 | 449 MB | 12.5 ms |

- `EXTENDS` took 21.8 s over 10 million statements while Rudof's engine checked every node with it, and 12.3 s where it is for each value.
- The first 2 million lines of dblp's dump against ShEx shapes with 13 properties for its publications, signatures and identifiers: 248 ms, 12,138 findings, 89 MB, and 0.5 ms after a stop.
- SHACL has the new sort, and Rudof's results share what they have in common. The rows without findings are as in L9, and the others changed:

| SHACL, 10 million | in L9 | now | findings | most memory | ends after a stop |
|---|---|---|---|---|---|
| class of each value | 2.55 s | 1.77 s | 293,270 | 634 MB | 22.9 ms |
| a shape for each value | 1.62 s | 1.31 s | 140,837 | 524 MB | 14.5 ms |
| a third of the nodes are wrong | 1.43 s | 1.05 s | 216,203 | 575 MB | 17.4 ms |
| seven properties at once | 8.86 s | 6.40 s | 890,061 | 1,120 MB | 15.0 ms |
| a shape that refers to itself | 8.53 s | 5.84 s | 1,085,457 | 1,338 MB | 26.7 ms |
| the same over circles | 2.01 s | 1.97 s | 56,354 | 444 MB | 12.3 ms |
| one node with very many values | | 76.4 ms | 0 | 391 MB | 0.0 ms |
| one node with very many wrong values | | 1.45 s | 321,412 | 751 MB | 53.8 ms |

- One node with 643,000 values, half of them wrong, took 3.56 s and 1,808 MB before Rudof's results shared their parts, and went on for 2.11 s after a stop. It ends 48 to 71 ms after a stop now, from run to run, while the texts of its values go back to the system. All other rows end within 31 ms.
- dblp's shapes for SHACL take 541 ms with 89 MB, and 3.9 ms after a stop.

### 2026-12-26: filters that name a value or compare two (standards and scale plan, L10)

`examples/scale` over the made-up statements has five new queries. A query that takes more than 60 s is stopped. Y-PC,
a laptop of 2014 with two cores (i7-4510U, 7.8 GB), otherwise idle. "Before" is the fork at `1c953bb8`, "after" at
`c4e61423`. Two runs each, by turns, and the faster of both.

| | 1 million before | after | 10 million before | after |
|---|---|---|---|---|
| load | 1.03 s | 1.04 s | 11.0 s | 10.9 s |
| first 100 rows of everything | 0.07 ms | 0.08 ms | 0.08 ms | 0.08 ms |
| count everything | 0.30 ms | 0.31 ms | 5.00 ms | 4.40 ms |
| two hops, count | 41.4 ms | 43.0 ms | 570 ms | 596 ms |
| join from the rarest pattern, count | 0.21 ms | 0.24 ms | 1.00 ms | 0.77 ms |
| group, count and average | 34.7 ms | 36.4 ms | 415 ms | 424 ms |
| filter on a number, count | 12.6 ms | 12.7 ms | 129 ms | 125 ms |
| filter on a text, count | 16.2 ms | 16.2 ms | 160 ms | 160 ms |
| filter on a class, count | 21.2 ms | 0.48 ms | 206 ms | 4.30 ms |
| who has the name of a person | 16.2 ms | 0.09 ms | 162 ms | 0.09 ms |
| equal names of any two, count | stopped after 60 s | 54.9 ms | stopped after 60 s | 674 ms |
| equal names of any two in small letters, count | stopped after 60 s | 68.3 ms | stopped after 60 s | 839 ms |
| equal computed numbers, count | 266 ms | 23.6 ms | 28.4 s | 255 ms |
| sort, first 100 | 16.4 ms | 15.9 ms | 162 ms | 156 ms |
| contradictions, as it is | 13.0 ms | 13.9 ms | 121 ms | 129 ms |
| contradictions, with ranges | 51.0 ms | 52.3 ms | 466 ms | 471 ms |

- The five were filters over all that a pattern matches, or over each pair of rows. They are look-ups and joins by
  value now, also where a value is computed first.

### 2026-12-26: Turtle and TriG on all cores (standards and scale plan, L11)

Files as a person loads them, already in the system's cache. The first 2 million lines of dblp's dump have
1,957,900 statements, the others are made up. Y-PC, a laptop of 2014 with two cores (i7-4510U, 7.8 GB), otherwise
idle. "Before" is Mere `eac499a7e`, over the same fork. Two runs each, by turns, and the faster of both.

| | text | before | after | most memory before | after |
|---|---|---|---|---|---|
| 1 million, N-Quads | 122 MB | 1.02 s | 1.00 s | 72 MB | 73 MB |
| 1 million, TriG | 69 MB | 1.44 s | 1.02 s | 83 MB | 80 MB |
| 1 million, Turtle | 68 MB | 1.43 s | 1.02 s | 94 MB | 89 MB |
| dblp, N-Triples | 258 MB | 1.86 s | 2.05 s | 136 MB | 129 MB |
| dblp, Turtle | 146 MB | 2.77 s | 2.02 s | 148 MB | 138 MB |
| 10 million, N-Quads | 1239 MB | 10.0 s | 10.7 s | 606 MB | 587 MB |
| 10 million, TriG | 695 MB | 14.3 s | 10.9 s | 660 MB | 654 MB |
| 10 million, Turtle | 690 MB | 15.0 s | 10.9 s | 714 MB | 682 MB |

- N-Triples and N-Quads take as long as before. The first run of dblp's had a cool processor. In five more, by turns, it
  took 1.94 to 2.10 s, and 2.05 to 2.17 s before.
- The writers of both formats leave out what repeats, so a file has little more than half of the bytes of N-Quads.
- On T-PC (four cores, Ryzen 3 PRO 4450U), with other builds beside it, 4.9 million statements of dblp in Turtle took
  2.02 s instead of 5.65 s, and 10 million made-up ones in TriG 6.54 s instead of 11.4 s.

### 2026-12-26: RDF/XML on all cores (standards and scale plan, L12)

The same data as in L11, written as RDF/XML: 1,957,900 statements of dblp, and made-up ones. Y-PC as above.
"Before" is Mere `987f9a14c`. Three runs each, by turns, and the fastest.

| | text | before | after | most memory before | after |
|---|---|---|---|---|---|
| 1 million | 101 MB | 1.75 s | 1.29 s | 72 MB | 72 MB |
| dblp | 212 MB | 3.46 s | 2.43 s | 127 MB | 126 MB |
| 10 million | 1020 MB | 17.8 s | 13.0 s | 608 MB | 607 MB |

- On T-PC, 4.9 million statements of dblp (530 MB) took 2.70 s instead of 7.56 s, 1 million made-up ones 0.59 s instead
  of 1.49 s, and 10 million 6.21 s instead of 15.0 s.
- One core looks for the ends of the elements, in about a ninth of the time that parsing takes. More than some ten
  cores would not make it faster.

### 2026-12-26: the JSON-LD of web pages (standards and scale plan, L16)

What `mere::acquire` takes for one page that a host has parsed already, on Y-PC as above. Each page asks for
`ContextCache::full()` anew, as Turnstone and Graphshell do. "Before" is Mere `6649f5de2`. The mean of 100 pages, three
runs each by turns, and the fastest.

| | before | after |
|---|---|---|
| the JSON-LD of a news article (17 statements) | 13.2 ms | 0.20 ms |
| that of a shop's page (36 statements) | 12.1 ms | 0.39 ms |
| a page of 167 KB: JSON-LD, RDFa, and 200 things in microdata (1,638 statements) | 17.5 ms | 5.5 ms |

- The first page still takes the time that each took before.
- Where a page adds terms of its own to those of schema.org, the 3,000 are copied, which takes about 0.7 ms.

### 2026-12-26: the canonical form (standards and scale plan, L14)

`mere::canonicalize` over loaded data, on Y-PC as above. "Before" is Mere `10936877d`. Each run is a program of its own.
Three runs by turns, two of 10 million, and the best. The memory is the most that the whole program needed, with
the dataset in it.

| | the text before | after | most memory before | after | its digest, piece by piece |
|---|---|---|---|---|---|
| 1 million, a text of 121 MB | 2.95 s | 0.33 s | 826 MB | 219 MB | 0.24 s, 101 MB |
| dblp, 227 MB | 8.08 s | 1.20 s | 1632 MB | 397 MB | 0.89 s, 167 MB |
| 10 million, 1226 MB | not tried | 4.03 s | | 1962 MB | 2.78 s, 846 MB |

- The made-up data have no blank nodes. dblp has 173,101, for the signatures of authors and for identifiers.
- Before, 10 million would have needed some 8 GB.
- Small documents, with statements of dblp:

| statements | 3 | 10 | 30 | 100 | 1,000 | 10,000 |
|---|---|---|---|---|---|---|
| before | 16 µs | 43 µs | 87 µs | 0.26 ms | 2.28 ms | 23.1 ms |
| after | 7 µs | 18 µs | 38 µs | 0.10 ms | 0.84 ms | 8.1 ms |

- W3C's poisoned dataset, test 074, is refused after 0.11 s instead of 0.29 s.

### 2026-12-26: writing a dataset (standards and scale plan, L15)

`write_dataset` into a writer that only counts the bytes, over the same data and in the same way as in L14.

| | dblp | before | after | 10 million | before | after |
|---|---|---|---|---|---|---|
| N-Quads | 258 MB | 0.71 s | 0.49 s | 1225 MB | 5.07 s | 3.62 s |
| TriG | 146 MB | 0.74 s | 0.49 s | 682 MB | 5.13 s | 3.61 s |
| Turtle | 146 MB | 0.76 s | 0.50 s | 677 MB | 5.16 s | 3.56 s |
| RDF/XML | 212 MB | 1.61 s | 1.00 s | 1001 MB | 8.64 s | 6.19 s |
| JSON-LD, streamed | 181 MB | 1.57 s | 1.18 s | 891 MB | 8.33 s | 6.94 s |

- Y-PC has two cores. A writer needs at most 20 MB beside the dataset.
- JSON-LD in the expanded form is made in memory by one core as before, 2.2 s and some 1.2 GB for each million
  statements.

### 2026-12-26: JSON-LD on all cores (standards and scale plan, L17)

The data of L14, written as a list of nodes, as an object with a context and a `@graph`, and as one with its context
behind the `@graph`, as Apache Jena writes it. Y-PC as above. "Before" is Mere `10936877d`. Three runs each, by turns,
and the best of them. Ten million were loaded once, as a list twice.

| | text | before | after | most memory before | after |
|---|---|---|---|---|---|
| 1 million, a list | 88 MB | 3.24 s | 2.04 s | 71 MB | 70 MB |
| the context first | 88 MB | 4.24 s | 2.51 s | 589 MB | 146 MB |
| the context last | 88 MB | 4.23 s | 2.53 s | 589 MB | 106 MB |
| dblp, a list | 181 MB | 6.24 s | 3.84 s | 113 MB | 114 MB |
| the context first | 181 MB | 8.05 s | 4.81 s | 1128 MB | 274 MB |
| the context last | 181 MB | 8.15 s | 4.86 s | 1128 MB | 197 MB |
| 10 million, a list | 885 MB | 33.3 s | 21.7 s | 592 MB | 590 MB |
| the context first | 885 MB | not tried | 28.7 s | | 1437 MB |
| the context last | 885 MB | not tried | 29.6 s | | 894 MB |

- Before, 10 million as an object would have needed some 6 GB.
- With the context first, the text is kept until the end, because an `@id` there would name the graph of all of it.
  With the context last, each piece is dropped once it is loaded.

### 2026-12-28: the JSON-LD expansion rewrite (standards and scale plan, L18)

Release builds on Y-PC (Core i7-4510U, two physical cores and four threads) over the
same inputs as L17. The L17 binary uses Oxigraph `79284b73`. The new binary uses Mere
`973806f` with the S16 reader changes and the Oxigraph fork at `7a813cd6`. The programs
took turns with warm file caches. The smaller sizes show the fastest of three trials per
binary and the peak resident memory from that trial. Each 10-million input ran once per
binary. Both readers returned the same statement counts for all nine inputs.

| Input | Statements | Before | After | Peak before | Peak after |
|---|---:|---:|---:|---:|---:|
| 1 million, list | 992,764 | 2.44 s | 2.00 s | 74 MB | 73 MB |
| 1 million, context first | 992,764 | 3.02 s | 2.29 s | 141 MB | 142 MB |
| 1 million, context last | 992,764 | 3.03 s | 2.32 s | 109 MB | 104 MB |
| dblp, list | 1,957,900 | 4.70 s | 3.77 s | 117 MB | 113 MB |
| dblp, context first | 1,957,900 | 5.83 s | 4.28 s | 275 MB | 286 MB |
| dblp, context last | 1,957,900 | 5.89 s | 4.40 s | 199 MB | 195 MB |
| 10 million, list | 9,928,668 | 25.96 s | 21.22 s | 603 MB | 590 MB |
| 10 million, context first | 9,928,668 | 31.93 s | 24.10 s | 1317 MB | 1424 MB |
| 10 million, context last | 9,928,668 | 32.20 s | 24.21 s | 893 MB | 888 MB |

All nine loads were faster by 18–27%. The largest context-first input took 24.10 s
instead of 31.93 s, and its peak rose from 1,317 MB to 1,424 MB. The list and
context-last layouts at that size used slightly less memory.

### 2027-01-01: the Oxigraph 0.6 development reader (S12 and L18)

The same nine files on Y-PC, alternating L17 with the reader built
on T-PC against the published Oxigraph 7c342cdc. All 42 statement
counts matched. No other Cargo build was active at the start of any
trial. The earlier comparison during a concurrent build is recorded
separately in the [checks for the local pair](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2027-01-01-consumer-and-load-checks-for-the-local-pair).

The table gives the fastest of three trials for each smaller file,
and one trial each at ten million. Peak memory is for the same trial.
At ten million the reader took 5.05 to 8.14 seconds less. The list
used 9 MB more. The two other layouts used 32 and 3 MB less.

| Input | L17 | 0.6 | Peak L17 | Peak 0.6 |
|---|---:|---:|---:|---:|
| 1 million, list | 2.42 s | 2.05 s | 75 MB | 74 MB |
| 1 million, context first | 3.02 s | 2.24 s | 146 MB | 138 MB |
| 1 million, context last | 3.03 s | 2.29 s | 109 MB | 105 MB |
| dblp, list | 3.99 s | 3.67 s | 117 MB | 115 MB |
| dblp, context first | 5.06 s | 3.57 s | 288 MB | 292 MB |
| dblp, context last | 5.10 s | 3.71 s | 198 MB | 196 MB |
| 10 million, list | 25.84 s | 20.79 s | 592 MB | 601 MB |
| 10 million, context first | 31.14 s | 23.00 s | 1,423 MB | 1,391 MB |
| 10 million, context last | 31.83 s | 24.24 s | 893 MB | 890 MB |

### 2026-12-26: Rules over large data (standards and scale plan, L13)

The packs for RDFS and OWL 2 RL over the data of L11 and L12, on Y-PC as above. The time goes from the loaded dataset
until the conclusions are in it, and the memory is the most of the whole program. "Before" is Mere `6649f5de2`.

| | statements | new ones | before | after | most memory before | after |
|---|---|---|---|---|---|---|
| RDFS, made-up | 999,969 | 163,792 | 7.13 s | 0.76 s | 966 MB | 196 MB |
| OWL 2 RL, made-up | 999,969 | 48 | 3.22 s | 0.37 s | 692 MB | 174 MB |
| RDFS, dblp | 1,957,900 | 364,430 | 14.0 s | 1.32 s | 1,913 MB | 376 MB |
| OWL 2 RL, dblp | 1,957,900 | 3,334,251 | 23.8 s | 3.27 s | 3,121 MB | 723 MB |
| RDFS, made-up | 9,999,924 | 1,608,849 | not tried | 8.92 s | | 1,569 MB |
| OWL 2 RL, made-up | 9,999,924 | 48 | not tried | 4.21 s | | 1,432 MB |

- On T-PC, for 4.9 million statements of dblp, RDFS took 1.94 s and 768 MB instead of 73.5 s and 4,578 MB, and OWL
  4.90 s and 1,599 MB instead of 68.2 s and 7,175 MB. The 10 million made-up statements took 4.68 s and 3.02 s.
- A run takes 84 to 111 bytes for each statement that there is at its end, and keeps 74 to 81. The dataset's own
  statements and terms are not in that.
- The first edit after a run takes longer, 0.06 s for 1 million statements and 0.55 s for 10 million, because the lists
  that only edits look into are made then. The next ones take less than a millisecond.
- The times of edits are in the rule evaluator plan's Findings, beside those of differential-dataflow.

## 2. What the dataset is today

The dataset is a derived projection, not a store. `dataset_quad_iter` in `crates/graph/linked-data/src/lib.rs` walks surface nodes (direct quads: the node IRI as subject, properties as literals, scoped statements into named graphs by `GraphScope`, then RDF 1.2 reifier metadata per statement: asserter, assertion time, withdrawal), resource nodes (resource metadata) and resource edges (held assertions and their metadata). Terms are built as `oxrdf` strings on every walk. Named graphs are assertion scopes; the reserved history graph (`ASSERTION_HISTORY_GRAPH_IRI`) carries withdrawn reifiers only in the explicit history projection.

What the kernel already holds that an index can key on:

- **Durable identity.** A resource's id is a UUIDv5 of its canonical IRI (`chartulary::resource_id_from_canonical_iri`); the plan's Constraints call that "a durable binding, never a per-frame join".
- **Assertion records.** `chartulary::AssertionRecord { id, from, to, edge, asserter, span, basis }` with `AssertionSpan { first_asserted_ms, last_asserted_ms, withdrawn }`; `is_held` is `withdrawn.is_none()`. Scope lives on the statement (`GraphScope`).
- **Change counters.** `Graph` carries `revision`, `content_revision`, `semantic_observation_revision` and four `GraphInputKey`s advanced at the structural, content, site and visit mutation boundaries; a cached projection can be keyed on them without new plumbing.
- **A generic projection below Mere.** `chartulary::rdf` (the folded scholia crate) projects any chartulary graph's semantic ring to quads, JSON-LD and N-Quads, and names "named-graph scopes, RDF 1.2 reified statement metadata, vocabulary alignment, and SPARQL" as future work.

What the dataset must keep: the query tests in `crates/graph/linked-data/src/query/` (`tests.rs`, `coverage_tests.rs`, `resource_member_tests.rs`, `history_projection_tests.rs`), the coverage note on every result, resource-member and history semantics, and the ledger's SPARQL rows at the parser layer (1.1 evaluation 230/244, 1.2 evaluation 64/65). The ledger's adapter layer is "not scorable" today because `query::sparql` evaluates over a kernel `Graph` rather than a dataset the harness can load; the index is the chance to make it scorable.

## 3. The shape

**One dataset, held per revision, indexed, dictionary-encoded, fed to `spareval` through its own internal term.** The evaluator, optimizer, algebra and parsers stay upstream unchanged (P5); only the thing they evaluate over is ours.

- **Home (D1).** The generic part, a dictionary-plus-orderings quad index over ids, lives in Eidetic's `chartulary` with no Oxigraph dependency. Mere's engine crate wraps it: it supplies the terms from its facets and statements, owns the dictionary's external term type (`oxrdf`), and implements `spareval::QueryableDataset`. Eidetic indexes ids it is handed and never learns Mere's literal or reifier vocabulary.

- **Dictionary (D2).** Every term that appears in a quad is interned once: IRIs, blank or skolem nodes, literals with datatype and language. The dictionary maps a term to a dense `u32` minted when the index is built, and back. Literals are interned by content. Under [standards-scale D2](../implementation_strategy/2026-12-22_standards_scale_plan.md#decisions), the planned disk index may keep these numbers with its dictionary. Their lifetime ends when that index is replaced. Resource IRIs keep their durable UUIDs and statements their ids.
- **Quads as id tuples, held and withdrawn (D5).** A quad is four ids, graph included (default graph is a reserved id), plus what a filter needs beside the triple: held or withdrawn, the asserter id, and the statement id for reifier lookups. The reifier metadata quads of today's projection are derived from that record rather than stored as extra tuples, so the live projection and the history projection are the same index read with and without the withdrawn rows; `dataset_quads_with_history` retires as a separate walk when the index lands.
- **Orderings (D3).** Six sorted tuple vectors: SPO, POS, OSP and their graph-first twins, which serve every pattern shape `spareval` asks for (`internal_quads_for_pattern` binds any subset of subject, predicate, object and graph). A pattern binds a prefix and reads one contiguous range; nothing scans. 7.7 MB at 80k quads.
- **The `spareval` seam.** `QueryableDataset` with `InternalTerm` = the dictionary id (a `u32` or `u64`: `Clone + Eq + Hash`, cheap to hash and compare, which is where today's `Term` clones cost). `internalize_term` is a dictionary lookup; a term the dictionary does not hold matches nothing. `externalize_term` is the reverse. The optional `externalize_expression_term` decodes a literal straight to the evaluator's typed `ExpressionTerm`, so a `FILTER` on a number or a date never rebuilds an `oxrdf` literal.
- **Refresh (D4).** Rebuilt per revision from the kernel's assertion records, keyed on the change counters above; the host holds the projection and reads it until the key moves. Incremental maintenance through the kernel's write paths is the second step, taken only if the rebuild cost shows at the scales the host sees (§4 says what to measure).
- **Writes do not go through the index.** SPARQL Update (ledger D65, "no update stage") would land through the kernel's assertion rules (separate assertions per asserter, withdrawal retained, no revival by a stale assert) and then refresh; the index is a read structure and never a second truth.

Nothing here forks a crate. The parsers, `spargebra`, `sparopt` and `spareval` are consumed as they are; `oxrdf` remains the external term type at the seam.

## 4. Done-conditions and budget

- The four queries of §1 run through the new dataset with the same row counts, at 1k, 10k and 100k nodes, and the table is appended to §1. Targets at 10k nodes: point lookup under 1 ms; two-hop join under 50 ms; bound predicate and full scan within 2× the materialized `oxrdf::Dataset` column.
- Index build at 10k nodes within 2× today's materialization (827 ms); memory for 80k quads under 10 MB across all orderings (six orderings of four 32-bit ids is 7.7 MB).
- Load, mutation, projection refresh and frame cost measured separately (plan Constraints), so the refresh fork in §6 is decided on numbers.
- The query tests, coverage note, resource-member and history behaviour pass unchanged; the ledger's SPARQL 1.1 and 1.2 evaluation rows gain an adapter-layer score run through this dataset.
- No new dependency; no fork of an Oxigraph component.

## 5. Where it bears on the doctrine

- **Stack 1.** "Try use, configure, compose and extend before implementing the gap." Use was tried: the borrowed adapter is the smallest thing that works and §1 is its cost. Compose is the shape chosen: the evaluator composed over our store. "A component is a module in its parent crate, not a crate of its own" and "a product's own crates are made when the abstraction earns one" are the first fork.
- **Stack 3.** "Seams stay clean even at some cost in speed" and "hot or wide stays native": a dataset read on every query is hot and wide, so it is native code behind the engine's dataset interface, not a pluggable component.
- **Stack 6.** Persist by durable identity, never a reusable slot. Only the disposable index may retain dictionary ids. Nothing that survives its replacement may identify a term by that number.
- **Engine split D1 and P5.** The query stage's store is the engine's; Oxigraph's components stay upstream behind it.

## 6. Forks

Asked as cards on 2026-11-09, in two rounds; the answers are the Decisions below, in the words given.

- **F1. Home.** (a) A module of the `mere` engine crate's query stage, where `linked-data/query` folds under P5. (b) Its own crate in Mere, taking a freed family name before a new word is spent (plan Constraints). (c) A generic index over chartulary's semantic ring in Eidetic's data root, beside `chartulary::rdf`, with Mere supplying the term mapping. Evidence: nothing outside the engine queries the dataset today; chartulary's own projection already lists SPARQL as future work; Stack 1 says a module until the abstraction earns a crate.
- **F2. Internal term.** (a) Dense ids minted per rebuild, smallest and simplest, no stability across revisions. (b) Durable ids (the resource UUID; a content hash for literals), stable across revisions, which incremental maintenance would need and which cost 128 bits per slot instead of 32.
- **F3. Orderings.** (a) Six (three triple orderings and their graph-first twins). (b) Three plus a per-graph partition. (c) Three, with a bound graph filtered on read. Evidence: `spareval` binds any subset of the four positions; the scopes are few and the triples many.
- **F4. Refresh.** (a) Rebuild per revision keyed on the kernel's change counters, then measure. (b) Incremental from the first cut, hooked where the kernel session's statement-id index hooks. Evidence: materialization today is 827 ms at 80k quads, which is the rebuild's ceiling to beat; the host's mutation rate is not yet measured.
- **F5. History.** (a) One index with held and withdrawn rows, live and history as reads of it, retiring `dataset_quads_with_history` as a separate walk. (b) Keep the separate history projection and index only the live view. Evidence: the history path is the one that is already fast, so (a) is about one structure rather than speed.

## Decisions

Ruled 2026-11-09, one session, each fork of §6 as a card.

- **D1. Store in Eidetic, seam in Mere (Mark, 2026-11-09):** F1. First round, against the module, own-crate and Eidetic options: "3 sounds right but i'm unsure. 1 is ok". Put back with the Eidetic option split, since `chartulary` names no Oxigraph crate (serde, petgraph, muniment, rkyv, slotmap, uuid; 7,853 lines) and only Mere knows its literal and reifier vocabulary: "Store in Eidetic, seam in Mere (Recommended)". `chartulary` gets a generic dictionary-plus-orderings quad index over ids with no Oxigraph dependency; Mere's engine crate wraps it, supplies the terms from its facets and statements, and implements `spareval::QueryableDataset`. Outcome: applies Stack 1 (compose before implementing; the abstraction that earned a home is the generic index, and it goes to the crate reserved for the generic graph) and Stack 3 (the Oxigraph seam stays in the engine).

  Links: area The stack · draws on mere:stack.1, mere:stack.3, engine-split D1 · plans engine-split P5 · summary The generic id-level quad index lives in chartulary; Mere's engine supplies the terms and the spareval seam.

- **D2. Dense ids per rebuild (Mark, 2026-11-09):** F2. "Dense ids per rebuild (Recommended)". The internal term is a `u32` minted when the index is built; nothing of it is persisted; the resource UUID and the statement id remain the durable identities. Outcome: applies Stack 6.

  Refined 2026-12-29 by standards-scale D2 ("1A"): the restriction on persistence now has one exception, inside a versioned, rebuildable index.

  Links: area The stack · draws on mere:stack.6 · plans engine-split P5 · summary The index's internal term is a dense id minted per rebuild; durable identity stays the UUID and the statement id.

- **D3. Six orderings (Mark, 2026-11-09):** F3. "Six: three plus graph-first twins (Recommended)". SPO, POS, OSP and their graph-first twins; every pattern shape reads one contiguous range; 7.7 MB at 80k quads.

  Links: area The stack · draws on indexed-dataset D2 · plans engine-split P5 · summary Six sorted orderings, three triple orderings and their graph-first twins, so every pattern reads one range.

- **D4. Rebuild per revision, then measure (Mark, 2026-11-09):** F4. "Rebuild per revision, then measure (Recommended)". The index is rebuilt from the assertion records when a kernel change counter moves and held until the next; incremental maintenance waits on the load, mutation and refresh numbers of §4. Outcome: applies the plan's Constraints, "Measure before the join moves".

  Links: area The stack · draws on engine-split D1 · plans engine-split P5 · summary The index is rebuilt per revision and held; incremental maintenance only if measured refresh cost demands it.

- **D5. One index, held and withdrawn rows (Mark, 2026-11-09):** F5. "One index, held and withdrawn rows (Recommended)". Live and history are reads of one index with and without withdrawn rows; `dataset_quads_with_history` retires as a separate walk when the index lands.

  Links: area The stack · draws on indexed-dataset D4 · plans engine-split P5 · summary Live and history are two reads of one index; the separate history walk retires.
