# Rule evaluator plan: full runs and edits held to the library's cost

**Date**: 2026-12-22
**Status**: Closed, 2026-12-23. R0, R1 and R2 are built. Mark ruled for one kept proof per fact (D1) and
`purrdf` as an outside check only (D2), and accepted the one kind of edit that is slower to withdraw than in
differential-dataflow (D3).
**For**: the work engine-split D277 owes: "We can keep it if we can do as well or better than the
library by just implementing some of the obvious and clear methodologies that they blaze that trail."
**Related**: [engine split plan](2026-11-07_engine_split_plan.md) P6, D275 to D277;
[declared-lens plan](2026-11-12_declared_lens_plan.md) L4; the
[conformance ledger](../testing/2026-11-09_conformance_ledger.md).

## What runs today

`crates/graph/engine/src/rules/evaluate/`, behind the same `materialize*` and `evaluate*` calls. A full run
works on all cores since 2026-12-26 ([standards and scale plan](2026-12-22_standards_scale_plan.md), L13).

- `terms.rs`: a term has the number that the dataset gave it, and one that the rules make gets the next.
- `held.rs` reads the held statements and puts them in the order of their texts. This order decides which proof
  is found first, so it must not depend on the numbers.
- `store.rs` keeps statements as rows of three numbers, in the order they were found, each with its proof.
  `index.rs` finds a row by its statement, its predicate, its subject or its object. The lists for the last two
  are made when a rule first asks for them.
- `plan.rs` compiles a rule into steps; `solve.rs` joins them in the cheapest order. After its first run a
  rule joins only against rows newer than the ones it has seen. `memo.rs` keeps what a test such as
  `isIRI(?x)` said about a term.
- A step with many rows is cut into pieces for all cores. `found.rs` puts what they find together in the order
  in which one core finds it, so a fact's proof does not depend on the number of cores. The cores share the
  limit on statements, and it is as exact as with one.
- A derived row keeps one proof: its rule and immediate premises. The premises come before it in number,
  so proofs never run in a circle. `closure.rs` walks them back to held statements when asked.
- `routes.rs` finds the other minimal routes of one fact on request (`DerivedView::routes`, `Closure::routes`)
  by matching it backwards against rule heads. The caller's limit bounds the search, and the answer says
  whether it is complete.
- `carry.rs` applies an edit: facts whose kept proof is broken are asked for another, the rest go, and new
  statements run forward. Rules with `NOT`, groups, new blank nodes or a changed clock rerun when their
  inputs change. The result comes with the facts that came and went.
- A dataset refreshed with `refresh_at` keeps the closure and the held changes, and the next `materialize*`
  with the same rules carries them forward. `refresh` without a cursor starts over.
- In the dataset, a derived fact that nobody holds is a row of its own kind in the quad index (D275). An edit
  changes only the rows of facts that came and went.
- Numbered terms and withdrawn rows' terms are kept until the next full run.

The evaluator of 2026-12-22 is kept as the reference in `crates/graph/engine/tests/rule_reference/`, for
tests only. It ran every rule over everything on each pass and kept every route.

## Invariants

1. The derived quads equal what the evaluator of 2026-12-22 gives for the same held graph, rules and replay
   context. Each kept proof is valid, and the routes found on request without a limit equal that
   evaluator's supports (D1). It is kept as the test oracle.
2. A derived fact names its rule and its held premises (lessons D24, D25).
3. A reopened journal pin replays its clock and generated identifiers (D276).
4. The derived layer stays local, rebuildable and unsynced (D275).

## Phases

### R0. Measure, and check the existing libraries

- Done when:
  - our evaluator's full run, single-edit time and peak memory are recorded at 100,000 held
    statements, for the RDFS and OWL 2 RL packs, and for a dense graph where one fact has many routes;
  - differential-dataflow is measured on the same data, rules and machine;
  - `purrdf` is read as untrusted code, then compared on the W3C cases, the same runs, per-fact
    evidence, dependencies and upkeep, with a recommendation to adopt, borrow from or use it as a
    second opinion. That choice is Mark's.

### R1. Work only with what is new

Semi-naive evaluation: after the first pass a rule joins only against facts or supports added in the
pass before, and a rule whose inputs did not change is skipped. Statements become interned ids.

- Done when: the oracle agrees on the W3C evaluation suites, both entailment packs and randomized
  graphs; the full run is no slower than the library's and uses no more memory on R0's data.

