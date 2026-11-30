# P6 production derived-facts storage

2026-11-30. [D275](../../design_docs/mere_docs/implementation_strategy/2026-11-07_engine_split_plan.md#decisions)
selects one quad index with independent asserted and derived membership. This
run exercises the engine and journal pin APIs using real authored RDF
assertions. The [100,000-node benchmark](p6-derived-storage-20261129.md)
records the separate storage decision and its timings.

## Implementation exercised

- A caller-owned index captures a rule digest and journal cursor against its
  asserted projection. It admits a complete rule result through
  `IndexedDataset::replace_derived`. Each conclusion names its rule and its
  held premises. Statement-specific proofs can use RDF reifier quads. An
  invalid result leaves the current materialization and dictionary intact.
- A shared term dictionary and one physical held row serve both memberships.
  The index records the independent supports on its derived entries.
  Refresh brings asserted membership forward in place. A combined read
  requires the completed materialization for the new revision. Existing
  history reads retain withdrawn reifiers, and journal and RDF exports
  continue to read the asserted source graph.
- The combined view serves RDF graph patterns and indexed SPARQL. A Pandect
  session pin binds its dataset to the actual journal cursor. The API
  accepts completed rule output. Rule evaluation and scheduling are separate.

## Validation

The Windows x64 run used Rust and Cargo 1.100.0, two build jobs, the stable
Mere target, and the published parent `9a23c1e0227c4885e10e51a76c12000c96425aab`'s
exact resolved lock. Its SHA-256 was
`c0a17bc2ac5b83087b61abda07a7e9ac60d9d427a8fa34f3b0b2959779ff1006`.
It selected Eidetic `955c1344`, Dramatis `0b74e7da`, Murm `9780caab`
and Oxigraph `ba9a2ae3`.

| Gate | Result |
| --- | --- |
| `cargo test --locked --offline -p mere --features query --test derived_facts -- --nocapture` | 4 passed |
| `cargo test --locked --offline -p mere --test derived_facts` | 3 passed |
| `cargo test --locked --offline -p mere --features query --lib` | 93 passed, 1 ignored |
| `cargo test --locked --offline -p pandect --test p8_reopen` | 2 passed |
| `cargo deny check bans` with offline Cargo | Passed |

Two independently authored statements assert the same base triple. Each has
its own reifier and supports the same derived conclusions. Withdrawing one
statement preserves the other support. Withdrawing the last clears the
unsupported derivation, while the asserted overlap and a separately supported
derivation stay visible. Indexed asserted and history reads match freshly
built indexes at every revision. The held and history N-Quads exports preserve
the original provenance and the expected withdrawal record.

The negative controls refused a withdrawn exact statement even while another
author still held its base triple, refused a derived-only premise without
interning a preceding valid conclusion from the same failed batch, and
refused late results after a cursor-only change. An asserted query also
omitted the derived-only graph even with an empty graph pattern. The
combined two-hop SPARQL read returned one binding and used the same ID for
the joining term across materialization and incremental refresh.

The Pandect test admitted a local result against the pin's actual cursor
and refused the same key at the older pin. Reopening reproduced the
asserted/history graph and the journal digest at the current cursor. The
reopened pin required a fresh local materialization.
