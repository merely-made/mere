# Standards and scale plan receipts

Run evidence for the [standards and scale plan](../../mere_docs/implementation_strategy/2026-12-22_standards_scale_plan.md).
Raw logs stay on the ThinkPad (T-PC) under `Code/testing/standards/`.

Suites, all plain clones under `Code/crates`: `rdf-tests` `3cbb83bd6d32`, `json-ld-api` `fd4f7eb41f67`,
`data-shapes` `e79670afeeff`, `rdf-canon` `5ffaaa1`.

## 2026-12-22: baseline

Mere `bea6f7bcf`, Oxigraph fork `837751299e`, Linux x86_64, debug build.

```text
W3C_SUITES_DIR=<Code/crates> W3C_VERBOSE=1 MERE_DATA_SHAPES_DIR=<Code/crates>/data-shapes \
  cargo test -p mere --features query --test w3c_conformance -- --include-ignored --nocapture
```

The plan's baseline table is this run plus the `mere-shacl` example `shacl_core_suite` over the SHACL suites.

## 2026-12-23: S4, and four operations of S5

The same command over the change, on the same machine and the same fork revision: 14 of 14 test functions pass.
The run prints 76 rows. Against the baseline eight moved, and the 92 failures it names are the same ones:

| Row | Layer | Before (pass / fail / skip) | After |
|---|---|---|---|
| SPARQL 1.1 update evaluation | engine, indexed | 0 / 0 / 94 | 94 / 0 / 0 |
| SPARQL 1.2 update evaluation | engine, indexed | 0 / 0 / 3 | 3 / 0 / 0 |
| JSON-LD expand | engine | 0 / 0 / 389 | 380 / 0 / 9 |
| JSON-LD compact | engine | 0 / 0 / 247 | 245 / 0 / 2 |
| JSON-LD flatten | engine | 0 / 0 / 58 | 55 / 0 / 3 |
| JSON-LD fromRdf | engine | 0 / 0 / 54 | 53 / 0 / 1 |

Controls:

- With an empty change set, 32 of the 94 SPARQL 1.1 update tests and none of the 3 SPARQL 1.2 ones pass.
- `mere-jsonld`'s own runner compares statements and not only text: 842 documents compacted and expanded
  again, 344 datasets serialized and read back, and 334 toRdf tests answered over our expansion. All kept their
  statements, apart from the exceptions the test names.

```text
W3C_SUITES_DIR=<Code/crates> cargo test -p mere-jsonld -- --include-ignored --nocapture
cargo test -p pandect --test sparql_update
```

`sparql_update` applies two updates to a real session, compares the refreshed dataset with the computed one,
then undoes, redoes and reopens it (3 of 3 tests).

## 2026-12-23: S1 and S2

Fork `mark-ik/oxigraph` `19b67b61` (Oxigraph 0.5.14), Mere on `3f1969280` with a fresh resolve, Linux x86_64,
rustc 1.99.1, debug builds unless a line says otherwise.

| Check | Result |
|---|---|
| `cargo test -p oxigraph-testsuite` | 40 groups pass, none ignored |
| The fork's library crates one at a time, all features, then default | 515 and 446 tests pass |
| `cargo test -p oxigraph` | 116 pass |
| Mere's harness (command above) | 14 of 14 test functions; the 24 baseline failures pass; no row went backwards |
| `cargo test --workspace`; `cargo test -p mere --features query` | 435 pass, 17 ignored; 157 pass, 7 ignored |
| SHACL 1.0 and 1.2 suites | the same verdict and report as the baseline for all 393 tests |
| Graphshell `incipit-graph` and `graphshell-rdf-trail`, Inker `gather`, against the fork | 543, 6 and 81 pass |

Rows that moved against the baseline: N-Triples 1.2 syntax 33 to 34 of 34, SPARQL 1.1 query evaluation 230 to 244
of 244, SPARQL 1.2 syntax 200 to 203 of 203, JSON-LD toRdf 443 of 449 to 455 of 455 (six tests that were skipped
run now), and canonical N-Triples and N-Quads 0 to 82 of 82.

Comparisons beyond the suites, over generated queries and data:

- Planned against unplanned, three query mixes, seeds 71 and 72: 149,655 answers equal, 0 different.
- Before the planner was fixed, 86 of 180,000 differed.
- Old evaluator against new, sorted and unsorted: 89,597 answers equal, 0 different.
- Two merged graphs that share statements against one graph with both: 0 of 89,597 differ. Before: 15,188.
- 1,325 queries and 175 updates from the suites, printed by the published fork and by this one: 4 differ, all of
  them queries W3C says to accept or reject and the old one did not.

Planning time, release build, old and new: 50 patterns about one subject 75,958 and 314 us; a chain of 50 patterns
7,160 and 187 us; 50 OPTIONALs 77,835 and 191 us. Small queries plan a little slower: 5 BINDs 3.4 and 6.9 us, 5
UNIONs 12.2 and 16.0 us.

### SHACL 1.2, first scores

Rudof `de6cbe12`. Command: `shacl_core_suite <suite>/tests/core` and `--sparql <suite>/tests/sparql`.

Core, 162 approved tests:

- Verdict wrong (31): `misc/` deactivated-003, severity-004, -005; `node/` closed-003, -004, in-003,
  maxListLength-001, memberShape-001, minListLength-001, nodeKind-002, rootClass-001, uniqueMembers-001,
  uniqueValuesFor-001, -002, -003, -005, -006, xone-003; `property/` maxListLength-001, memberShape-001,
  minListLength-001, nodeKind-002, rootClass-001, singleLine-001, someValue-001, -002, uniqueMembers-001;
  `targets/` shape-001, targetClassImplicit-002, targetWhere-001; `validation-reports/` conformance-disallows-001.
- Verdict right, report wrong (12): `misc/` message-002, -003, severity-003, -006; `property/` class-002,
  closed-001, defaultValue-001, reifierShape-001, -002, -003, uniqueLang-003, values-001.
- Error (6): `node/` datatype-003; `property/` datatype-004, disjoint-002, equals-002, lessThan-003,
  lessThanOrEquals-002.
- Not approved, not run (11): `misc/` condition-001 to -011.

SPARQL, 98 approved tests:

- Error (12): `functions/` blankNodeArgument-001, instanceCount-example, langLabelCount-example,
  singleInstanceOf-001, spacedConcat-example; `node/` deactivated-select-001, prefixes-002, -003, -004;
  `pre-binding/` pre-binding-009; `scope-interactions/` admission-hidden-prebound-subquery-draft,
  admission-local-values-draft.
- Verdict wrong (2): `property/` property-select-001; `targets/` targetNode-select-001.
- Verdict right, report wrong or not comparable (4): `node/` sparql-001; `property/` property-select-002,
  property-sparqlExpr-001; `scope-interactions/` quoted-focus-optional.
- Not approved, not run (2): `node/` condition-failure-001, -002.