### R2. Carry results across an edit

An added statement starts a semi-naive pass from itself. A withdrawn one takes with it every fact whose kept
proof used it, unless another proof is found that does not rest on what was withdrawn.

- Strata with `NOT` or counts are recomputed when their inputs change, since an addition can remove a
  conclusion there. Run-once rules, new blank nodes and replayed values are recomputed too.
- The dataset takes the held changes between two cursors, not only a new revision.
- Done when: after every step of randomized edit sequences the result equals a fresh run; a pinned
  cursor still replays exactly; single-edit time is no worse than the library's on R0's data.

## Decisions

- **D1. A fact keeps one proof, and its other routes are found on request (Mark, 2026-12-23):** Keeping every minimal route did not finish on the RDFS pack at 100,000 statements, nor on a ladder of 57. The other choice was to keep them all and leave dense graphs out of reach. Withdrawal stays exact, because a fact whose kept proof breaks is asked for another before it goes. Built on the coordinating Claude's go-ahead; asked afterwards whether to keep it, Mark said yes. He answered in another chat and the coordinator passed it on, so there is no quotation here. Outcome: refines engine-split D277.

  Links: area The stack · draws on engine-split D275, engine-split D277 · plans engine-split P6 · summary A derived fact keeps one proof; its other routes are worked out on request, within a limit, and say when they stopped short.

- **D2. `purrdf` is an outside check, not a dependency (Mark, 2026-12-23):** It passes 33 of the 75 W3C cases, being on the September draft, does not run our packs as written, and brings its own AES-GCM and Ed25519. Its method is borrowed. Taken first on the coordinator's go-ahead; asked in the project chat whether purrdf "would stay only as an outside check", Mark answered "Okay. To both." Outcome: applies engine-split D277.

  Links: area The stack · draws on engine-split D277 · plans engine-split P6 · summary purrdf stays outside the shipped build, as a second opinion on answers and speed.

- **D3. The remaining gap to differential-dataflow is accepted (Mark, 2026-12-23):** Withdrawing "a property is a sub-property of the root", which 19,814 facts rest on, takes 119 ms against 89 in the quietest of three runs; the other eight timed edits match or beat the library there (Findings, second timing). Choosing the join order for each fact did not help and was taken out. Asked whether that is fast enough to close the plan, Mark answered "Okay. To both." R2 closes. Outcome: applies engine-split D277.

  Links: area The stack · draws on engine-split D277 · plans engine-split P6 · summary Our rule evaluator is fast enough beside differential-dataflow; one kind of wide withdrawal stays about a third slower.

## Open questions

- **Routes in dense graphs.** One fact of a 40-level ladder took 3 s to list 64 routes.

## Findings

- 2026-12-22: the November probe (engine split plan, Progress, 2026-11-13) measured
  differential-dataflow on nine hand-written RDFS and OWL rules at 100,000 base triples: 0.4 to 1.9 s
  to rebuild, 0.6 to 1.6 ms for an ordinary edit, 94 MiB native. Those are its figures, not ours, and
  its rule set is smaller than either pack.

- 2026-12-23, the new evaluator, on a busy O-PC (CPU load up to 100%), whole packs as shipped, same graphs as
  the `purrdf` table below. Times vary by about half between runs.

  | Input (statements held) | Facts | Full run | One link, add / withdraw | 20,000-fact edit, add / withdraw |
  | --- | --- | --- | --- | --- |
  | RDFS, 9,702 | 36,469 | 0.1 s | 0.03 / 0.02 ms | |
  | RDFS, 96,102 | 359,569 | 1.6 to 2.4 s | 0.04 / 0.02 ms | 0.2 / 0.15 s |
  | OWL, 96,102 | 286,216 | 1.2 to 1.7 s | 0.2 / 0.1 ms | 0.2 / 1.0 s |
  | OWL, ladder of 40 levels, 161 | 3,168 | 0.02 s | | |

  Peak memory was about 110 MiB at 96,102 statements for each pack, sampled every 20 ms, held graph included.
  Fact counts differ from the table below because these packs are whole.

