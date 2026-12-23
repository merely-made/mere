# Rule evaluator plan: full runs and edits held to the library's cost

**Date**: 2026-12-22
**Status**: R0 in progress, 2026-12-23. `purrdf` is read, run and compared (Findings, 2026-12-23). Two
choices are Mark's: what to do with `purrdf`, and how many routes a fact keeps (Open questions).
Differential-dataflow is not yet measured on the packs. R1 and R2 are not started.
**For**: the work engine-split D277 owes: "We can keep it if we can do as well or better than the
library by just implementing some of the obvious and clear methodologies that they blaze that trail."
**Related**: [engine split plan](2026-11-07_engine_split_plan.md) P6, D275 to D277;
[declared-lens plan](2026-11-12_declared_lens_plan.md) L4; the
[conformance ledger](../testing/2026-11-09_conformance_ledger.md).

## What runs today

`crates/graph/engine/src/rules/evaluate.rs` runs each stratum to a fixed point.

- Every pass reruns every rule in the stratum over the whole working set, except run-once rules and
  rules that read only the held graph.
- Triples are full terms, found by predicate and, since the OWL 2 RL pack, by subject and object.
- Each derived fact carries its supports: minimal sets of held statements, one per independent route.
  A support names statements by their position in a sorted list, which an edit renumbers.
- An edit moves the cursor, which drops the derived layer. The next materialization starts from nothing.

## Invariants

1. The derived quads and their supports equal what the evaluator of 2026-12-22 gives for the same
   held graph, rules and replay context. That evaluator is kept as the test oracle.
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
pass before, and a rule whose inputs did not change is skipped. A new support for a known fact counts
as new, or routes would be lost. Statements become interned ids.

- Done when: the oracle agrees on the W3C evaluation suites, both entailment packs and randomized
  graphs; the full run is no slower than the library's and uses no more memory on R0's data.

### R2. Carry results across an edit

An added statement starts a semi-naive pass from itself. A withdrawn one removes every support that
names it, and a fact with no support left goes, recursion included, because supports name held
statements and never derived ones. Support ids become stable across edits.

- Strata with `NOT` or counts are recomputed when their inputs change, since an addition can remove a
  conclusion there. Run-once rules, new blank nodes and replayed values are recomputed too.
- The dataset takes the held changes between two cursors, not only a new revision.
- Done when: after every step of randomized edit sequences the result equals a fresh run; a pinned
  cursor still replays exactly; single-edit time is no worse than the library's on R0's data.

## Open questions

- **Support growth: reached, 2026-12-23.** The RDFS pack keeps about 13 routes per fact on an ordinary
  graph and does not finish at 100,000 statements; a 14-level ladder of 57 statements does not finish
  either. R1 alone cannot fix this, because invariant 1 asks for every minimal route. Mark's fork:
  - *One route kept, the rest found on request* (recommended). A withdrawal that breaks the kept route
    looks for another before the fact goes, so withdrawal stays exact. Invariant 1 becomes: the facts are
    equal, each kept route is a valid proof, and the routes found on request equal today's.
  - *Every route kept.* Nothing is recomputed, and dense graphs stay out of reach.
- **`purrdf`.** Recommended: borrow its method and use it as a second opinion outside the shipped
  build; do not depend on it. Mark's choice.

## Findings

- 2026-12-22: the November probe (engine split plan, Progress, 2026-11-13) measured
  differential-dataflow on nine hand-written RDFS and OWL rules at 100,000 base triples: 0.4 to 1.9 s
  to rebuild, 0.6 to 1.6 ms for an ordinary edit, 94 MiB native. Those are its figures, not ours, and
  its rule set is smaller than either pack.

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

- 2026-12-23: `purrdf` compared; Mark allowed the download, build and run. R0's own-evaluator numbers are
  taken except an RDFS run at 100,000 statements, which did not finish.

- 2026-12-22: written.