- 2026-12-23, against differential-dataflow 0.26 itself: the November probe's nine rules, its data at 99,998
  statements and its edits, one after the other on O-PC (`Code/testing/mere/dd-compare`, and the engine's
  `rule_timing` example). Medians of 21. Both derive the same 492,136 facts.

  | | Ours | differential-dataflow |
  | --- | --- | --- |
  | Full run | 1.6 s | 1.3 s, and 2.2 s in another run |
  | Type, withdraw / add | 0.04 / 0.02 ms | 1.2 / 1.2 ms |
  | Property | 0.08 / 0.04 ms | 1.1 / 1.3 ms |
  | `partOf` (transitive) | 0.04 / 0.04 ms | 1.2 / 1.1 ms |
  | `subClassOf`, 53 facts | 0.5 / 0.2 ms | 2.2 / 1.9 ms |
  | Class under the root, 179 facts | 1.2 / 26 ms | 51 / 55 ms |
  | Domain, 2,157 facts | 20 / 13 ms | 28 / 26 ms |
  | Property under the root, 19,814 facts | 144 / 64 ms | 62 / 61 ms |
  | `partOf` is transitive, 62,496 facts | 285 / 169 ms | 186 / 169 ms |
  | `hasPart` inverse of `partOf`, 50,594 facts | 325 / 171 ms | 153 / 148 ms |

  Its peak was 211 MiB; ours was not measured on this data. It was not run on the full packs, which would
  need their rules rewritten by hand, or on wasm.

- 2026-12-23, second timing, after lost facts are looked up a rule at a time and our own numbers are hashed
  with `foldhash`. Same test, three alternating runs on O-PC with other builds running. The table is the third,
  the quietest; times in the other two were up to about four times longer for either engine.

  | | Ours, withdraw / add | differential-dataflow, withdraw / add |
  | --- | --- | --- |
  | Full run | 1.9 s | 1.7 s |
  | Type | 0.05 / 0.06 ms | 1.5 / 1.4 ms |
  | Property | 0.14 / 0.07 ms | 1.4 / 1.4 ms |
  | `partOf` (transitive) | 0.04 / 0.05 ms | 1.6 / 1.6 ms |
  | `subClassOf` | 0.3 / 0.3 ms | 2.8 / 2.8 ms |
  | Class under the root | 0.6 / 33 ms | 60 / 65 ms |
  | Domain | 11 / 14 ms | 42 / 40 ms |
  | Property under the root | 119 / 69 ms | 89 / 89 ms |
  | `partOf` is transitive | 172 / 238 ms | 277 / 233 ms |
  | `hasPart` inverse of `partOf` | 141 / 172 ms | 337 / 288 ms |

  In the other two runs `hasPart` was about level once and slower than the library once (565 against 308 ms),
  and the property under the root was 1.3 and 3.1 times slower.

- 2026-12-26, third timing, with rules on all cores (standards and scale plan, L13). The same test on Y-PC, a laptop
  with two cores that did nothing else, three rounds by turns, medians. "Before" is Mere `6649f5de2`. Withdraw / add.

  | | Before | Now | differential-dataflow |
  | --- | --- | --- | --- |
  | Full run | 795 ms | 224 ms | 1,198 ms |
  | Type | 0.018 / 0.019 ms | 0.018 / 0.018 ms | 1.1 / 1.1 ms |
  | Property | 0.033 / 0.022 ms | 0.038 / 0.022 ms | 1.0 / 1.0 ms |
  | `partOf` (transitive) | 0.015 / 0.023 ms | 0.014 / 0.021 ms | 1.2 / 1.2 ms |
  | `subClassOf` | 0.13 / 0.14 ms | 0.16 / 0.14 ms | 2.1 / 2.0 ms |
  | Class under the root | 0.32 / 10.0 ms | 0.29 / 5.2 ms | 47 / 51 ms |
  | Domain | 6.9 / 8.8 ms | 4.4 / 4.6 ms | 28 / 25 ms |
  | Property under the root | 60 / 41 ms | 35 / 20 ms | 64 / 61 ms |
  | `partOf` is transitive | 69 / 108 ms | 42 / 55 ms | 181 / 152 ms |
  | `hasPart` inverse of `partOf` | 85 / 106 ms | 49 / 46 ms | 149 / 141 ms |

  So the gap that D3 accepts is not there on this machine: withdrawing the property under the root takes 35 ms, and
  the library takes 64. With the whole RDFS pack over 96,102 statements a full run takes 190 ms instead of 840, one link
  0.020 / 0.035 ms instead of 0.015 / 0.031, and a class with 20,044 facts 23 / 35 ms instead of 31 / 88. With OWL 2 RL
  these are 140 ms instead of 563, 0.047 / 0.18 ms instead of 0.086 / 0.23, and 44 / 36 ms instead of 82 / 91.

- 2026-12-23, `purrdf` 5.1.2 (`rust-v5.1.2`, `0192b0254`), built with our evaluator into one program at
  `Code/testing/mere/rule-comparison`. Neither engine is changed. **The machine was not quiet:** CPU load was 76 to 100%
  and other sessions' compilers overlapped most runs, so read the times as sizes, not ratios.
  - **W3C evaluation cases** (`data-shapes` `e79670af`): `purrdf` passes 33 of 75. All 42 failures are
    syntax errors at `GROUP` or `GROUND`: it implements the 2026-09-19 working draft. Ours passes 75
    (2026-12-22 run).
  - **The packs do not run on it as written.** Both use `WHERE GROUND`. The RDFS pack runs with that word
    removed, which changes nothing on this data. The OWL 2 RL runs use 82 rules on both engines; the nine
    left out need `GROUND` or our own functions. "RDFS" below also omits the three container-membership
    rules, whose `REGEX` filters slow both engines (`purrdf`, 10,000 statements: 19.3 s with, 1.3 s without).
  - **Same facts** wherever both finished: RDFS and OWL at 1,000 and 10,000, OWL at 100,000.

  | Input (statements held) | Facts | Ours | `purrdf` |
  | --- | --- | --- | --- |
  | RDFS, 9,702 | 26,767 | 37 s, 569 MiB, 341,608 routes | 1.3 s, 116 MiB |
  | RDFS, 96,102 | 263,467 | stopped at 900 s | 11 to 18 s, 1.2 GiB |
  | OWL, 9,702 | 28,016 | 2.2 s, 223 MiB, 93,223 routes | 1.3 s, 120 MiB |
  | OWL, 96,102 | 278,216 | 22 to 30 s, 2.1 GiB, 930,223 routes | 14 to 19 s, 1.2 GiB |
  | Ladder of 12 levels, 49 | 312 | 9.9 s, 32,719 routes | 0.09 s |
  | Ladder of 14 levels, 57 | 412 | stopped at 25 s | 0.08 s |

  - **Edits.** `purrdf` updates a held closure in its Datalog layer (`seminaive::Maintained`), which its
    SPARQL rules do not reach. Seven hand-written RDFS-style clauses over the 96,102 statements: 0.1 to
    0.25 ms for an ordinary link, 11 to 17 ms for a class edit that changes 501 facts, 0.4 to 5 s for one
    that changes 20,040. Withdrawing restored the original count each time. Ours starts over on any edit.
  - **Evidence.** `purrdf` gives one derivation per fact, naming its rule and immediate premises, which
    may be derived. Ours gives every minimal set of held statements.
  - **Upkeep.** First changelog entry 2026-07-01, now 5.1.2, with three major versions since October. Its
    rules crate brings about 20 of its own crates, among them its own AES-GCM and Ed25519, which our
    security rule (maintained libraries, no own crypto math) does not allow in the stack. Few outside
    dependencies, MIT or Apache-2.0. The build script read for these crates only queries `rustc`.
  - **Not measured:** differential-dataflow on these packs, the W3C OWL cases through `purrdf` (its own
    documents claim 50 of 50), wasm.

## Progress

- 2026-12-23: Mark accepted the remaining gap (D3) and `purrdf` as an outside check (D2). The plan is closed.
- 2026-12-23: wide withdrawals sped up (Findings, second timing). The reference, W3C, `mere-shacl` and
  `pandect` tests pass, and `mere` checks for wasm and without `query`.
- 2026-12-23: R1 and R2 built, and the dataset carries its layer across `refresh_at`. The reference agrees on
  random graphs over every rule construct and both packs, on several graphs, and after each step of random
  edits. The W3C cases stand where they did: evaluation 75 of 75, RDFS 7 of 7 and 5 of 5, and the OWL 2 RL
  score unchanged. The `mere`, `mere-shacl` and `pandect` tests pass; `mere` checks for wasm and without
  `query`. Not run: Graphshell against this version.

- 2026-12-23: `purrdf` compared; Mark allowed the download, build and run. R0's own-evaluator numbers are
  taken except an RDFS run at 100,000 statements, which did not finish.

- 2026-12-22: written.
