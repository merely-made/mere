# Standards and scale plan receipts

Run evidence for the [standards and scale plan](../../mere_docs/implementation_strategy/2026-12-22_standards_scale_plan.md).
Earlier raw logs stay on T-PC under `Code/testing/standards/`. The S16 and L18 logs are on
Y-PC under `Code/testing/mere/standards/l18/`.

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

## 2026-12-23: S6

Rudof fork `mark-ik/rudof` `29ffdf4e`, Oxigraph fork `a1a44768`, Mere on `ed8fac8ca` with a fresh resolve, Linux
x86_64, rustc 1.99.1, debug builds. `shacl_core_suite` is the example of `mere-shacl`.

| Command, with `data-shapes` at `e79670afeeff` | Verdict (pass / fail / skip) | Report graph |
|---|---|---|
| `shacl_core_suite --edition 1.0 data-shapes-test-suite/tests/core` | 98 / 0 / 0 | 98 / 0 / 0 |
| `shacl_core_suite --edition 1.0 --sparql data-shapes-test-suite/tests/sparql` | 22 / 0 / 0 | 15 / 0 / 7 |
| `shacl_core_suite shacl12-test-suite/tests/core` | 162 / 0 / 11 | 162 / 0 / 11 |
| `shacl_core_suite --sparql shacl12-test-suite/tests/sparql` | 98 / 0 / 2 | 87 / 0 / 13 |

A skipped verdict is a test that W3C hasn't approved. A report is skipped for those and for tests that expect a
failure. The text of each of the 18 expected failures was read: all come from the rule the test is about, except
in `pre-binding/unsupported-sparql-002`, where the undeclared prefix fails first.

| Check | Result |
|---|---|
| `cargo test --workspace` in Mere | 441 pass, 17 ignored |
| `cargo test -p mere-shacl --test inference_rules -- --include-ignored` | 41 cases pass, 7 refused |
| Rudof's own run of W3C's SHACL suites | 721 pass, none fail |
| Rudof's `shacl` and `rudof_rdf` tests | 301 and 342 pass |
| Graphshell `incipit-graph` and `graphshell-rdf-trail`, against this Mere | 550 and 6 pass |
| Graphshell `graphshell-host` with `pinned-shacl`, `mere-query` and `mere-host`, its SHACL and query tests | 7 pass |
| Turnstone `ed700a2e`, the library tests of claims, validation, linked queries and identity | 96 pass, 7 ignored |
| `w3c_conformance` (the command under 2026-12-22) | 14 of 14 test functions, 76 rows, none moved |
| `cargo check` of `mere` without default features, with `query`, with `data-integrity`, and of `mere` and `mere-shacl` for `wasm32-unknown-unknown` | clean |

Turnstone and `graphshell-host` ran on a tree that also held the start of S8, which gives page claims a new field;
Turnstone needed one line for that.

## 2026-12-23: S8

`rdfa.github.io` `b388107da890` and `microdata-rdf` `f4162846153d`, plain clones beside the others. Mere on
`7f5236fb2`, Linux x86_64, rustc 1.99.1, debug build.

```text
W3C_SUITES_DIR=<Code/crates> cargo test -p mere --features query --test page_markup -- --include-ignored --nocapture
```

RDFa 1.1, tests that pass. None fail or are skipped, and an empty cell has no tests.

| Manifest | HTML 5 | HTML 5, invalid | HTML 4 | XHTML 5 | XHTML 5, invalid | XHTML 1 | SVG | XML |
|---|---|---|---|---|---|---|---|---|
| `rdfa1.1` | 170 | 28 | 169 | 177 | 23 | 181 | 31 | 126 |
| `rdfa1.1-lite` | 54 | 2 | 34 | 56 | | 37 | 12 | 30 |
| `rdfa1.1-proc` | 4 | 1 | 4 | 4 | 1 | 5 | 5 | 5 |
| `rdfa1.1-role` | 3 | 4 | | 3 | 4 | 7 | | 6 |
| `rdfa1.1-vocab` | 6 | | 6 | 6 | | 6 | 6 | 6 |

A test's `ASK` query decides. The whole graph is compared with the test's Turtle as well, in 1,115 of the 1,222: the
rest expect an empty answer or a processor graph, or are 0280, 0281, 0282 and 0295, whose Turtle is wrong.
Microdata: 83 evaluation tests, graph for graph, and one negative syntax test.

| Check | Result |
|---|---|
| The page tests written by hand | 10 pass |
| `cargo test -p mere --features query --lib` | 113 pass, 1 ignored |
| `w3c_conformance` (the command under 2026-12-22) | 14 of 14 test functions, 76 rows, none moved |
| `cargo test --workspace` in Mere | 451 pass, 19 ignored |
| `cargo check` of `mere` without default features, with `query`, with `data-integrity`, and of `mere` and `mere-shacl` for `wasm32-unknown-unknown` | clean |
| Graphshell `1f020b37` on it: `incipit-graph`, `graphshell-rdf-trail`, and `graphshell-host` with `pinned-shacl,mere-query,mere-host` | 551 pass, 3 ignored; 6; 7 |
| Turnstone `36e87aee` on it: `cargo check --all-targets`, and the tests of kept pages | clean; 97 pass, 7 ignored |

Random pages, against `rudof_rdfa` and `rudof_microdata` of the fork `29ffdf4e`, 5,000 of each syntax:

- As first generated: 7,339 graphs equal and 2,464 different.
- After the corrections, with what was judged left out of the generator: 9,984 equal and 7 different. In the 7, two
  items share a third one and have different vocabularies; the specification states it once in each.
- With lists: 9,860 equal and 136 different, 133 of those in RDFa. With lists and links together: 9,260 equal and
  737 different. The seven smallest of each were read, and all come from the rule about lists in the plan's findings.
- On the remaining 3 to 9 pages of a run, Rudof's reader ends in an error.

What was left out: `head` and `body` with a type, a resource with a space, a prefix or vocabulary with a relative
address, a date and time without seconds, an unknown datatype, a link with only unknown terms, a language-tagged
type without a language, the order of attributes in `rdf:HTML`, and the namespaces in `rdf:XMLLiteral`.

Time to read real pages, release build, on a machine that was busy with other builds:

| Page | HTML parse | RDFa | JSON-LD | Microdata |
|---|---|---|---|---|
| RDFa's own test report, 7.2 MB with 50,896 elements that state something | 579 ms | 330 ms | 57 ms | 59 ms |
| A 6.0 MB page without linked data | | 44 ms | 70 ms | 56 ms |

## 2026-12-23: S3

Mere on `1bbe1ef93`, fork `mark-ik/oxigraph` `eb1ffd09`, Linux x86_64, rustc 1.99.1, debug build. The command under
2026-12-22 gives 84 rows. These moved, or are new:

| Row | Layer | Before (pass / fail / skip) | After |
|---|---|---|---|
| SPARQL 1.1 query evaluation | parser, indexed, engine | 244 / 0 / 3 | 247 / 0 / 0 |
| SPARQL 1.1 results, query evaluation | parser, indexed, engine | not run | 7 / 0 / 0 |
| SPARQL 1.1 results, CSV form | engine | not run | 4 / 0 / 0 |

At the engine layer each answer is written and read back: rows as JSON, XML and TSV, a yes or no as JSON and XML, a
graph as Turtle, N-Triples, TriG and N-Quads. Every one of them has to match the expected result.

All four CSV tests failed at first, because the columns of `SELECT *` came in alphabetical order. With the order of
the query, `csv01` and `csv02` still failed on the suite's own blank node labels, which the comparison now ignores.

| Check | Result |
|---|---|
| `cargo clippy --workspace --all-targets`, plain and with `mere/query` | clean of new warnings |
| `cargo test --workspace` in Mere | 469 pass, 19 ignored |
| `cargo test -p mere --features query` | 181 pass, 9 ignored |
| `cargo check` of the five feature and `wasm32-unknown-unknown` combinations under S8 | clean |
| The fork: `oxigraph-testsuite`; its library crates with all features, then default; `oxigraph` | 40 groups pass; 521 and 451 tests pass; 116 pass |
| Inker `354370e`, `gather` | 81 pass |
| Graphshell, moved to the new API: `incipit-graph`, `mere-view`, `graphshell-host`, `graphshell-rdf-trail`, `mere-cli` with and without peers | 551 pass, 3 ignored; 84; 7; 6; 5 and 3 |

## 2026-12-23: JSON-LD in HTML

The same run. `json-ld-api` `fd4f7eb41f67`, `tests/html-manifest.jsonld`: 50 of 50 at the engine, in the row `html`.

The first run gave 46. `tex01` is an XHTML page without a namespace, whose `script` elements have none either; they
count now. `tf001`, `tf002` and `tf004` expect `@graph` around a single node (plan, Findings).

## 2026-12-23: L2, L3 and L4

Eidetic `quadstore` 0.2.0 and Mere on `aaa29de05`, fork `mark-ik/oxigraph` `eb1ffd09`, Linux x86_64, rustc 1.100.0,
on Y-PC (i7-4510U, two cores).

```text
cargo test -p quadstore                       22 passed
cargo test -p quadstore --features parallel   22 passed
cargo test -p periplus                        88 passed
cargo test --workspace                        479 passed, 19 ignored
W3C_SUITES_DIR=<suites> cargo test -p mere --features query --test w3c_conformance --test page_markup \
  -- --include-ignored --nocapture            26 passed, every row as before
```

The W3C rows were compared one by one with those of main before the change. They came out the same again with a
loader that cuts its text every 40 bytes and passes on two statements at a time.

What the new tests compare:

- The sorted rows with a `BTreeSet`, over changes of one to 9,000 rows until nothing is left, and a copy made before
  each change with what was there then. The index after random edits with one built afresh, as in P4.
- `HashIndex` with a map from the standard library, also over hashes that begin alike or are the same.
- The packed terms with `oxrdf`'s, over generated terms of every kind.
- A load in parts of 300 bytes with one in a single piece: the statements, and the error for a text with a mistake
  at a random place.

Timings: `scale 1 5` twice, `scale --memory 1`, `scale --memory 5`, and `quads_apply` in turns with the old one, two
runs each. The tables are in the indexed dataset brief and in Eidetic's `2026-11-09_chartulary_g3_quads.md`.

## 2026-12-23: L5

Eidetic `quadstore` at `575b245`, fork `mark-ik/oxigraph` `3e46c554`, Mere on `fc1080db4`, Linux x86_64, rustc
1.100.0 for Mere and Eidetic and 1.99.1 for the fork, debug builds unless a line says otherwise.

| Check | Result |
|---|---|
| `cargo test --workspace` in Mere | 480 pass, 19 ignored |
| `cargo test -p mere --features query`; `cargo test -p mere --no-default-features --lib` | 191 pass, 9 ignored; 112 pass, 1 ignored |
| `w3c_conformance` and `page_markup` (the command under 2026-12-22, with both tests) | 26 of 26 test functions, 510 rows, none moved |
| `cargo check -p mere --features query --target wasm32-unknown-unknown`; with `data-integrity,identity,query` | clean |
| `quadstore`; with `parallel`; `periplus` | 24, 24 and 88 pass |
| The fork: `cargo check --workspace --all-targets`; its four query crates with all features; `cargo test -p oxigraph-testsuite` | clean; 145 pass; 40 groups pass |

Comparisons beyond the suites:

- 88,000 random queries in four mixes (seeds 1501, 1601 to 1603, 1701 to 1703), each unplanned and planned from no,
  exact and three kinds of random estimates: 0 different. `GROUP BY` followed by `VALUES` is in the mix since 1501.
- Without the fix for `GROUP BY` in a for loop, the new query of `lib/spareval/tests/plans.rs` fails.
- Plans: 30 queries, each with the chosen plan and about 26 others, release build, Y-PC. 1 million made-up
  statements: median 1.07 times the best plan, then 1.38, 1.58, 2.04 and 4.75 at worst. 2 million of dblp: median
  1.03, worst 1.59.
- Planning time, release build: 255 patterns about one subject 76 ms, a chain 6 ms, unions 10 ms, nested OPTIONALs
  117 ms, and 274 ms with products between them.

The times at 1, 5 and 10 million are in the brief (§1). Command: `scale 1 5`, `scale 10`, `scale --memory 10` and
`scale --file - 10` with the first 250 MB of dblp's `dblp.nt.gz`.

## 2026-12-23: L6

Eidetic `quadstore` at `eaf5202b`, fork `mark-ik/oxigraph` `2a208c38`, Mere on `8773695bd`, Linux x86_64, rustc
1.99.1 on T-PC and 1.100.0 on Y-PC, debug builds unless a line says otherwise.

| Check | Result |
|---|---|
| `cargo test --workspace` in Mere | 482 pass, 19 ignored |
| `cargo test -p mere --features query`; `cargo test -p mere --no-default-features --lib` | 193 pass, 9 ignored; 112 pass, 1 ignored |
| `w3c_conformance` and `page_markup` (the command under 2026-12-22, with both tests) | 26 of 26 test functions, none of the rows moved |
| `quadstore`; with `parallel`; `periplus`; `quadstore` for `wasm32-unknown-unknown` | 25, 25 and 88 pass; clean |
| The fork: `cargo check --workspace --all-targets`; its four query crates with all features; `cargo test -p oxigraph-testsuite` | clean; 169 pass; 40 groups pass |
| `spareval` without features, and with `sep-0006` alone | 75 and 78 pass |

Comparisons beyond the suites, each query unplanned and planned from no, exact and three kinds of random estimates:

- 40,000 random queries that count (seeds 4001 and 4101 to 4103), over a dataset that can count. One was different:
  it named a graph twice (plan, Findings). The rest also gave what the fork gave before it could count. As a control,
  all counts were made wrong, and 361 of the 16,000 queries of seed 4001 gave something else.
- 30,000 random queries of six mixes (seeds 5001 and 5002) with hash tables of at most 16 places, so that nearly each
  one is split: 0 different. The fork before the change differs in 6 of them, which name a graph twice.
- 96,000 random queries (seeds 2003 to 2006, 3001 and 3002) with the new sort, groups and joins: 0 different.

The times at 5 and 10 million, and the time between two looks at the token, are in the brief (§1). Commands:
`scale 10`, `scale --memory 10` and `scale --file - 10` with the first 250 MB of dblp's `dblp.nt.gz`, on T-PC; `scale 1 5`
on Y-PC.

## 2026-12-23: L8

Eidetic `eaf5202b`, fork `mark-ik/oxigraph` `2a208c38`, Mere on `c6cdcbd9c`, Graphshell on `bd3fbe12`, Linux x86_64,
rustc 1.99.1 on T-PC and 1.100.0 on Y-PC, debug builds unless a line says otherwise. Pushed as Mere `59dea6bee` and
Graphshell `22cae30c` and `3228c544`. Graphshell's tests ran again on the pushed Mere, with the same result.

| Check | Result |
|---|---|
| `cargo test --workspace` in Mere | 489 pass, 19 ignored |
| `cargo test -p mere --features query`; `cargo test -p mere --no-default-features --lib` | 200 pass, 9 ignored; 118 pass, 1 ignored |
| `w3c_conformance` and `page_markup` (the command under 2026-12-22, with both tests) | 26 of 26 test functions, none of the 509 rows moved |
| `cargo check -p mere --no-default-features --features query --target wasm32-unknown-unknown` | clean |
| Graphshell's `incipit-graph` with `query,fixtures`; `mere-view` with `query,front-canvas`; `mere-cli` | 554 pass, 3 ignored; 86 pass; 3 pass |
| Graphshell's `mere-cartography` with all features; `cargo check -p mere-resident --all-targets` | 844 passed, 25 ignored; clean. `physics_device` crashes on T-PC as it closes, after its three tests have passed: a thread still polls the device while the Vulkan validation layer is taken down. None of this change's code is in the trace |

Comparisons, each against an index built afresh after every step:

- 24 random sequences of 80 steps over Graphshell's map, with 26 kinds of edit: navigation, retraction, tags,
  classifications, statements between resources that no page shows, and pages that go. 1,631 refreshes read 4,087
  pages, 78 of them after a removal, and none was a rebuild.
- An index that got 2,048 new properties twelve times was built anew between one and five times, and stayed under
  32,768 terms.
- The numbers that several cores give to the terms are those of a single core, over pieces of three resources.

The times are in the brief (§1). Command: `adapter_scale 10000 100000` in Graphshell's `incipit-graph`, release, three
runs each before, after, and with `mere/parallel`. `mere query` counts 10 million statements of an N-Triples file in
4.3 s with 0.5 GB, where it took 15.5 s and 1.8 GB (T-PC, release, two runs each).

## 2026-12-24: S9

Mere `0d5a5e90a` with the change, Y-PC, rustc 1.100.0, debug builds. The examples are W3C's: the Recommendations "Data
Integrity EdDSA Cryptosuites v1.0" and "Data Integrity ECDSA Cryptosuites v1.0" of 15 May 2025, with the files that
they are built from in `w3c/vc-di-eddsa` `07cb4c5` and `w3c/vc-di-ecdsa` `ffa5f74`.

| Suite | Key | Examples | Result |
|---|---|---|---|
| `eddsa-rdfc-2022` | Ed25519 | alumni credential, employment credential | both verify |
| `eddsa-jcs-2022` | Ed25519 | alumni credential | verifies |
| `ecdsa-rdfc-2019` | P-256 | alumni credential, employment credential | both verify |
| `ecdsa-jcs-2019` | P-256 | alumni credential | verifies |
| `ecdsa-rdfc-2019` | P-384 | alumni credential, employment credential | refused by the kind of key |
| `ecdsa-jcs-2019` | P-384 | alumni credential | refused by the kind of key |

In the six that verify, the unsecured document, both canonical texts, both hashes and the signature equal the
published ones. W3C's proof sets and chains, `eddsa-rdfc-2022` with several keys, verify as well.

| Check | Result |
|---|---|
| `cargo test -p mere --features data-integrity --test data_integrity` | 25 pass |
| The unit tests of `identity` with the same feature | 25 pass |
| `cargo test -p mere --features data-integrity,query` | 251 pass, 9 ignored |
| `cargo test --workspace` | 489 pass, 19 ignored |
| `cargo check` of `mere` without default features, with `identity`, with `data-integrity`, and with `data-integrity,query` for `wasm32-unknown-unknown` | clean |
| `cargo test -p mere --features data-integrity,query` and `cargo test -p pandect`, on `939dd0fb9` | 251 pass, 10 ignored; 158 pass, 2 ignored |
| Turnstone's tests of kept signatures, the swatch, identity and validation, with the newest of everything else (T-PC) | 147 pass, 1 ignored |
| All of Turnstone's tests, at `4fba047f` with the new call (T-PC) | 1,861 pass, 12 ignored, 1 fails |

The one that fails is `retained_semantics_bounds_and_pointer_visibility_share_ancestor_clips`, a layout test. It fails at
`4fba047f` without the new call as well.

Rules of the check that were taken out one at a time, each with the tests of `identity` and `data_integrity`. At least
one test failed for each:

- a previous proof is checked; what JSON-LD drops is an error in the document, and in an earlier proof;
- the proof's options and the statements made of them agree; a proof's own context equals the document's;
- the end of a proof, its domain and its challenge; an unknown member of a proof;
- under JCS the document is signed without a context of its own that the proof does not have; a number that another
  processor would write differently;
- a `did:key` and a method of a document that have ended; a controller document with another id; a context inside of a
  method;
- a circle of proofs; two proofs with one id; a credential in a presentation that nobody signed and another party
  issued.

## 2026-12-24: JSON-LD framing

Y-PC, rustc 1.100.0, the crate `mere-jsonld`. Suite `json-ld-framing` `3bf782b`.

| Check | Result |
|---|---|
| W3C's framing tests | 90 of 90; `t0010` and `t0059` are skipped, because they are for JSON-LD 1.0 only |
| W3C's other JSON-LD operations, on the changed crate | expand 380, compact 245, flatten 55, fromRdf 53, as before |
| `cargo test -p mere-jsonld`, the tests of its own | 34 pass |

A result and the expected one are compared as JSON, without the order of arrays outside of `@list`, and once more after
both are expanded.

59 rules of framing were taken out one at a time, and a test failed for each. In the first round 18 went unnoticed.
One of them did nothing and is gone; nine new tests cover the others.

Time in a release build, for documents of books with two authors each and people who know each other. The answer has no
limit here. The machine was in use.

| Frame | 10,000 nodes | 100,000 nodes |
|---|---|---|
| (expand and flatten alone) | 0.17 s | 1.76 s |
| one book with its authors' names | 0.18 s | 2.38 s |
| the books of one year, authors only named | 0.29 s | 1.91 s |
| every book with its authors' names | 0.84 s | 4.89 s |
| every person with their books, by `@reverse` | 0.42 s | 4.74 s |
| everything, each node named where it is referred to | 0.37 s | 4.62 s |

## 2026-12-24: W3C's page tests over Genet's tree

T-PC, rustc 1.99.1, debug build. Mere's `page_markup` tests (Mere `59dea6bee`, the suites of S8), with the tree that
Genet's `StaticDocument` makes of a page, read through `graphshell_host::page_markup::PageTree` (Graphshell `3228c544`).
The harness is a crate outside of the repositories.

| How a page is read | RDFa | Microdata |
|---|---|---|
| By its type: HTML with the HTML parser, XHTML, SVG and XML with the XML parser | 1,222 of 1,222 | 84 of 84 |
| All with the HTML parser | 1,205 of 1,222 | 84 of 84 |

The 17 are 10 XML and 5 SVG pages, and `rdfa1.1/xhtml1/0113` and `rdfa1.1-proc/xhtml1/0236`. In 0113 the HTML parser
reads `<span/>` as a start tag, as HTML says. 0236 is not well-formed and wants an error for that, which only an XML
parser has.

## 2026-12-24: R1

Mere `59dea6bee` with the two new scripts, Y-PC, rustc 1.100.0, debug build, the suites of the baseline with
`rdfa.github.io` `b388107d` and `microdata-rdf` `f4162846`.

| Check | Result |
|---|---|
| `W3C_SUITES_DIR=<suites> python3 scripts/spec_results.py` | 24 results, each as the ledger has it |
| The same with `--check`, then with one number of the file changed | exit 0; exit 1, and it names the row |
| `python -m unittest test_spec_results` in `scripts` | 3 pass |
| The registry's own checks over the changed list: `authority validate`, `m12`, `m13`, `m14` | 635 specs and 792 claims are valid; 12, 5 and 4 pass. One of `m14` fails until this file is on Mere's main and fetched there |

## 2026-12-24: S7

Mere `2ea611a5a` with the change. Tests on Y-PC, rustc 1.100.0, debug builds; the large comparison and the times on
T-PC, rustc 1.99.1, release builds. Suite `rdf-tests` `3cbb83bd6`.

| Check | Result |
|---|---|
| W3C's tests of RDF 1.1's semantics, `rdf/rdf11/rdf-mt` | 48 of 48 |
| W3C's tests of RDF 1.2's semantics, `rdf/rdf12/rdf-semantics` | 29 of 29 |
| `python3 scripts/spec_results.py`, all 25 results | `rdf12-semantics` went from 12 to 77 of 77; the others are as before |
| The tests of `values`: 198 literals with their values and 291 texts that a datatype does not have, all written out, and four comparisons with `oxsdatatypes` over 4,000 random texts each | 10 pass |
| The tests of `entailment`, four of them comparisons with a slow second version | 35 pass |
| `rule_limits`: seven kinds of rules, each with every limit and with a stop at every check | 4 pass |
| `cargo test -p mere --features query` | 250 pass, 11 ignored |
| `cargo test --workspace` | 565 pass, 22 ignored |
| `cargo check -p mere --features query` for `wasm32-unknown-unknown` | clean |

The second version tries the rules of the specification one after the other, over every subset of a graph if it has
to. The graphs are random, 10,000 for each setting. A contradiction counts here only if none of its statements can be
left out.

| Recognized | Graphs without a contradiction | Contradictions of 1, 2, 3 … statements | Claims that follow | Claims that do not |
|---|---|---|---|---|
| Datatypes alone | 9,452 | 689 | 19,053 | 9,248 |
| RDF's words | 9,296 | 689, 167 | 18,772 | 9,049 |
| RDF Schema's words, few datatypes | 8,901 | 733, 289, 264, 114, 13 | 18,222 | 8,416 |
| RDF Schema's words | 7,293 | 1,645, 868, 876, 374, 64, 8 | 14,908 | 6,893 |

The rules of the search and of the claims were taken out one at a time, 106 of them, each with the tests of
`entailment`. A test fails for 94 of them; 24 of these had gone unnoticed at first and have an example now. Nine were
not needed, and are gone or simpler. Three change nothing that can be seen:

- the line that puts `rdf:_1` and the like under `rdfs:member`: the pack has a rule for these names as well;
- without RDF Schema, its words are not read. Reading them costs only time;
- a search that hits its limit ends the question about a claim. The part after it would hit the same limit.

Eight rules of the evaluator's limit and stop, and of what counts as given, were taken out too. A test fails for each.
Three went unnoticed at first. The example for one of these showed that the limit counted conclusions that were known
already, which it no longer does.

Times, for all contradictions, as the median of several runs. The machine was in use.

| Statements | Time | Found | Longest wait for a stop |
|---|---|---|---|
| 10 million, made up | 101 ms | 0 | 0.01 ms |
| The same, with ranges for its properties | 416 ms | 1 | 0.18 ms |
| dblp, its first 10 million | 101 ms | 0 | 0.01 ms |
| The same, with ranges for its properties | 156 ms | 1 | 0.19 ms |
| A vocabulary of 1,000 classes, 32,130 | 7.5 ms | 12 | 0.76 ms |
| 10,000 classes, 321,650 | 71 ms | 107 | 4.9 ms |
| 100,000 classes, 3,216,789 | 1.59 s | 977 | 173 ms |

## 2026-12-24: the text of a query

Oxigraph fork `40976799`, Mere on `6a81e74b0` with the two tests of this change, T-PC, rustc 1.99.1, debug builds.

| Check | Result |
|---|---|
| The fork's library crates, all features; `oxsdatatypes` and `oxrdf` with their defaults | 175 and 123 pass |
| `cargo test -p oxigraph-testsuite`, where each evaluation and update test also runs from its own written-out text | 40 groups pass |
| Mere: `cargo test --workspace`; `cargo test -p mere --lib --features query` | 566 pass, 22 ignored; 192 pass, 1 ignored |
| `scripts/spec_results.py` | no count moved |
| The pins of the RDFS and OWL 2 RL packs | hold |

- With the old texts, 14 of the 17 queries in the fork's `lib/spareval/tests/printing.rs` have other solutions, and 2 of
  W3C's update tests fail: `dawg-delete-with-02` and `-06`, whose `WITH` was written as `USING`.
- 144,000 random queries, seeds 1 to 8 in six kinds, as they are against their own text (Y-PC, release): 143,671 give
  the same solutions, 321 take too long, and 8 differ. All 8 have the one form that the fork's `UPSTREAM.md` names.

## 2026-12-28: S16 and L18 qualification

Y-PC, Mere `9f85453f8` plus the six reader edits, Oxigraph `d652c686` library and test
files via the local Cargo patch. A temporary index confirmed the candidate tree after excluding one
pre-existing `spareval` example and normalizing `UPSTREAM.md`. Rust 1.100.0. Logs are at
`~/Code/testing/mere/standards/l18` on Y-PC.

| Check | Observed result |
|---|---|
| Clippy for query-enabled Mere and workspace, wasm query and Data Integrity | All three exit 0 |
| Query-enabled Mere tests | 349 pass, 14 ignored |
| Workspace tests | 788 pass, 28 ignored |
| Standalone builds and feature combinations | 25 checks exit 0 |
| Tests without query and without parallel | 178 and 348 pass respectively |
| W3C counts | All 28 counts and suite revisions match the committed snapshot |
| Count script unit tests | 5 pass |
| T-PC fork gate from December 26 | Workspace check passes, test groups total 519 / 107 / 93 / 41 passes with zero failures |
| T-PC upstream differential | The same 114 failure IDs as the prior run, comprising 8 parser error, 105 optimizer and 1 SPARQL case |
| Broader JSON-LD differential, seed 14, 90,000 generator inputs | 68,660 accepted comparisons, 456,497 refusal comparisons, 12 differences |

Case 84179 was reproduced directly from a candidate library built on Y-PC. With the expanded term
`"d":"http://v/d"`, the source `{"@set":{"@graph":{"d":1}}}` produces one statement in a
blank-node named graph. Removing the `@set` puts the statement in the default graph, while
placing the graph object inside an array produces a named graph. The
[expansion algorithm](https://www.w3.org/TR/json-ld11-api/#expansion-algorithm) unwraps
`@set` and the [expand API](https://www.w3.org/TR/json-ld11-api/#dom-jsonldprocessor-expand)
then unwraps an isolated root `@graph`. The cached baseline library's dep-info points to
Oxigraph `79284b73`. A probe linked against that library reproduced the same graph placement for
all three inputs. Across the 12 minimized seed-14 cases, the two readers emitted the same quad
forms. The baseline additionally emitted errors in four cases, for an unknown sibling of
`@set` or unknown reverse properties.

Mark approved correcting the confirmed graph placement and rerunning qualification. The new
`root_graph_inside_a_set_stays_in_the_default_graph` test fails on `79284b73` and passes on
the correction. It checks direct and nested set wrappers, arrays inside and outside a set,
and distinct placement for the array and object forms. The fork's focused suite passed 15 tests.
The broader sweep also exposed the same default-graph issue through `@nest` and when expansion
drops a sibling property. Fork commit `c31e0e0f` covers those cases alongside the root set
and keeps named graphs under arrays, explicit identifiers, indexes and real sibling properties.

| Corrected fork check | Result |
|---|---|
| T-PC workspace check, rustc 1.99.1 | `cargo check --workspace --all-targets` exits 0 on `c31e0e0f`, tree `c4546f803ac23b01c64c5774662a49002a630a56`, with all nine pinned submodules |
| Focused expansion | 16 pass |
| Libraries (feature groups as in the T-PC gate) | 521 and 107 pass |
| Oxigraph with RDF 1.2 and no default features | 93 pass |
| Fork's own suites | 41 pass |
| Newest upstream fixtures as received | 123 failure IDs, including nine additional GeoSPARQL tests |
| Newest upstream fixtures with the fork's GeoSPARQL fixtures, matching the T-PC gate | The prior 114 failure IDs match exactly and GeoSPARQL passes |

The original run found 12, 7, 9 and 10 differences at seeds 14–17 (90,000 initial
documents per seed). Replaying all 38 minimized cases against `c31e0e0f` reconciled 30.
Two remaining mismatches, seed 16 case 15142 and seed 17 case 36460, came from the
comparison harness removing only one layer of lists from expanded graph contents. Testing the
same nodes in explicitly written graph objects agreed with the corrected reader, including
the named graphs. The other six replay discrepancies concern empty nested nodes, colliding
reverse keywords and value objects with more than one type. The replay logs preserve both outputs.

The rebuilt release comparison exposed two dropped reverse edges on `c31e0e0f`,
seed 63 case 9912 and seed 65 case 8455. The check that a reverse map was empty
used the type-scoped context, while the reader used the previous context. Commit
`a8427985` uses that previous context in both places and adds a regression for
each case. The focused fork suite passed 17 tests. The failed sweep and interrupted
Mere gate remain in `release-fixed` and `fixed`. The final reruns use separate logs.

On `a8427985`, the Y-PC fork's full test invocations passed 522, 107, 93 and 41 tests or
suite groups. The matched upstream suite again returned exactly the 114 prior failures.
T-PC's workspace-and-all-targets check passed on tree
`0bfb93f52b717afbed97a7cd1e27e6d37d46819d`. The optimized Mere reader test binary
(SHA-256 beginning `44d67952`) passed all 102 seeds from 59 to 160 on T-PC, at 10,000 inputs per seed.
Across the inputs and their reductions, the reader and expansion matched 999,243 accepted
comparisons (1,407,479 statements) and 3,556,334 refusals. This includes both previously failing seeds.

The local Mere gate against `a8427985` and Mere base `9f85453f8` passed both Clippy
runs and the wasm check, 349 query-enabled tests and 788 workspace tests, with 14 and 28
ignored respectively. All 25 standalone checks passed. Reduced-feature runs passed 178
without query and 348 without parallel. All 28 counts and pinned suite revisions matched
the committed snapshot. The checkout then fast-forwarded to `973806f`, which adds the
separately committed Pandect machine-joining changes.

With Pandect's `personal-sync` feature enabled, all three shared-key tests passed on
`973806f`. An earlier invocation without the feature selected zero tests.

The long broad reevaluation of `a8427985` returned 1, 2, 4 and 3 differences at seeds
14–17. Seeds 16 case 53482 and 17 case 86665 both exposed a language-only sibling with
an unknown key still affecting graph placement. The fix in `c1be08b1` tests unknown
siblings, an ordinary null-valued sibling, and controls for a real sibling statement and an invalid language value. Both minimized cases
now give the same default graph as independent expansion. The 17 focused tests and the
fork suite invocations pass, and the matched upstream comparison has the same 114 failure IDs.

Seed 17 exposed the same issue when the sibling uses a graph container. Commit
`5134b9c3` drops the language-only value before graph, list or set wrapping. A language
map still handles its key as a language. A regression covers the exact graph case,
and the independent expansion agrees on the default-graph statement. The fork's
focused suite passed 18 tests, and the matched upstream comparison retained the
same 114 failure IDs.

L17 ran on `973806f` with fork `5134b9c3` in release mode. Both seed 41 and seed 42
passed 100,000 texts per feature set. The one-core and parallel counts and cut totals matched
for each seed: 40,480 accepted texts and 615,867 cuts at seed 41, 40,501 and 613,264 at seed 42.

Commit `7a813cd6` moves the graph-placement tests to a 94-line submodule and leaves their
parent at 519 lines. The diff touches only the two test files. The reader library source tree
has the same object ID (`a03fbd2020fbc32c7e25b982cfeeeed5f3e7aa2a`), so the release
reader, L17 and broad comparisons carry over from `5134b9c3`. Fork checks on the
test-only successor passed groups of 523, 107, 93 and 41 tests. The matched fixture run
gave the same 114 failure IDs. The raw upstream fixture run gave those same 114 plus the
nine GeoSPARQL IDs listed in `fork-test-module/raw/additional.ids`.

The four broad sweeps on the final library returned the following results. Each row begins
with 90,000 inputs and then reduces refused documents.

| Seed | Accepted comparisons | Statements | Matched refusals | Differences |
|---|---:|---:|---:|---:|
| 14 | 68,671 | 52,179 | 456,457 | 1 |
| 15 | 68,774 | 51,710 | 457,239 | 2 |
| 16 | 68,909 | 51,746 | 457,539 | 3 |
| 17 | 68,796 | 51,710 | 457,253 | 2 |

The minimized differences match the eight cases catalogued above. The two apparent losses
in named graphs stem from the harness leaving a nested list wrapper in the expanded input.
The explicit graph controls yield the same statements and graph names as the corrected
reader in both cases. The other cases concern an extra blank-node edge (14:47710), typed
values that the expanded-input reader refuses (15:24470, 15:5998, 17:75457), a reverse
keyword collision (16:54222), and a value object refused by the original-input reader
(16:6952). The prior reader also emits the extra edge, accepts the reverse-keyword case,
and refuses the last value-object case. Both original nested-list inputs panicked on that
prior reader. Raw and minimized outputs are kept under `odd-fixed-v4`.

T-PC's all-targets workspace check exited zero on the test-only commit `7a813cd6`
and tree `0bf40e3f6407bd3917b2b4465812c4eee7ac8e36`. The transferred release reader
against its identical library source (`5134b9c3`, binary SHA-256 beginning `b12aba17`)
passed every seed from 59 to 160. The 102 logs report 999,243 accepted comparisons,
1,407,479 statements and 3,556,334 matched refusals including reductions.

The complete local Mere gate on `973806f` with the `7a813cd6` fork passed both Clippy
runs and wasm, 349 query-enabled tests, 788 workspace tests, 25 standalone checks,
178 tests without query and 348 without parallel. All 28 W3C counts and suite revisions
matched. The grant tests and the embedded rule digest check passed. These logs are in
`fixed-v4`.

The Y-PC release timings use `loads_l17` and `loads` in alternating order on warm files.
The old binary's SHA-256 begins `5f92de1c` and the new binary's begins `9e1ba5d1`.
The raw runs and the extracted table are in `release-fixed-v4/loads.out` and
`release-fixed-v4/timings.md`. The [indexed dataset brief](../../mere_docs/technical_architecture/2026-11-09_indexed_dataset_brief.md#2026-12-28-the-json-ld-expansion-rewrite-standards-and-scale-plan-l18)
has the nine matched statement counts, times and peak resident memory figures.

The combined all-library invocation enabled the `custom-now` feature of `oxsdatatypes`
and could not link `spareval`. The two library invocations in the original gate avoid that
feature combination. Both attempts are retained.

After the exact fork gates passed, `mark-ik/oxigraph` branch `mark-ik/0.5` advanced from `79284b73`
to `7a813cd6c50094f69d6f9553663f8316312b4aab`. A full `cargo update` in the Y-PC Mere
worktree at `973806f` then resolved all ten Oxigraph crates to that published revision.
Both the lock and Cargo metadata were checked. Dramatis resolved to `d286acc1`, Eidetic to
`a52b0a1a` and Murm to `27698c43`. Rudof stayed at `b34cde49` and Willow at `a045a424`.
The update and resolve evidence is in `published/`.

The unpatched Y-PC gate on that resolution passed both Clippy runs, wasm, 349 query tests
(14 ignored), 788 workspace tests (28 ignored), all 25 standalone checks, 178 tests without
query and 348 without parallel. All 28 W3C counts and suite revisions matched. The request
grant tests and the embedded rule digest check passed. `published/gate.out` and the per-command
logs record the results. The lock SHA-256 before and after the gate was
`c7cd64aca61d830d50639f89492016fda92c34cdde6a2f2e06ad9b2f035d8831`.

Mere's main advanced to `57c5979` during the gate. The two added Pandect files are only built
with `personal-sync`, which the default gate does not enable. After the fast-forward,
Pandect's locked `personal-sync` library suite passed 183 tests with one ignored. The lock
checksum stayed the same. See `published/pandect-personal-sync-57c5979.log`.

## 2026-12-26: L17

Mere on `f87123a11` with L17, Eidetic `e9ecb37f`, fork `mark-ik/oxigraph` `79284b73`, rustc 1.100.0. T-PC and Y-PC are
Linux x64. Debug builds unless it says otherwise.

| Check | Result |
|---|---|
| Random JSON-LD texts, with and without mistakes, in pieces of any size and as a whole (`pieces/tests/items.rs`), release: 100,000 for each of the seeds 31 to 40 on T-PC, and for the seeds 41 and 42 on Y-PC, without `parallel` and with it | the same statements, numbers of the terms and first errors |
| The same for Turtle and TriG and for RDF/XML, seeds 41 and 42, Y-PC | the same |
| The parts taken out one at a time: 45, T-PC | all noticed |
| Mere, Y-PC: clippy, `wasm32-unknown-unknown`, all tests of the workspace, with and without `query` | clippy twice and wasm32 without an error; 348 (with `query`) and 785 passed, 0 failed |
| Mere's own tests on one core, without `query` and with it | 178 and 348 passed, 0 failed |
| Each library crate by itself, `mere` with nine sets of its features, also on wasm32 | no error |
| `scripts/spec_results.py` | all 28 as before |

- The whole gate ran before the last correction, of the pieces that were lost when the keys behind the items were
  wrong. Before it, one random text failed on one core. The checks by crate and by feature, the random texts of the
  seeds 41 and 42, and all tests of `mere` and `pandect` ran after it.
- The times are in the indexed dataset brief, §1.

## 2026-12-26: L14 and L15

Mere on `10936877d` with L14 and L15, Eidetic `e9ecb37f`, fork `mark-ik/oxigraph` `79284b73`, rustc 1.100.0. T-PC and
Y-PC are Linux x64. Debug builds unless it says otherwise. "Before" is Mere `10936877d`.

| Check | Result |
|---|---|
| `mere-rdfc` before and after over 100,000 random datasets of few statements and many blank nodes, T-PC, release | the same text, names and refusals: 4,240 are refused, 42,517 need Hash N-Degree Quads, 7,087 of them more than 20 permutations |
| All texts of 992,764 made-up statements and of 1,957,900 of dblp before and after, Y-PC, release | the same hashes |
| One core against many: the lines of random terms (`lines_tests.rs`), and random datasets in all eight formats (`serialize_tests.rs`) | the same |
| The parts taken out one at a time: 78 of `mere-rdfc` on T-PC, 29 of the writers and of what `mere` has of the canonical form on Y-PC | all noticed that can change an answer. One of the 78 and four of the 29 change only the work, and three of the 29 went unnoticed at first and have tests now |
| Mere, Y-PC: clippy, `wasm32-unknown-unknown`, all tests of the workspace, with and without `query` | clippy twice and wasm32 without an error; 339 (with `query`) and 776 passed, 0 failed |
| Mere's own tests without `parallel` | 389 passed, 0 failed |
| `mere-rdfc` alone, without `parallel` and with it | 17 and 17 passed, 0 failed |
| `scripts/spec_results.py` | all 28 as before, RDFC-1.0 with 86 of 86 |

- The hashes, 64 bits over each text: made-up statements canonical `9e7121e5bf7484e2`, N-Quads `1f52f7382db64414`,
  TriG `48682962c2b84edc`, streamed JSON-LD `24e797c8a56954da`; dblp canonical `e55efae1ffbbfc47`, N-Quads
  `e41a7c5ee801b433`, TriG and Turtle `4d1953b962bcd563`, streamed JSON-LD `efa57c1d82b26b9c`, RDF/XML
  `ffd0aa88dca93458`. The canonical lines taken piece by piece have the hash of the whole text.
- W3C's poisoned graph `test074` is refused with the same error as before, after 0.11 s instead of 0.29 s.
- The random datasets leave out names that no reader accepts, such as `urn:a b>`: `oxrdf` hashes them without the
  escapes of the canonical form.
- The times are in the indexed dataset brief, §1.

## 2026-12-26: L13

Mere on `5437cf1cd` with L13, Eidetic on `82378fd30` with quadstore 0.3.0, fork `mark-ik/oxigraph` `79284b73`, rustc
1.100.0. T-PC and Y-PC are Linux x64. Debug builds unless it says otherwise. "Before" is Mere `6649f5de2`.

| Check | Result |
|---|---|
| All derived quads with their rules and the held premises of their proofs, before and after, release: RDFS and OWL 2 RL over dblp (T-PC, 4,911,798 statements; Y-PC, 1,957,900) and over 999,969 made-up statements (both) | the same digests, over 17.9 million derived quads with 34.9 million premises on T-PC |
| The slow evaluator of 2026-12-22 against this one, for random graphs, with one edit after the other, also in several graphs (`rule_reference_agreement`) | 11 tests passed |
| One core against many, with pieces of 1 to 30 rows, limits and edits (`pieces_tests.rs`) | the same facts, in the same order |
| The parts taken out one at a time: 160 of Mere, 109 of the quadstore, T-PC and Y-PC | all noticed that can change an answer. Nineteen of Mere's went unnoticed at first and have tests now. Ten of its others and twelve of the quadstore's change only the work or the space |
| Mere, Y-PC: clippy, `wasm32-unknown-unknown`, all tests of the workspace, with and without `query` | clippy twice and wasm32 without an error; 336 (with `query`) and 766 passed, 0 failed |
| Mere's own tests without `parallel` | 240 passed, 0 failed |
| `scripts/spec_results.py` | all 28 as before |
| The quadstore, with `parallel` and without | 34 and 34 passed, 0 failed |
| Those who use it in Eidetic, `periplus` and `chartulary` | 88 passed, 0 failed |
| `quads_apply` with 0.2.0 and 0.3.0, Y-PC, release, four runs by turns | the same times, but for the count of one predicate's quads (22 and 25 µs) |

- The digests, 64 bits over the texts of all derived quads with their proofs, in order: made-up statements RDFS
  `28f5e1f86a5b4902`, OWL `2a347a556ed6048c`; dblp on T-PC RDFS `3d0ca5bc4ce3d9c9`, OWL `ff7686d961d14537`; dblp on Y-PC
  RDFS `84d45dacf961a9f9`, OWL `81ea68c37310e373`.
- Three things were wrong in between. After a withdrawal the rows of facts that were gone stayed in the evaluator's
  look-up table, and each made later edits a little slower. And a search on one core that finds nothing has to ask now
  and then whether it should stop, which no test looked at. In an edit, `BNODE()` could give a new node the name of one
  that the same edit brings. Mere had that before too.
- The tests are beside the code, in `rules/evaluate/*_tests.rs`, and in `tests/{derived_facts,rule_limits,
  rule_reference_agreement,rdfs_pack,owl2rl_pack}.rs`.
- The times are in the indexed dataset brief, §1, and those of edits in the rule evaluator plan.

## 2026-12-26: S13, S14 and S15

Mere on `6649f5de2` with L16 and these, fork `mark-ik/oxigraph` `79284b73`, rudof fork `b34cde49`, rustc 1.100.0, Y-PC
(Linux x64), debug builds. The suites are `rdf-tests` `3cbb83bd6d32`, `data-shapes` `e79670afeeff` and `json-ld-api`
`fd4f7eb41f67`.

| Check | Result |
|---|---|
| SPARQL 1.0's syntax tests, by the parser | 199 of 199 |
| SPARQL 1.0's tests with answers, by the parser's dataset, Mere's index and the engine | 285 of 285 at each |
| SPARQL 1.1 and 1.2 with the corrected harness | 247 and 65 with answers and the others as before |
| SHACL 1.2 Node Expressions | 284 of 284: 276 expressions and 8 validations |
| JSON-LD's remote documents, by the engine | 18 of 18, 3 of which must be refused |
| `scripts/spec_results.py` | 28 standards. `sparql12-query` has 1,105 of 1,105 (was 621), `json-ld11-api` 1,256 of 1,258 (was 1,238), `shacl12-node-expr` is new, and the 25 others are as before |

- On the first run seven of SPARQL 1.0's tests with several files failed, and one of the node expressions. All eight
  were the harness's: files shared their blank nodes, and `"00"^^xsd:decimal` was not taken for `0`.
- The two JSON-LD tests that fail are the ones of before.
- The gate of Mere over all of it is under L16.

## 2026-12-26: L16

Mere on `6649f5de2` with L16 and S13 to S15, fork `mark-ik/oxigraph` `79284b73`, rustc 1.100.0. T-PC and Y-PC are
Linux x64. Debug builds unless it says otherwise.

| Check | Result |
|---|---|
| Random documents over six random remote contexts that name each other, twelve to a store, Y-PC, release: against the reader before, which got the same limits and the correction of the crash. The statements and the errors are compared | 8,588,321, 0 different. In 51,679 more both readers stop at a limit |
| The parts of the shared store taken out one at a time, 28, Y-PC, and those of the limits, 14, T-PC | all noticed, five of them by tests that were written after a first run |
| Mere, Y-PC: clippy, `wasm32-unknown-unknown`, all tests of the workspace, with and without `query` | clippy twice and wasm32 without an error; 312 (with `query`) and 742 passed, 0 failed |
| `scripts/spec_results.py`: W3C's JSON-LD suite runs with one store for all of its cases | the 27 standards of before as before or, with S13 and S15, higher |
| The fork, T-PC: its library crates with all features; `oxsdatatypes`, `spargeo` and `sparql-smith`; `oxigraph`; W3C's and Oxigraph's own suites | 504, 107, 93 and 41 passed, 0 failed |
| Upstream's newest own tests (`a0f2b4d1`) over the fork | fail in the same 114 names as before |

- About half of the documents have an error somewhere, most often a term that is protected or an IRI that can't be
  resolved. Errors that come up together are compared without their order, because terms are looked at in none.
- The random documents found the two faults that the plan names. For the second, one of 2.9 million used up 12 GB.
- The tests are in the fork, in `lib/oxjsonld/tests/{context_cache,options}.rs` and `src/context_work.rs`, and in Mere
  beside the code and in `crates/graph/jsonld/tests/limits.rs`. The times are in the indexed dataset brief, §1.

## 2026-12-26: L12

Mere on `987f9a14c` with L12, fork `mark-ik/oxigraph` `94f3f1dc`, rustc 1.100.0. T-PC and Y-PC are Linux x64. Debug
builds unless it says otherwise.

| Check | Result |
|---|---|
| Random RDF/XML files, T-PC, release: read in pieces of 1 byte, of up to 60 and of 300, against one core. The statements, the numbers of the terms and the first error are compared, and each piece of a right file must be read alone | 400,000 (152,725 of them right), cut 1.8 million times, 0 different |
| The parts taken out one at a time, 38, Y-PC | all noticed |
| Mere, Y-PC: clippy, `wasm32-unknown-unknown`, all tests of the workspace, with and without `query` | clippy twice and wasm32 without an error; 305 (with `query`) and 733 passed, 0 failed |
| `scripts/spec_results.py` | all 27 as before |
| The fork's part, T-PC: the library crates with all features, `oxsdatatypes`, `spargeo` and `sparql-smith`; `-p oxigraph` with `rdf-12` alone; `-p oxigraph-testsuite` | 489, 107, 93 and 41 passed, 0 failed |
| Upstream's newest own tests (`a0f2b4d1`) over the fork | fail in the same 114 names as before |

- The first random files failed within three seconds: each piece begins with the text before the first element, so an
  `rdf:ID` on the outermost one was counted once for each piece. A file that names its outermost element is read by
  one core now. After that 400,000 files with the code of that day and the 400,000 above were the same.
- Of 41 parts taken out at first, 7 went unnoticed. Three weren't needed and are gone, and changed tests notice the
  others.
- The tests are in `dataset/load/pieces/tests/elements.rs`. The times are in the indexed dataset brief, §1.

## 2026-12-26: L11

Mere on `eac499a7e` with L11, fork `mark-ik/oxigraph` `2d861c24`, rustc 1.100.0. T-PC and Y-PC are Linux x64. Debug
builds unless it says otherwise.

| Check | Result |
|---|---|
| Random texts in Turtle and TriG, T-PC, release: read in pieces of 1 byte, of up to 60 and of 300, against one core. The statements, the numbers of the terms and the first error are compared, and each piece of a right text must be read alone | 400,000 (113,292 of them right), cut 8.1 million times, 0 different |
| The same for N-Triples and N-Quads | 400,000 (191,040 of them right), 0 different |
| The parts taken out one at a time, 126, Y-PC | all noticed |
| Mere, Y-PC: clippy, `wasm32-unknown-unknown`, all tests of the workspace, with and without `query` | clippy twice and wasm32 without an error; 301 (with `query`) and 729 passed, 0 failed |
| `scripts/spec_results.py` | all 27 as before |
| The fork's two corrections, T-PC: the library crates with all features, `oxsdatatypes`, `spargeo` and `sparql-smith`; `-p oxigraph` with `rdf-12` alone; `-p oxigraph-testsuite` | 488, 107, 93 and 41 passed, 0 failed |
| Upstream's newest own tests (`a0f2b4d1`) over the fork | fail in the same 114 names as before |

- Of 200,000 random texts before that, two were read as if they had another base: in `:a :b :.base<c>` the name ends
  with the colon, so the dot ends the statement and `base` is a directive. That is corrected, such places are 14
  times as frequent since then, and the counts above are of the code after it.
- The tests are in `dataset/load/tests.rs` and `dataset/load/pieces/tests.rs`. `SEED` and `PROPTEST_CASES` ask for
  other and for more texts.
- The times are in the indexed dataset brief, §1, from a program that loads each file and prints the time.

## 2026-12-26: L10

Fork `mark-ik/oxigraph` `c4e61423`, Mere on `b700e618d` with L10's new queries in `examples/scale`, rustc 1.100.0. O-PC
is Windows x64, T-PC and Y-PC are Linux x64. Debug builds unless it says otherwise. "Before" is the fork at `1c953bb8`.

| Check | Result |
|---|---|
| Random queries over values that are equal without being the same term, and of the older kinds, Y-PC, release: each planned in seven ways and without a plan, against the program before | 118,000, 175 refused or too long, 0 different |
| 51,000 of them again with tables and batches of one or two rows | 0 different |
| The parts taken out one at a time, 78, Y-PC | 48 noticed and 30 not. One of these changed nothing and is gone, the other 29 are noticed by new tests |
| The fork, T-PC: `cargo check --workspace --all-targets` | no errors |
| The fork's library crates with all features; `oxsdatatypes`, `spargeo` and `sparql-smith` | 488 and 107 passed, 0 failed |
| `cargo test -p oxigraph --no-default-features --features rdf-12`; `-p oxigraph-testsuite` | 93 and 41 passed, 0 failed |
| Upstream's newest own tests (`a0f2b4d1`) | 6 of 9 suites pass, now also the one for reading on after an error. In the other three 114 tests fail, by name the same as before: the words of 8 messages, 105 forms of plans, and the update that upstream made an operation of its own |
| Random files of TriG and N3 with broken statements, T-PC, release | 620,000, 380,654 of them with errors, 0 read wrong. Before, 7,973 of 20,000 were |
| Mere, T-PC: clippy, `wasm32-unknown-unknown`, all tests of the workspace, with and without `query` | clippy twice and wasm32 without an error; 296 (with `query`) and 724 passed, 0 failed |
| `scripts/spec_results.py` | all 27 as before |

- Answers differed only where a `LIMIT` cuts through rows that sort alike. Without such queries none did.
- The tests are `equal_values`, `plans` and `errors` of `spareval`, and `known_values` and `estimates` of `sparopt`.
- The times are in the indexed dataset brief, §1, from `examples/scale` on Y-PC.

## 2026-12-25: S12

Fork `mark-ik/oxigraph` `1c953bb8`, Mere on `a16a3c413` with S12, rustc 1.100.0, Linux x86_64 (Y-PC, and T-PC for the
third row). Debug builds unless it says otherwise.

| Check | Result |
|---|---|
| Upstream's newest own tests (`a0f2b4d1`) over the fork before, `3dee8937` | 7 of 9 suites fail |
| The same over `1c953bb8` | 5 pass. The other four fail only in what is known: the words of 8 messages, how reading goes on after an error inside a graph of TriG and a formula of N3, 99 forms of plans, and one update that upstream made an operation of its own |
| The fork: `cargo check --workspace --all-targets` | no errors |
| The fork's library crates with all features | 465 and 107 tests pass |
| `cargo test -p oxigraph --no-default-features --features rdf-12`; `-p oxigraph-testsuite` | 93 and 41 pass |
| 36,000 random queries, release, each planned in five ways and without a plan | 35,923 the same, 77 refused or too long, 0 different |
| Mere: clippy, `wasm32-unknown-unknown`, all tests of the workspace, with and without `query` | no errors, 0 failed |
| `scripts/spec_results.py` | the counts of all 27 rows as before |

- Mere without its own part, `a16a3c413`, over the new fork: no errors, 0 failed, the same 27 counts.

## 2026-12-25: S11

Mere on `5845ae245` with S11, Rudof `b34cde49`, `shexTest` `1d0111787140`, `data-shapes` `e79670afeeff`, rustc
1.100.0. O-PC is Windows x64, T-PC and Y-PC are Linux x64. Debug builds unless it says otherwise.

| Check | Result |
|---|---|
| ShEx's suite through `mere-shex`: validation with the schemas as ShExC, and again as ShExJ | 1,309 of 1,309, twice |
| The two forms of a schema say the same; wrong texts and forbidden schemas are refused | 484 of 484; 105 of 105 and 19 of 19 |
| The suite by Rudof alone | 1,309, 484 and 105 pass, and 17 of 19 |
| All tests of `mere-shapes`, `mere-shex` and `mere-shacl`, W3C's and ShEx's suites included, Y-PC | 123 passed, 0 failed |
| `scripts/spec_results.py`, Y-PC | a new row, `shex` with 1,917 of 1,917, and the other 26 as before |
| Random schemas over random data against ShEx's definition, Y-PC, release | 20,000 cases, the same verdicts |
| One schema whose circle begins below a `NOT`, over random data | 20,000 cases, the same verdicts |
| Random schemas with `EXTENDS`, against Rudof's engine alone | 20,000 cases, the same verdicts |
| Rudof's engine against the draft's definition of `EXTENDS`, Y-PC | 40,000 cases, the same verdicts |
| ShEx's own schemas, changed at random, by the quick check and by Rudof's engine alone, O-PC | 157,000 schemas, 39,300 of them still with a verdict: the same from both |
| SHACL's random comparisons with more kinds of values, Y-PC, release | 20,000 cases, and 20,000 with shapes that refer to themselves: the same reports |
| The parts of `mere-shex` taken out one at a time, 213 | a test notices each but 10, which only save time or change nothing |
| `cargo clippy --all-targets`, and `cargo check` for `wasm32-unknown-unknown`, for the three crates | no errors |

- A changed schema has up to three words, signs or fields of its JSON left out, doubled, moved or exchanged for those
  of another schema of the suite. Of the 157,000, 107,200 could not be read, 4,700 were refused, and 5,800 no longer
  had the shape that is asked for.
- The run before that, 118,000 cases over Rudof `98cef198`, found one difference: a name that begins with a letter
  outside of ASCII ended the program (`5e4b8658`).
- The first time, 56 parts were taken out without any test that noticed. Ten of them only save time or change nothing.
  The others have a test now, or were not needed and are gone.
- The random schemas have up to four shapes with value sets, `AND`, `OR`, `NOT`, `CLOSED`, `EXTRA`, groups in groups,
  inclusions, inverse constraints, cardinalities, and references to each other, also in circles. The definition is a
  second, slow version: the greatest typing, for every way to divide the triples.
- The random comparisons ran over the finished code. The schemas changed at random and the parts taken out ran before
  its last parts: the sort, the loops over the values of one node, and the terms for Rudof. So did 30,000 more random
  cases of each kind, on T-PC.
- Rudof `b34cde49` by itself, on Y-PC: its tests for RDF, SHACL and ShEx pass, with the 721 checks of W3C's suites for
  SHACL, and so do clippy and the wasm check. `rudof_lib` compiles (T-PC).
- The times and the memory are in the indexed dataset brief, §1, from `examples/shex_scale` and
  `examples/shacl_scale` on Y-PC.

## 2026-12-25: L9

Mere on `b62f85ed2` with L9, Rudof `b91bd3a8`, `data-shapes` `e79670afeeff`. O-PC (Windows x64) and Y-PC with rustc
1.100.0, T-PC with 1.99.1. Debug builds unless it says otherwise.

| Check | Result |
|---|---|
| `cargo test --workspace`, O-PC | 657 passed, 0 failed, 26 ignored |
| `scripts/spec_results.py --check`, O-PC | the counts of all 26 rows as before |
| W3C's four suites for shapes, O-PC | 98 of 98, 22 verdicts with 15 reports, 162 of 162, 98 verdicts with 87 reports |
| Random shapes over random data, with the quick check and by Rudof alone, release | 100,000 cases, the same reports |
| The same with shapes that refer to themselves, Y-PC, release | 30,000 cases, the same reports |
| What the quick check leaves for Rudof, Y-PC, release | 110,246 of 169,748 nodes, and each is really wrong |
| Circular shapes against the fixpoint that defines them, release | 9,344 graphs of up to four nodes, and 30,000 random sets of up to 199 graphs with four to nine nodes: the same verdicts |
| The parts taken out one at a time, 154 of the quick check and 46 of the part for circles | a test notices each, or only time or memory changes |
| `cargo clippy --all-targets`, the same with `mere/query`, and `cargo check` for `wasm32-unknown-unknown` | no errors |

- 30,000 of the random cases ran over the finished code, on Y-PC. The others ran before its last parts.
- The first time, 16 parts were taken out without any test that noticed. Each has a test now.
- The times and the memory are in the indexed dataset brief, §1, from `examples/shacl_scale` on Y-PC.

## 2026-12-24: the shapes of packs

Mere with S10 and this change, Rudof `29ffdf4e`, `data-shapes` `e79670afeeff`, rustc 1.99.1 on T-PC, a debug build.

| Check | W3C's shapes for 1.0 | Ours for 1.2 |
|---|---|---|
| The 289 files of `core` and `sparql` in the 1.2 suite, each as a shapes graph | 13 refused | none refused, four warnings |
| Its 313 other files | not run | none refused |
| Wrong shapes: 144 in a table, and one for each of 52 parameters | not run | each refused by its own rule |
| Each line of the file taken out once | not run | a test notices it |

- The 13: `closed-003`, `closed-004`, `class-002`, `datatype-003`, `datatype-004`, `disjoint-002`, `equals-002`,
  `lessThan-003`, `lessThanOrEquals-002`, two `nodeKind-002`, `deactivated-select-001` and `targetNode-select-001`.
- The warnings are for an empty `sh:in` (`in-002`, `in-003`) and an empty `sh:xone` (`xone-002`, `xone-003`).
- Two rules about reifiers can't be said this way, and a pack can't hold a triple term. A path that contains itself
  and a wrong regular expression are refused when the shapes are read.

## 2026-12-24: S10

Mere on `0abb3b5ae` with S10, the Oxigraph fork at `3dee8937`, rustc 1.99.1 on T-PC and 1.100.0 on Y-PC, debug builds
unless it says otherwise, `rdf-tests` `3cbb83bd6d32`.

| Check | Result |
|---|---|
| `cargo test --workspace`, Y-PC | 606 passed, 0 failed, 25 ignored |
| W3C, `sparql11/service`, over the stand-in, in three formats for rows, with and without values sent | 7 of 7 |
| W3C, `sparql11/protocol`: W3C's own requests to the stand-in | 34 tests with 39 requests, answered as they say |
| The same operations as our client asks for them, each in three ways and three formats | 192 requests, the same answers |
| W3C, `sparql11/graph-store-protocol`: W3C's requests to the stand-in, then ours | 14 lists, 40 and 40 requests |
| 151 small queries: the variables whose values are sent, and how many rows come back | as the table says |
| Random queries with `SERVICE`, in steps and evaluated at once, T-PC, release | 995,415 agree. 236,898 of them sent values, 311,704 have rows. 18,209 more have no defined meaning and are left out |
| The rules taken out one at a time, T-PC: 41 about requests and 222 about queries | a test notices each |
| `scripts/spec_results.py`, T-PC | a new row, `sparql12-federated-query` with 7 of 7, and the other 25 as before |
| The fork with its two corrections: library crates, `oxsdatatypes` and `oxrdf`, its W3C suites | 177, 123 and 40 groups pass |

- The single tests record every request. A query that asks two servers, one of them without a grant, sends nothing.
  Values go only to a server whose grant names their variable, and blank nodes and unfit addresses never do.
- W3C's 14 wrong requests to a query server are refused by the stand-in. Our client has no words for 11 of them: two
  queries or updates in one request, a wrong or missing media type, an update by `GET`, a text that isn't UTF-8.
- The comparison evaluates the whole query with one evaluator that asks the stand-in without any grant. That is
  Oxigraph's own way with `SERVICE`. 2,171,109 more agreed over the code before the last parts that did nothing were
  taken out of it.
- The first time, 49 of 229 rules about queries were not noticed. Eight did nothing and are out of the code. The
  others have a test now.
- What the random queries and the single tests found before that: a row lost under `SILENT` when a server didn't
  answer; paths that begin at a number, and `BIND` in a clause with a variable of the query around it (both in the
  fork); a time limit that didn't count the waiting; and a `MINUS` inside of an `EXISTS`, checked too early.

## 2026-12-23: S8 in Graphshell and Turnstone

Graphshell `bd6ea7d2` and Turnstone `e2a34a14`, Linux x86_64, rustc 1.99.1, debug builds.

| Check | Result |
|---|---|
| `graphshell-host` with `page-markup,link-inspection`: the tests of both modules | 18 pass |
| `cargo check -p graphshell-host --no-default-features --features page-markup`, also for `wasm32-unknown-unknown` | clean |
| Turnstone's tests, all of them | 1,842 pass, 13 ignored |
| Turnstone's tests for the web build | 313 pass, 8 ignored |
| The tests around the change again, on the commit as pushed | 214 pass, 6 ignored |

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

## 2026-12-29: engine

T-PC, Linux x86_64, starting at Mere `6a9501e69`. The final resolution used
Oxigraph `7a813cd6`, Dramatis `d499ec1` and Rudof `b34cde49`. Logs are local
under `Code/testing/mere/standards/decisions/` on T-PC. The Insigne checks ran
on Y-PC. Its earlier stale resolution failed the commit check. Fresh resolution,
tests and hooks passed. This extends public-key reading, not signing.

- `disk-scale.log`: 120,000 distinct long objects in 249,737,780 input bytes,
  with the test process limited to 160 MiB of address space. The debug build
  and lookup took 122.105 s; reopening, hashing and checking the same result
  took 389 ms. In the final all-feature debug build, the same check took
  175.723 s and 347 ms (`disk-release.log`). No SPARQL sort or arbitrary answer size is promised to fit
  that limit. The ordinary tests compare answers with memory, change the source,
  base and dictionary order, cancel a build and replace incompatible data.
- `local-filter-c.log`: Pandect's four SPARQL Update tests passed, including
  two directory reopens and a corrupt filter. Hiding and showing leave the
  session files and graph revision unchanged. Other graphs and people keep
  seeing the assertion. Showing cannot revive a withdrawal.
- `engine-release.log`: the all-feature engine library ran 282 tests, plus
  24 Data Integrity, 3 disk, 33 federated and 9 RDFS tests. All nine examples
  match the W3C intermediate texts, hashes and signatures. A changed signature
  and an invalid compressed P-384 point are refused. All three pinned security
  contexts resolve offline and a changed document cannot replace them.
- RDFS 0.2.0 has 45 axioms and 20 rules. Its normalized rule multihash is
  `1e201735fe14797f422bb9a5faa5be07c753e605b98b45ebf408cc5c79acc9ca5fdc`,
  its pack pin `1e20efe5ba2ddb77bc5fd65b9264098a03a7589bcf371b4caf719793b41c14266e23`.
  The 0.1.0 offer and the OWL pack matched the pre-change generated bytes.
  The tests check explicit and implicit old pins, reject a damaged selection,
  and distinguish the two nested terms from the statements they describe.
- SHACL's two engines agree for positive cycles in both directions.
  A 6,000-call canonicalization completes by default and stops at an explicit
  4,000. The conformance run includes the W3C poison refusal.

After `cargo update`, `cargo test --workspace --no-fail-fast` passed 798 tests
and ignored 28. The additional feature-specific runs above overlap the workspace.
Standalone checks for the five standards crates, the engine without defaults,
the engine with query and Data Integrity on wasm32, Pandect on wasm32, and
Clippy over the all-feature engine targets completed. Clippy emitted warnings.
`scripts/spec_results.py --check` reproduced all 28 ledger rows, including
RDFC 86/86, JSON-LD API 1,256/1,258 and framing 90/90. This holds the existing
two toRdf failures; it does not claim every W3C test passes. An earlier
workspace run started before both packs were generated; its documentation
compile failed. The two later workspace runs passed it.

## 2026-12-29 Remaining conclusions

T-PC, Mere `e5805115a`. Correction to the earlier phrase “two toRdf failures”:
455 passes, zero failed comparisons and 13 skips. Eleven 1.0-only cases lie outside
the 1.1 denominator. `#te075` requires generalized predicates, which the RDF comparison
cannot read. `#ter04` requires a specific context loading error; the harness skipped
a refused context. Both are in 457 and in the larger API row. The separate expansion
comparison sets `#te122` aside (334 compared out of 335); it is not a third ledger miss.

- From `data-shapes` `e79670afeeff`, run the CONSTRUCT bodies of `same-order` and
  `SPARQLRule-focus-nodes-isolated` with the local `mere query`. Updating immediately
  produced 1/2 and 1/3 expected statements; reversing traversal changed which one.
  Reading one snapshot and merging the answers produced 2/2 and 3/3 in either order.
  This checks [visibility](https://www.w3.org/TR/shacl12-inference-rules/#rules-execution),
  not the entire rules engine. The second engine was inspected, not benchmarked.
- OWL positive conclusions: 11 of 27 reached. The 16 misses split 6/5/4/1 as in S7.
  For the functional-property case, give each of N subjects value x and each of N
  others value y on one functional property, and assert x different from y. The
  SPARQL join on those four premises matched 1, 10,000 and 1,000,000 ordered pairs
  at N = 1, 100 and 1,000. Binding one pair gave one match each. Removing the
  difference gave zero in all six checks. These are candidate counts, not timings
  or extra OWL passes.

## 2026-12-29 Test outcomes

Mere `c6593fbe7` plus the R1 reporting change, T-PC, Linux x64.
`cargo update` held Oxigraph `7a813cd6` and Rudof `b34cde49`.
`W3C_SUITES_DIR=$HOME/Code/crates python3 scripts/spec_results.py` and a second run
with `--check` covered the same 28 standards. All prior scopes, suite revisions, pass
counts and totals held. Twenty-four rows have only passes.

| Row | Pass / total | Failed | Unsupported | Outside profile | Untested |
|---|---:|---:|---:|---:|---:|
| JSON-LD toRdf | 455 / 457 | 0 | 1 | 0 | 1 |
| JSON-LD API (includes toRdf) | 1,256 / 1,258 | 0 | 1 | 0 | 1 |
| SHACL inference | 41 / 48 | 0 | 7 | 0 | 0 |
| OWL RL | 101 / 126 | 16 | 0 | 9 | 0 |

The 8 Python tests passed on T-PC and Y-PC. Y-PC compared the two files independently,
rejecting an outcome moved between categories at constant total, an altered pass count,
a missing field and a missing row. Its first run from copied scripts lacked the Git directory
for the suite locator; the repeat supplied that directory read-only.

Eidetic `b1706ba`, `paredros` 0.1.1, read and rewrote both 28-row files without loss.
Registry `5715486` used the published reader. Its 115 tests and 52 tests in the two
sub-workspaces passed after fresh resolutions, as did local artifact validation. A stale
`hodograph` and then `muniment` in separate untracked locks had blocked the previous
runs. The roadmap rendered all four non-perfect counts from the candidate. The site
also refused an inconsistent breakdown. These are local checks, not evidence of a Pages deploy.

## 2026-12-29 Generalized output, rule order and conclusions

D16 to D18, Mere on `316140dbc`. Y-PC used `Code/worktrees/mere-conclusions`
and T-PC `Code/repos/mere`. Both resolved afresh with `cargo update`, Oxigraph
`7a813cd6` and Rudof `b34cde49`. Logs under `Code/testing/mere/standards/decisions`
include `y-final-all.log` on Y-PC and `final-workspace.log` on T-PC.

- `mere-jsonld` with ignored suites: 335 expansion-to-RDF comparisons including
  `#te122`, 344 serialization and 842 compaction comparisons, zero disagreements.
  The same 335 ordinary graphs match the named-predicate projection of generalized output.
  `#te075` checks blank predicates by isomorphism and the empty ordinary result.
  `#ter04` requires a failed load from an offline source; a context absent from
  the cache instead asks the host. The 11 JSON-LD 1.0-only cases remain outside.
- `mere-shacl --test inference_rules` on data-shapes `e79670afeeff`: 48 pass, zero
  failures or unsupported cases. The first graph comparison passed while strict replay
  failed on `run-once-blank-node-feed` on both machines (`fresh-1a2a3a.log` on T-PC,
  `shacl-and-wasm.log` on Y-PC). After excluding parser-generated labels from the
  scheduled binding key, reversing both graphs and recompiling gives the exact same
  results. Separate tests swap rule names, reverse run-once versus repeating order,
  change input support, restore it, and abort replacement by cancellation. Repeating
  blank generation hits either configured limit without changing the source.
- `owl::owl2_rl_profile_cases` retained 73 consistency, 11 inconsistency, 6 negative
  and 11 positive passes. The 16 positive misses and nine outside remain in the
  126 observations. `OWL-CHECK` proved all 16 separately. Each support came from
  the selected read, sufficed alone, and lost its proof after removing a premise
  and rerunning the unchanged pack. All six negative goals stayed unproved.
  Separate tests cover unknown, unsupported, cancellation, work limit, joint
  witnesses, named-graph isolation and ordinary graph contents.
- Final Y-PC checks: all 29 independent crate and feature checks passed,
  including bare wasm32, query plus Data Integrity on wasm32 and all native
  features (`y-alone.log`). The engine with query passed 262 library tests
  and SHACL passed 65. `y-packs.log` adds the shape suite admission check,
  pack digests and rule limits. SPARQL RL admission: 212 syntax, 59 well-formedness
  and 21 stratification cases. T-PC evaluation: 66, 4 and 5 cases, all passing.
- T-PC `cargo test --workspace --no-fail-fast`: 807 passed, 29 ignored by
  default. The explicit W3C harness passed 21 tests with none ignored.
  `scripts/spec_results.py` regenerated 28 rows and `--check` agreed on rerun
  (`permute3.log` and `checked-28.log`). All denominators held. Only toRdf
  (457/457), JSON-LD API (1,258/1,258) and SHACL inference (48/48) changed;
  the two JSON-LD rows count the same two recovered cases. Y-PC independently
  checked all 28 and detected four altered category counts (`y-28-controls.log`).

## 2026-12-30. OWL profile recognition and bounded semantic checks

- T-PC and Y-PC, Mere base `99aea2b7f`. Same external W3C profile file and
  digest. The profile harness found 244/273 original labels and 273/273
  reviewed expectations. All 60 explicit negatives were read. See the
  per-axiom review in `tests/w3c_conformance/owl/extended.rs`. Both import
  tests ran. A missing import leaves a pending request rather than a result.
- Compared 50 input pairs across the two syntaxes. One conclusion also
  declares hasAunt in Functional Syntax; the remaining statements match.
  Horned OWL 7.1.0 independently read all 55 Functional Syntax inputs on
  Y-PC. Supplying the fixture's redefined owl prefix produced duplicate
  namespace bindings in its XML writer. Without a prefix map, 50 matched
  directly after discarding ontology declarations. The five n-ary equality
  and equivalence cases differed in pair selection and associated annotations.
  Mere produced the adjacent pairs of the supplied RDF graphs, consistent
  with [Mapping to RDF](https://www.w3.org/TR/owl2-mapping-to-rdf/).
- Direct 9/9, RDF-Based 5/5. The two annotations disappear from the Direct
  logical goals, never from RDF. Transitivity supports the repeated-property
  chain. Removing the constraint breaks each data clash. Signed zeros differ
  under datatype identity; 18 and 018 do not. Ordinary RL remains 101/126,
  additional proofs 16/16. No pack text, hash or W3C input changed.
- T-PC, local fork: `cells-w3-local1.log` records the generation and recheck
  of 33 named measurements, including every field other than the date of
  each of the 28 previous rows. The site reader at `ea522d1` read both
  versions in the local site build, and the four registry and roadmap suites
  passed 29 tests. The six counts occupy one OWL row. Logs and the Firefox
  capture are under `~/Code/testing/mere/standards/decisions`.

## 2026-12-30. Large results, local qualification

- T-PC, release build. Reused the 18 queries in `testing/standards/gaps/gaps.q`
  with ten million generated statements. First 100 in 192 µs including
  polling overhead. Two runs (cross product and path) stopped at 15 seconds.
  Largest interval 9.518 ms (MINUS). GROUP_CONCAT 6.524 ms, largest cell
  61,509,242 bytes. The first attempted fix still had 28.21 ms, then
  24.07 ms after sharing the token. Remembering the hash on index splits
  removed the remaining repeated scan. Separately cancelled all 18 from
  another thread after 40 ms: at most 147 µs to notice and 161 µs to the
  answer, not counting destruction. See `cells-timing-final1.log`.
- Fork base `7a813cd6`. Workspace and all targets checked. T-PC ran 765
  tests including the individual library feature sets and RDF-1.2 build.
  Strict spareval Clippy caught issues in the new integration test, then
  passed after correction and a rerun of the test. Against upstream
  `b3b209d7`, exactly the same 147 failing IDs on that base and this change
  (`ox-before.ids`, `cells-upstream-final.ids`). The older 114 were measured
  on an earlier suite. Neither number is the family's W3C count.
- Y-PC: 27 individual crate, feature and Wasm checks, plus 554 passes with
  query or parallelism disabled. T-PC: both Clippy configurations and
  10,000 L17 piece comparisons (seed 4459), followed by the workspace run.
  No generated lockfile or compiler output is part of the repository.

## 2026-12-30. Fresh resolution after publishing the evaluator

T-PC and Y-PC, same engine and harness blobs. Both full Cargo resolutions
selected `58002557` for all ten Oxigraph crates. The untracked lock SHA-256
was `d2c12a2a2c63f742df82ce60a5034a3a89c5f6d1e984fa6b32d97557b14704ed`
on both hosts before and after the checks.

- T-PC, `cells-public-gate1.log`: both Clippy runs passed with warnings.
  L17 passed 10,000 comparisons with seed 4459. Workspace: 816 passed,
  29 ignored. The explicit W3C run including ignored tests passed 21
  harness tests and repeated the 55 Horned comparisons. The scorecard
  recheck and eight script tests passed. All 28 previous measurements
  held apart from the date. The five additions are independently keyed.
- Y-PC, `cells-fresh-y1.log`: all 27 separate checks passed, including
  three Wasm configurations. Query enabled: 370 passed. Single-core
  with bundled contexts: 185 passed, and 369 with query enabled.
- The compatible roadmap reader at `ea522d1` deployed and served the
  earlier Mere file at `8b6e55192f` before the new measurements.

## 2026-12-30. Peer delivery and the published roadmap

- T-PC, Graphshell `b8907253`. Re-resolved both workspaces. The root does
  not depend on Mere. The host selected 13 Mere packages at `21ca2ba02`
  and ten Oxigraph packages at `58002557`. The client, contract, endpoint,
  query host and CLI runs passed 243 tests, including loopback WebRTC,
  old CBOR bytes, a reader ignoring an offer, tampering, grant changes
  and interruption. All 119 host library tests also passed, including
  the seven query tests already counted. See `cells-gs-fresh2.log` and
  `cells-host-full1.log`. The three Clippy and port boundary hooks passed.
- Y-PC, Turnstone `0c3285804e` with a fresh web resolution. Its 36 Graphshell,
  13 Mere and ten fork packages selected the revisions above. The default
  web build, including product and remote, passed both check and build
  for wasm32-unknown-unknown. T-PC verified the Wasm digest before running
  wasm-bindgen 0.2.129 and loading Turnstone's query page in Chromium 151.
- Two invitations over WebRTC, each serving three ordered rows from the
  CLI on T-PC. A 672,005-byte French literal and a 1,470,015-byte typed
  literal each arrived intact between the two short rows. Both runs
  preserved the unbound column. Watching the table during transfer showed
  no partial values. See `cells-web-fresh2.log` on Y-PC and
  `cells-web-rtc1.log` and `cells-web-rtc2.log` on T-PC.
- The [roadmap](https://merelyllc.com/roadmap/) build and deploy succeeded
  at `ea522d1` after refreshing the public measurements. Chromium found
  one OWL entry, all six counts and a source link to the
  [published file](https://github.com/merely-made/mere/blob/21ca2ba0299820377f7ee69ef9c8f6a590853efa/spec-results.toml).
  See `cells-roadmap-live1.log` and `owl-live.png` on T-PC.

## 2026-12-30 Oxigraph comparison and upstream review

T-PC, Mere `51c308430` (engine `21ca2ba02`), `mark-ik/0.5` at `58002557`.
The fork contains upstream 0.5 and tag `v0.5.14` (`7b54ff74`). Upstream
[main](https://github.com/oxigraph/oxigraph/tree/b3b209d73d7d600cc34ec31e77933054c92fb540)
is 0.6 development. Reviewed 22 commits since `a0f2b4d1`. A trial
`git merge-tree` reported 95 conflicted paths, 58 under `lib/`.
The comparison did not move a branch or change a dependency.

- Same 147 raw failures as `7a813cd6`. In Mere, a missing source on silent
  copy or move could withdraw a destination statement. An empty named
  destination could disappear. Duration scaling lacked 23 expected values
  in 34 rows. The nine malformed Turtle inputs were rejected: five wording
  differences, three also differing in units, one wrong line. Upstream
  `0742adaf`, `55aef1db` and the line counting change in `127ae67c` cover
  these behaviors. Of the seven and three library files touched by the first
  two commits, respectively, one each applied as-is with `git apply --check`.
- Of 136 optimizer failures, 86 stopped before planning on structured
  actions and 50 compared different plans. With data supplied, 29 of 136
  matched exactly and five more differed only in generated aggregate names.
  The other 102 need explanations and measurements. The 35 passing controls
  still matched. Replay used the same evaluator with optimization disabled,
  with separate SERVICE and function controls, not an independent engine.
- [Proposed benchmarks](https://github.com/oxigraph/oxigraph/pull/2186)
  at `eb819bc4`: Mere's indexed evaluator matched all 22 generated SELECT
  counts over 5,736 quads. Eighteen matched full unordered results including
  duplicates. For four unordered LIMIT queries, both choices were in the
  same eight-row result without LIMIT. This did not measure speed, run the
  13 BSBM queries or exercise the two RocksDB maintenance tasks.
- Additional controls outside the 147: proposals 2151 (`20ad755b`) and
  1981 (`af9eaba2`) exposed 15 differing path counts out of 30 and a false
  answer to the NaN comparison ASK. For 2086, invalid integer and double
  conditions left IF unbound. For 2183, both positive floating-point
  inputs at 2^63 became the largest signed 64-bit integer. The BNODE
  and COUNT(DISTINCT *) controls returned two nodes and one row respectively.
- In an isolated native datatype build, `adfb33a1` and `22143172` passed
  81 tests. From 2000-01-01, adding minus one month and two days rose from
  229 ns to 14,802 ns per call. Skipping cycles only for day magnitudes at
  least 146,097 restored 226 ns. Adding a month and 14,609,700 days fell
  from 1,435,551 ns to 240 ns with that guard. Medians of five batches;
  held, upstream and guarded runs agreed on 112 boundary inputs. The same
  native suite passed with the decimal part of `55aef1db` and the proposed
  cast and product patches (`b78eb9c9`, `429df78e`) layered in turn. These
  probes do not qualify the full evaluator or Wasm.
- Local evidence: T-PC `Code/testing/mere/standards/decisions/impact147/`,
  including `oxigraph-147.csv`, `run4.log`, `run5.log`, `controls2186.log`,
  `proposed.log` and `guard.log`. The W3C ledger is unchanged.

## 2026-12-30 Joint migration bases

- T-PC: Mere `c13e54631` resolves ten crates from Oxigraph `58002557` and
  twelve from Rudof `b34cde49`. The selected Oxigraph `b3b209d7` requires
  Rust 1.99. Both rustc 1.99.0 and working stable 1.100.0 are installed.
  Rust 1.99 family builds remain to be qualified.
- A `git merge-tree` simulation between published Rudof `b34cde49`
  and selected upstream `9c76d2b5` found 174 conflicted paths including
  169 Rust files and 134 paths under SHACL. Their common ancestor is
  `5b47bece`; 76 commits are unique to the fork and 99 to upstream.
  The older dirty Rudof checkout was not used as either input.
- Current main manifests from T-PC: Mere `c13e5463`, Graphshell `530f91b1`,
  Turnstone `7af98079`, Inker `92a08e1d`, Knot `e752d57d`, Cleromancy `6d591a1b`,
  Distillery `b7659fb2`, Isocosm `c84c4175`, merelyllc.com `ea522d16` and
  Woodshed `729195f8` contain 138 Oxigraph patch entries in 21 manifests.
  O-PC added Gemot `de5111d2` and Retinue `f8ea3677`, checked against
  origin, for 166 entries in 25 manifests across the twelve repositories.
  These are declarations, not a count of distinct resolved dependents.
- Of 39 direct requirements in five of those repositories plus nine in
  upstream Rudof, none matched the selected development versions. All 48
  matched when given the corresponding prerelease requirement, which also
  admitted the corresponding future stable version. Tested with `semver`
  1.0.28 against the actual manifests, not a Cargo build. Inker has two
  direct dependencies and no Oxigraph root patch.
- Embedded rule sources contain 17 and 20 RULE declarations for the two
  RDFS versions, and 91 for OWL 2 RL. This is a compatibility test inventory,
  not a measurement of changed digests.
- The selected Oxigraph includes `e8d88dd9` (RocksDB prefix bounds) and
  the merged duration and transfer work. Proposals 1981, 2086, 2151,
  2165, 2180 and 2183 were not ancestors of this base. The comparisons on
  the 0.5 evaluator above are not results on 0.6.

## 2026-12-30 Selected Oxigraph engine

T-PC. The local `mark-ik/0.6` worktree at upstream `b3b209d7` built on
Rust 1.99.0 with `cargo +1.99.0 build -p oxigraph --no-default-features --features rdf-12`.
These checks used its in-memory store before family patches, with query
optimization on and off. They do not qualify Mere on the new base.

- Upstream's graph transfer update retained the expected triple. Twelve
  combinations of COPY, MOVE, ADD, default and named destinations and
  SILENT on or off preserved both existing statements on missing source;
  only the silent forms succeeded.
- All 34 duration rows matched by datatype and value (23 bound). One
  decimal differed lexically: zero as `0` rather than `0.0`.
- W3C [bnode01](https://github.com/w3c/rdf-tests/blob/202a74eb81f47bcad13bbafdd37eba69c361c1c2/sparql/sparql11/functions/bnode01.rq)
  returned four rows but two distinct blank nodes rather than the six
  in the expected answer. Mere on `58002557` returned six on the same
  input. The anonymous pattern `[] <urn:p> []` over two triples yielded
  two distinct mappings rather than one on 0.6.
- Proposal 2151: 11 of 21 alternative-path counts and seven of nine
  negated-set counts differed. The explicit UNION returned two where
  the alternative returned one. NaN compared less than or equal to itself,
  malformed numeric conditions left IF unbound, and positive 2^63 became
  the largest signed 64-bit integer. These differences persisted with
  optimization off. Library diffs from 1981, 2086, 2147 and 2183 applied
  in a dry run; 2151 needed adaptation. None was applied to the worktree.
- `(1/3)*1.7` and sub-step decimal products were unbound. GROUP_CONCAT
  over an IRI and a number was unbound; explicit STR returned both.
  Five ASK queries with LIMIT, OFFSET, ORDER BY or GROUP BY and HAVING
  were rejected. Plain ASK and trailing VALUES worked; a nested SELECT
  with LIMIT 0 returned false.
- T-PC: `Code/testing/mere/standards/decisions/impact147/ox06/`,
  `complete.py`, `complete.rs`, `complete.log`, `bnode.py` and `bnode.log`.
  The earlier `controls.rs` still read the short case list. Only the
  complete run and separate W3C probe support the added controls.

## 2026-12-30 Oxigraph proposal checks

T-PC, Rust 1.99.0. Local `mark-ik/0.6` at `2cbc4c86`, code through
`e5a549e9`, on `b3b209d7`. No consumer switched. The fork's
`UPSTREAM.md` maps each local change to its source and explains retirement.

- Against the [unmodified base](#2026-12-30-selected-oxigraph-engine),
  both with and without optimization: zero of 21 alternative-path and
  zero of nine negated-set counts differed, down from 11 and seven.
  The anonymous-pattern count fell from two to one. Ordered NaN comparisons
  were false. Both positive 2^63 conversions were unbound; the negative
  bound survived. Three malformed numeric conditions chose the false arm.
  The product was 0.566666666666666666; a negative control truncated to
  -0.499999999999999999. Sub-step results were zero.
- Strict GROUP_CONCAT stayed unbound on mixed inputs, including after a
  string. Explicit STR worked. All five previously rejected ASK controls
  evaluated, including LIMIT 0 and grouping with HAVING. All 12 transfer
  controls and the original update passed. All 34 duration rows still
  agreed by value; the decimal zero spelling difference remains.
- `cargo +1.99.0 test -p oxigraph-testsuite --no-fail-fast`: 41 Rust
  suite tests passed (2 canonicalization, 9 Oxigraph, 19 parser, 3 Serd,
  8 SPARQL), with upstream's own exclusions unchanged. All five submodules
  used the selected gitlinks from existing fleet copies. The first run
  lacked the JSON-LD context fixture. The SPARQL-only no-default-features
  run passed seven suite tests. Running the mixed SPARQL manifest through
  the CLI gave 112/112 with RDF 1.2 and 108/112 without. The four failures
  without RDF 1.2 use triple terms, directional strings, SPARQL-star paths
  or a trailing reifier. All four new ASK and text-conversion controls
  passed in both configurations.
- All-feature library tests: 81 oxsdatatypes, 25 spareval, 5 sparopt,
  zero standalone spargebra tests. Separate invocations: a combined build
  activated oxsdatatypes' caller-supplied `custom-now` clock in spareval
  and could not link. Scoped format checks passed. Clippy with warnings
  denied passed for oxsdatatypes, spareval and spargebra, all targets and
  features, after two lexical-check lint fixes.
- Independent checks still fail. W3C bnode01 yielded two blank nodes
  instead of six on 0.6 despite the inherited suite passing. Mere on
  `58002557` yielded six. For two identical input rows, the pair
  `COUNT(DISTINCT *)`, `COUNT(DISTINCT BNODE("x"))` should be (1, 2).
  It was (1, 1) on 0.6 in both modes and (2, 2) on held Mere. Empty and
  space-containing labels produced zero bound nodes instead of two on 0.6.
  In N3, `<urn:g> <urn:says> { <urn:a> . } .` attributed the formula to
  `urn:a` instead of `urn:g`. The empty and full triple controls kept
  `urn:g`. The 0.5 correction is `bcba8a2e`.
- T-PC: `Code/testing/mere/standards/decisions/impact147/ox06/ports/`.
  See `allc.log`, `edition11c.log`, `earl11.txt`, `earl12.txt`,
  `datatypesb.log`, `queryc.log`, `fmtc.log`, `clippyc.log` and
  `qualified/{full,bnodeb,scope,n3}.log`. Initial failures retained.
  These checks do not replace the 28 Mere counts or joint qualification.

## 2026-12-30 Solution identity and migration controls

T-PC. D50 and D51 follow the [two wrong distinct counts](#2026-12-30-oxigraph-proposal-checks).
The following comparisons used local Oxigraph 0.6 on Rust 1.99.0 and
the previously built Mere libraries on the published 0.5 fork.

- D52: at `2cbc4c86`, adding the N3 fixture from `bcba8a2e` caused
  precisely one parser-suite failure, `n3_subject_alone`. With the
  parser correction in `df912e5c`, the three independent formulas all
  kept the outer subject. All 41 Rust tests in `oxigraph-testsuite`
  passed, and 9 oxttl library tests passed with all features. Scoped
  fmt and clippy (all features and targets, warnings denied) passed.
  The fork and ledger are local at `e775464e`. The suite still uses
  upstream's row-local blank-node comparison.
- D53: on upstream's three-quad `repeated-related-blank-nodes-in.nq`
  regression from `83f4a05d`, Mere's canonical bytes and Oxigraph's
  canonicalization suite both matched the expected N-Quads. This is
  one comparison, not a replacement for L14.
- Before the N3 port, 12 COUNT queries on the candidate's in-memory
  store, four per size, returned the expected counts. For 32, 128 and
  256 inputs per side, `sameTerm` joined 32, 128 and 256 rows. Numeric
  equality between integers and decimals, and equality of lower-cased
  names, each produced 1,024, 16,384 and 65,536 pairs before filtering.
  A simple count consumed every matching pattern row. These are measured
  intermediate row counts, not a timing comparison or a test of Mere's
  index on 0.6.
- On `<urn:s> <urn:p> "é😀" ! .`, both Turtle readers located the error
  at offset 25. The held reader reported column 22; the selected one
  reported byte column 26 (both one-based). The ASCII and CRLF controls
  agreed. The parallel loader currently stores a single column per place.
- Source inspection, not a validation run: Rudof `9c76d2b5` defaults
  `allow_service` to true. The validator tests exercise seven placements.
  `shacl/src/ir/schema.rs` records SERVICE only under `sparql`. The
  held fork's `ShaclEdition` appears on 46 lines under `shacl/src` at
  `b34cde49` and none at the selected revision. The held switch covers
  severity, pre-bound names, VALUES and subquery projection.
- T-PC: `Code/testing/mere/standards/decisions/impact147/ox06/`,
  `round5/{probe.py,selected.rs,held.rs,positions.txt,selected.log,held.log,before.log,after-n3.log}`
  and `ports/{n3all,n3unit,n3fmt,n3clippy}.log`.

## 2026-12-30 Reader and query probes

T-PC, local Oxigraph 0.6 candidate `e775464e`, held family libraries on
`58002557`. The 0.6 probes use Rust 1.99.0. The held probes use stable.
These checks precede any reader, parser-limit or custom-function port.

- The held fork's 18 supplemental JSON-LD expansion tests passed there.
  The selected reader passed three and failed 15, including all three
  graph-placement tests. The 0.6 test source used the new remote-document
  constructor and IRI accessor. Test cases and assertions were unchanged.
  A root set containing a graph assigned the statement to a fresh named
  graph instead of the default graph. The fixture loader used local text.
- The held parser accepted 255 consecutive triple patterns but refused
  256 and 320, and accepted 128 nested inner groups but refused 129.
  The selected parser accepted all of those cases. This tests parsing,
  not planner costs or execution on native or Wasm.
- With the selected evaluator on an RDF dataset, the ratio of PT0S to
  PT0.1S was decimal `0`, equal to decimal `0.0` but not the same RDF
  term. STR returned `0`. The held Mere evaluator left that operation
  unbound. Both preserved written `0.0` and `0.00` and produced decimal
  `2` from `2.0 * 1.0`. In contrast the selected Oxigraph in-memory
  store returned `0` for both written zeros and treated both spellings
  as the same term. The duration fixture writes `0.0`.
- Two named graphs bound the same subject to values 1 and 2. With
  optimization on and off, the custom function received the same single
  argument `<urn:s>` twice and no active graph. Rudof `9c76d2b5`
  registers a captured store in `rudof_rdf/src/rdf_impl/oxigraph/functions.rs`.
  The held pre-binder refuses custom shape functions in GRAPH. This
  measured the callback interface, not an integrated SHACL validation.
- Evidence: `Code/testing/mere/standards/decisions/impact147/ox06/round6/`
  on T-PC. See `probe.py`, `syntax.rs`, the held and selected spargebra
  and oxjsonld logs, `decimals.py`, the three decimal logs and
  `callback.rs`, `callback.py`, `called.log`.

## 2026-12-30 Shape function callback controls

T-PC, local Oxigraph `e775464e` on Rust 1.99.0. These probes exercise
the evaluator and reconstruct the argument handling seen in the Rudof
sources. They do not run the combined validator.

- In both optimization modes, for each of the two IRIs
  `urn:rudof:shacl:unbound` (held) and `urn:x-rudof:unbound` (selected),
  the callback received the same term for an explicit IRI, a missing
  variable with a COALESCE fallback and a division error with that
  fallback. A separate control IRI remained distinguishable.
- Returning None from a callback gave false under FILTER, true under
  COALESCE with true as the fallback and an unbound variable under BIND.
  The selected Rudof query adapter also returns None on nested call
  exhaustion. The source limits are 64 levels, 100,000 nested query
  calls per outer call in production (1,000 in tests) and 1,000,000
  expression steps per focus node.
- Two executions of an eight-row query in each optimization mode agreed
  on the eight input values. The 16 NOW calls within each execution
  agreed. None of the eight rows retained the same time, RAND, UUID or
  STRUUID across executions. This is an observation, not a uniqueness
  guarantee for RAND or an instruction to change ordinary query semantics.
- At Turnstone `46684e09`, `src/trail_memory/kept_validation/history.rs`
  stores the entry ID, session, cursor, digest and shapes. Reopening
  validates the selected pin in `kept_validation.rs`. Graphshell
  `b8907253` calls the compiled validator for both asserted and combined
  data in `pinned_shacl.rs`. This was source inspection only.
- T-PC: `Code/testing/mere/standards/decisions/impact147/ox06/round7/`,
  `callback_cases.rs`, `probe.py` and `probe.log`.

## 2026-12-30 Kept validation history

- Inspected Turnstone main `da440fd54b5a6b2c359c4e60432ba291e63a3efd`
  and Graphshell main `af1fa233e72724d9c712a6120ffcd93fd836932d` by
  object on T-PC, separately from their older working checkouts.
  Turnstone's `src/trail_memory/kept_validation/history.rs` stores id,
  session, cursor, digest and shapes for each entry. It reads and writes
  the history as one `validation-reports-v1.json` value. The operation
  read limit defaults to 64 MiB in `src/research_storage.rs`. A failed
  history save returns before `report_view` in `kept_validation.rs`.
- The viewer projects four fields from Mere's eight-field SHACL finding.
  For ShEx it combines the shape and reasons in a message. The source
  preview takes up to eight matching claims per block per finding before
  merging rows. `inference_evidence.rs` reads supports at display time.
  `evidence.rs` checks custody, selection and journal identity. In Graphshell
  `pinned_shacl.rs` passes the same options to the asserted and combined
  validations and compares their findings.
- Ran the existing T-PC `graphshell/debug/mere validate` on synthetic
  Turtle. One control person had a name; the other people each lacked the
  one required name. For 0, 1, 1,000, 10,000 and 300,000 violations the
  JSON outputs including newline were 71, 303, 233,961, 2,348,961 and
  70,988,961 bytes. All five exited zero, returned the expected verdict
  and matched every expected focus node. The last output exceeded
  67,108,864 bytes without source evidence. These measure CLI JSON,
  not a proposed storage encoding or a qualification of current main.
- T-PC: `Code/testing/mere/standards/decisions/impact147/ox06/round8/`,
  `size.py`, `large.py` and their logs with the binary digest. Inputs
  and results were temporary; the probe used no personal profile.

## 2026-12-30 Validation storage comparison

T-PC, synthetic inputs only. Mere `0986b814f`, held Oxigraph `58002557`
and Rudof `b34cde49`. The release build of `mere` with query and
`mere-shacl` succeeded offline with stable Rust 1.100 and the same
untracked lock before and after. This measures candidate encodings in
memory, not an integrated Turnstone store or the 0.6 migration.

- Repeated the previous CLI probe. Zstandard level 3 on independent
  groups of 1,024 findings took 70,988,961 bytes to 570,629 for 300,000
  numbered subjects; replacing the numbers with random-looking 128-bit
  identifiers took 78,900,071 to 5,392,463. For 40,000 distinct 192-byte
  hex literals violating maxLength, 18,320,071 became 4,917,006.
  Each test checked focus nodes and verdict, and decompressed back to
  the exact output. This JSON did not contain supporting explanations.
  The 64 MiB limit is a default per value, not a total quota.
- Adapted the target and subproperty relation from Turnstone
  `da440fd5:src/trail_memory/kept_validation/tests/inference.rs`:
  a headline implies a title, which requires a creator. Generated 10,000
  subjects with one or eight distinct headlines each, plus a separate
  schema graph. Kept claim facets round-tripped. With Mere's RDFS lens
  and compiled SHACL shapes the asserted pass conformed; the combined
  pass returned 10,000 findings. Each inferred title had one support
  with two premises. The comparison used indexed lookups, not a timing
  of Turnstone's current display path.
- Below: versioned Postcard pages of 1,024 findings, Zstandard level 3,
  bytes after compression. The original pinned graphs, run metadata,
  indexes, sealing, filesystem and UI costs are excluded. Copied proofs
  included the inferred statement, rule, premises and source addresses.
  Links retained the rule, predicate and exact term and premise positions
  in the pinned graphs. The alternative stored a 32-byte digest per page
  of explanations and needed a matching reconstruction. All versions
  retained the actual findings. A deliberately changed predicate did
  not reproduce the original explanation.

| Per 10,000 findings | One title each | Eight titles each |
|---|---:|---:|
| Findings, inline focus node | 204,725 | 204,725 |
| Findings, exact pinned focus reference | 32,864 | 38,464 |
| Additional copied explanations | 478,905 | 2,815,751 |
| Additional exact links | 26,075 | 165,694 |
| Additional page digests only | 320 | 320 |
| Read all copied explanations (ms) | 4.3 | 36.8 |
| Decode and expand all links (ms) | 20.8 | 253.5 |
| Rematerialize, recover and verify all explanations (ms) | 146.4 | 1,655.6 |

- Times are medians of five iterations with input claims in memory,
  excluding validation itself. Verified exact terms, order, multiplicity,
  rules and premises against the original; checked page digests on replay.
  The compact focus form requires the exact input and a resolvable address.
  These fixtures had named subjects, distinct claims and one subproperty
  step. They do not establish coverage for arbitrary proofs or ShEx.
- In the eight-title case, pages of 128, 1,024 or 8,192 findings used
  194,238, 165,694 or 160,434 bytes for links. Decoding a page and expanding
  one explanation took a median 0.21, 1.76 or 12.57 ms. Rebuilding the
  graph and checking the first page took 345, 463 or 1,464 ms; even with
  graph and address index ready, verifying that page took 18, 143 or
  1,127 ms. These are page checks, not the cost of a single proof alone.
- Simulated an insertion at 20 positions in the ordered 10,000-row report,
  matching unchanged pages by exact bytes. For inline subjects the median
  additional payload was 120,806 bytes with fixed groups of 1,024 versus
  29,257 with boundaries chosen by focus identity (128 to 2,048 except
  the tail). With stable focus references it was 19,447 versus 5,032.
  This measures row sharing under stable addresses, excluding manifests.
- T-PC: `Code/testing/mere/standards/decisions/impact147/ox06/round9/`,
  `cli.py`, `compact.rs`, `compare.py`, `vary.rs`, `vary_run.py` and
  `cli.log`, `compact.log`, `pages.log`. Earlier compiler attempts and
  a failed insertion check are retained. The latter compared enclosing
  N-Triples punctuation rather than the IRIs; the corrected probe checks
  their order and round-trips each page.

## 2026-12-31 Solution scope, reader and function context

T-PC, Rust 1.99.0, unpublished Oxigraph 0.6 on b3b209d7. Mere main
a99da0196 retained its published suppliers. These checks do not qualify
the combined migration.

- The result checker alone exposed W3C bnode01 on the previous evaluator.
  The evaluator and checker together (e5165ca5, 371fd9c6) passed the
  upstream suites, including bnode01. Distinct bindings counted one
  solution where labelled BNODE counted two distinct nodes. Both
  optimization modes passed. SPARQL 1.1 and nested triple comparisons
  have separate controls.
- Four debug-library runs sorting 122,500 rows: without labels, process
  peak 64,788 to 65,468 KiB, 929–1,170 to 781–873 ms. With labelled
  nodes, 64,896 to 84,792 KiB and 1,075–1,152 to 1,649–1,674 ms.
  This measures the correction against an incorrect result, not L18.
- Reader 8d500b16 passed 47 tests with all features and with defaults
  disabled, plus 34 and 28 doctests respectively. Clippy passed in both
  configurations. The standalone WASI P2 check passed. The bare browser
  target lacked getrandom's JS backend. Checking the reader together
  with Oxigraph's js and rdf-12 features passed.
- The release reader ran as a separate process against the held Mere
  document processor and its reader test generator. Seed 14, 90,000
  cases: 88,147 accepted documents, 124,013 statements and 313,006
  jointly rejected attempts during generation and shrinking, zero
  disagreements. The bridge returned N-Quads to the held comparison.
  Repeat directly with the migrated libraries.
- Dataset regression 90a4c2e2 preserves written 0.0 and 0.00, and checks
  calculated decimal 0 including the duration ratio under sep-0002.
  The fixture's written 0.0 differs as a term. The store is a separate
  representation.
- The initial callback saw the default graph in a BIND under urn:a
  with optimization on. At bcdb3a36, named and blank graphs, nested
  scopes, grouping, filter placement, unbound variables, both old
  sentinels, cancellation and clock controls passed. All-feature
  spareval and sparopt passed 26 and 5 unit tests, 6 integration tests
  and 18 doctests. The upstream suite passed 41 tests and 3 checker
  controls. Clippy passed both crates and the no-default rdf-12 store;
  the browser check passed. These results do not establish the per-case
  plan comparisons or the family W3C counts.
- T-PC `Code/testing/mere/standards/decisions/impact147/ox06/`:
  `identity/{comparison,final,scope,before,after}.log`,
  `reader/{differential.py,seed14.log,final-suite.log}` and
  `context/{red2,enabled,units,suite,lint3,oxlint2,js}.log`.

## 2026-12-31 Reader positions and recursive algebra

T-PC, Rust 1.99.0, unpublished Oxigraph 0.6, Mere bf5b569be. Evidence
under `~/Code/testing/mere/standards/decisions/impact147/ox06/`.

- `05719f9a` carried the set of known RDF/XML IDs between parts.
  `eb5d2077` added character columns alongside byte positions for
  Turtle and SPARQL, and the underlying JSON-LD message. See
  `coordinates/{xml,xmllint,ranges,lint2,suite}.log`. The XML checks
  passed 8 tests and 21 doctests. The upstream suite passed. These
  checks do not exercise Mere's stitching of absolute offsets.
- `046566f5` and `3cede022` separated long flat operations from
  recursive execution. Before the second change, a 1 MiB native thread
  aborted at 1,024 operations on optimized OPTIONAL and MINUS, alternating
  patterns and BIND in both modes, and unoptimized UNION. See
  `query-depth/edge-base.log`. A nested-depth test failed before the
  guard. The current suite passed 121 tests including doctests across
  spargebra, sparopt, spareval and oxigraph-testsuite. Clippy passed
  for the three library packages with all targets and features.
- The release probe checks the answer, not just parsing. At the new revision
  the 1 MiB native thread passed 82 executions and gave 30 expected syntax
  refusals. Wasm passed 78 with 27 expected refusals on Node WASI.
  Both exercised optimization on and off. The probes cover nesting at
  128 and 129, repeated order-sensitive operations, and runs of 4,096
  basic patterns, distinct-variable patterns, filters, bindings, tables
  and UNION alternatives. The last optimized 320-pattern probe took 7 ms
  native and 11 ms on Wasm. These are individual process or instance
  measurements, not the comparative L5 gate. See T-PC `query-depth/assoc2-*`
  and O-PC `testing/mere/standards/decisions/impact147/query-depth/assoc2-*-wasm.log`.
  The two stress lists differ in size. Question 37 remains open.

## 2026-12-31 Query binding and service scope

T-PC, Rust 1.99.0. Local Rudof d72c0d016 on 9c76d2b5, with the twelve
Oxigraph dependencies pointing at the local 0.6 checkout during testing.
Rudof's commit names the Git branch, not these paths. The supplier line
remains unpublished. The optional-argument extension is Oxigraph e684895d.
Local logs under `~/Code/testing/mere/standards/decisions/impact147/ox06/`.

- `rudof/prefix-red2.log` exposed the namespace and escape failures.
  `prefix-green.log` passed 21 prefixmap and 16 rudof_iri tests.
  `terms3.log` passed 330 query-algebra RDF tests and six doctests.
  `collide-red.log` reproduces a generated function replacing a user's
  function. The ordinary store build in `full-rdf2.log` passed 365 tests
  and 13 doctests, one ignored, before the fresh-name correction.
  `context/options1-*` includes five function-context tests and the
  Oxigraph suite. The nested functions kept both former sentinel IRIs.
- The constraints-only test linked the exact library reported by Cargo
  with only `sparql-constraints`. The normal dependency tree excluded
  oxigraph, oxhttp, hyper, tokio, reqwest, rustls and ring. An unused
  component was missed in `rudof/isolated1.log`. The two controls passed
  in `isolated3.log`, including a silent service, nested query, expression,
  rule and strings and comments. They made no network requests.
- `rudof/sh8.log` expected 0.5's missing-prefix diagnostic. The test now
  requires the specific missing prefix in the 0.6 diagnostic. `sh9.log`
  passed 23 sink tests. The ordinary `rf3-allsh.log` passed 306 SHACL
  tests, two sets of six sink tests, 721 suite entries and a doctest.
  The suite used data-shapes f8f2489a. This is not the Mere scorecard.
  `rf3-lean.log`, `rf3-wasm.log`, `rf3-lint.log` and
  `rf3-defaultlint.log` cover the standalone no-default check, constraints
  on wasm32-unknown-unknown and both native library Clippy runs.

## 2026-12-31 Errors in skipped rows

T-PC, Rust 1.99.0. Local Oxigraph 3351006f. Logs under
`~/Code/testing/mere/standards/decisions/impact147/ox06/cancellation/`.

- `errors-red.log`: OFFSET lost a read error triggered after zero, one
  or 500 successful reads. Both OFFSET and ASK read all 1,000 rows
  after cancellation in the same three cases. The two EXISTS controls
  already passed. `controls-red.log` lacked the held self-checking token.
  The token alone still missed a cancellation in `self.log`.
- `propagate.log` and `final.log`: four error and four limit tests passed
  in debug and release with all features. They exercise 20 query shapes
  with injected failures and 17 with cancellation at four points each.
  The release run followed a Clippy correction in a test. `final-lint.log`
  passed all features and targets for spareval. `final--lib.log` and
  `final--doc.log` passed 26 unit tests and 19 doctests. `suite.log` passed
  41 Oxigraph suite tests and three checker controls.
- The same eight integration tests passed on wasm32-wasip1 in release
  with sparql-12 and calendar-ext. This includes LIMIT and OFFSET at
  2^32 and LIMIT at the maximum unsigned 64-bit value. See
  `wasip1-build.log` and O-PC Node WASI execution in
  `testing/mere/standards/decisions/impact147/query-depth/slice-wasi.log`.
- On the paired Rudof checkout d72c0d016, `rudof/rf3-nosh.log` matched
  the SHACL counts above. The development dependencies still include
  the store. The wider `cargo check -p rudof_lib` stopped at
  `rudof_generate` with 21 errors and 12 warnings in `rudof/rf3-lib.log`
  under the same ox06 directory. This was not a joint qualification.

## 2026-12-31 Flat sequences and the Rudof library

T-PC, Rust 1.99.0. Local supplier commits, consumer pins held. Logs under
`~/Code/testing/mere/standards/decisions/impact147/ox06/`.

- Oxigraph 6588f39a: `query-depth/flat-red.log` accepted the 4,097th
  pattern before the change. The parser now exposes
  `SparqlParser::with_max_flat_sequence`. The tests include smaller and
  larger limits and update WHERE groups. `flat37-suite.log` passed 20
  parser tests including doctests in each of the no-default and all-feature
  builds, 41 suite tests and three checker controls, then the WASI P1 check.
  All-targets, all-features Clippy passed in `flat-lint2.log`.
- `query-depth/flat37-run.log` on a 1 MiB native thread and O-PC
  `testing/mere/standards/decisions/impact147/query-depth/flat37-wasm.log`
  on Node WASI each passed 12 executions at 4,096 and 12 expected
  refusals at 4,097. The release probe ran repeated and distinct-variable
  patterns, filters, bindings, UNION and VALUES with optimization on and off.
- Rudof ec1781f10 with local Oxigraph sources. In `rudof/`, `rf4-lib.log`
  moved the failure from the generator to graph reports. `rf5-lib.log`
  passed the library check before the test build failed. `rf7-lib.log`
  passed 316 library tests and six generator unit tests. `rf8-default.log`
  passed 590 tests across rudof_lib, rudof_generate and shex_testsuite,
  one ignored doctest. All four ShEx baseline files were empty. This
  does not replace Mere's ShEx rows. `rf11-lint.log` passed all-targets
  Clippy for rudof_generate, rudof_lib and rudof_rdf, then 366 RDF
  tests and 13 doctests, one ignored. Cargo flagged future compatibility
  in proc-macro-error2 2.0.1.

## 2026-12-31 SHACL editions and query scope

T-PC, Rust 1.99.0, local Oxigraph 9d6dd552 and Rudof 962148103. Paths below
are under `~/Code/testing/mere/standards/decisions/impact147/ox06/`.

- `query-depth/lex-final.log`: 21 parser tests including doctests, 41 suite
  tests and three checker tests, plus all-targets all-features Clippy.
- Under `rudof/`, `ed3-red.log` and `ed4-red.log` cover an unresolved
  SERVICE, edition restrictions and path tokens. `ed8-raw-data-shapes.log`
  still had one failure in 120: the runner parsed but discarded the
  shapes graph. `ed10.log` reported the old known failure now passed.
- `ed11-raw-*.log`: `cargo run -p shacl_testsuite -- --engine both -s`
  on the two suite directories. 120/120 (1.0) and 609/609 (1.2),
  zero untested. `shacl/tests/ignored.toml` is empty of exceptions.
  `ed11-allsh.log` and `ed11-nosh.log` each passed 321 unit, 6 + 721 + 6
  integration and one doc test. These include development dependencies.
- `ed11-isolated.log`: `algebra_gate.py` linked only the constraints
  feature. All three controls passed with 178 normal dependency entries,
  one set of query types and without the store or HTTP stack. Native
  lean and constraints Wasm checks and both library Clippy modes passed.
- `ed11-lib.log`: 745 passed, two ignored doctests across rudof_lib,
  rudof_rdf and sparql_service. The ed11 script as a whole **failed**:
  all-targets Clippy found an outdated test helper in the runner.
  `ed14-strict.log` passed strict all-targets Clippy on rudof_rdf,
  sparql_service, shacl and shacl_testsuite after the test fixes.
  All 38 runner tests and eight edition tests passed. The reported
  future compatibility warning in proc-macro-error2 remains.

## 2026-12-31 Recursion and value loops

T-PC, local Rudof 16f4cbd4c, Oxigraph 9d6dd552, Rust 1.99.0. Logs under
`~/Code/testing/mere/standards/decisions/impact147/ox06/rudof/`.

- `lazy2-red.log`: the direct SELECT after mutation and all three
  recursive controls failed. The upstream rule snapshot already passed
  the condition and aggregate case. `ver1-red.log`: the published stop
  and verdict APIs were absent. `ver2.log`: 301 checks before the
  reifier result limit. `ver3.log`: all 18 focused tests passed before
  the lint failure. Recursion includes 200 generated examples in both
  engines under both fixed points. The stop suite exercises 26 shapes
  with 300 values, including early exit at checks 1, 2 and 151.
- `bash "$V6/edition-gates.sh" ver4`: 120/120 and 609/609 raw manifests,
  both engines. Each shacl test build passed 331 + 6 + 721 + 6 + 1.
  Isolated constraints, lean, Wasm and Clippy passed. The library run
  failed on the previously unevaluated selector with an undeclared
  prefix. Declaring it revealed a second issue in `ver5-lib.log`: the
  normalizer wrapped the entire selector as an IRI. `ver6-lib.log`
  passed 745 tests with two ignored doctests across rudof_lib, rudof_rdf
  and sparql_service after correcting the selector boundary. Strict
  all-targets Clippy also covered shacl and shacl_testsuite.

## 2026-12-31 Shared validation run

T-PC, local Rudof 5b7b98302 with Oxigraph 9d6dd552, Rust 1.99.0,
same evidence directory as the preceding section.

- `run1-red.log` returned a report after exhausting nested calls.
  `run2-red.log` lacks the configurable API. `run3.log` passed 21
  focused tests. The deprecated atomic operation was corrected.
- `bash "$V6/edition-gates.sh" run4` passed the raw manifests, 120 and
  609, with both engines. Both shacl test builds passed 334 + 6 + 721 +
  6 + 1. The tests force depth, nested query calls, expression steps,
  total work, BIND, FILTER, COALESCE and two different fixed clocks
  shared by constraints and nested calls. The three isolated controls,
  strict and library Clippy, lean and Wasm checks passed.
- The same run passed 745 tests with two ignored doctests across
  rudof_lib, rudof_rdf and sparql_service. This is not yet a check of
  the application loading the suppliers by Git.

## 2026-12-31 Local query guards

T-PC, local Rudof 697b588bd with Oxigraph 60469f4c and 79f0011a. Rust
1.99.0, logs under
`~/Code/testing/mere/standards/decisions/impact147/ox06/rudof/`.

- `ext1-red.log` lacks the external query APIs. The isolated check in
  `ext3` passed, but `ext4-red.log` then showed a call passing an absent
  required argument to a constant body. The shared implementation
  rejects that call, a blank argument and reserved function names.
- `bash "$V6/edition-gates.sh" ext6`: raw 120/120 and 609/609 with
  both engines. The two shacl builds each passed 337 + 6 + 721 + 6 + 1.
  Five isolated controls passed with 178 packages, one set of supplier
  types, and neither store nor HTTP dependencies. The lean and Wasm
  checks and all three Clippy invocations passed. The library gate
  passed 745 tests with two ignored doctests. These runs use local
  supplier paths, not freshly resolved Git revisions.

## 2026-12-31 Long tokens and large bindings

T-PC, same Oxigraph candidate and Rust, sibling directory `query-depth/`.
The active upstream head still matched b3b209d7.

- `cell1-red.log`: missing confirmed result and dictionary APIs.
  `cell2.log` and `cell2-stack.log`: overflow at byte 6,824 of the
  generated lexer in a debug run. `cell3.log`: all four large-cell
  controls passed. The separate token test used a literal backslash
  instead of a newline after a comment. Corrected the fixture. The
  strict runs in `cell4` and `cell5` found test source lints.
- `cell6-strict.log`, `cell6-native.log`, `cell6-suite.log`: all-target
  all-feature Clippy and 91 tests including doctests for spareval and
  spargebra, then 41 suite tests and three checker tests passed.
  The controls include mixed cursor reads, unbound values, shared
  pointer identity, the final buffer, and both a one MiB input and a
  one MiB separator. This is not the timed L6 run.
- `cell4-wasm.log`: release wasm32-wasip1, sparql-12 and calendar-ext.
  On O-PC, Node WASI ran all four large-cell, four read-error and four
  cancellation tests to exit zero. The log is under
  `Code/testing/mere/standards/decisions/impact147/query-depth/cells-wasi.log`.

## 2026-12-31 Operator limits and value lookups

T-PC, local Oxigraph 4323f9f0, Rust 1.99.0, logs under
`~/Code/testing/mere/standards/decisions/impact147/ox06/query-depth/`.
The Node WASI logs are on O-PC under
`Code/testing/mere/standards/decisions/impact147/query-depth/`.

- `mem1-red.log` lacked the memory API. `mem2.log` failed reuse of
  released memory. Propagate the failure from the operator, instead
  of making it a persistent cancellation of all later allocations.
- The native debug limits binary took 326.62 s for four tests in
  `cell6-native.log` and 2.65 s for eleven in `mem2.log` after value
  lookups returned. Both include the 17-pattern cancellation check.
  These are individual suite runs, not comparable L6 timings.
- `mem3-wasi.log` and `mem3-wasi-failure.log`: a Cartesian join
  succeeded with 4,000 bytes when the test expected refusal. The probe
  in `mem-bytes.log` found 128 slots at 20 bytes on Wasm. Check the
  actual boundary and one byte below it. A streamed path alternative
  gave 8,000 rows with zero bytes reserved. Check DISTINCT separately.
- `mem4-release.log` and `mem4-wasi.log`: all 22 controls passed on
  each target, including failure after a successful EXISTS probe.

## 2026-12-31 Exact counts against scans

T-PC, same Rust, local Oxigraph 4365cd83 and 8e4d16d4 and Rudof 697b588b, same
directories with Rudof logs under the sibling `ox06/rudof/`.

- `cnt1-red.log`: the dataset lacked exact totals and grouped counts.
  `cntx-red.log`: a cancelled empty lookup succeeded and moving an
  overridden STR past DISTINCT called it 6 instead of 76 times.
  `cnt-fix.log`: both controls passed. `cnt-lint2.log` resolved
  three source lints. Compare answers with counting enabled and
  disabled in both planning modes: 27 countable patterns, 23 with
  reads and eight more with the lateral extension.
- `cnt-final-*.log` and O-PC `cnt-final-wasi.log`: the initial count
  candidate passed 101 all-feature tests, 95 default and 27 release
  controls on both native and WASI. `counts7-*.log` passed with Rudof.
  A separate negative control in `cnt-operator-red.log` then exposed
  1,900 rather than 8,000 results for a custom equality that accepted
  all pairs. Avoid pruning in this case. Test optional matches, repeated
  EXISTS, and the number of calls to an overridden arithmetic function.
- `cnt-guard-*.log`: `mem-gates.sh` with the counting binary added to
  both release commands. Rust 1.99.0 spareval passed 103 all-feature
  and 97 default tests including doctests. Clippy passed with all
  features, all targets and warnings denied on spargebra and spareval.
  The Oxigraph suite passed 41 tests and three checker tests. The
  release controls passed 29 on native and 29 on Node WASI
  (`cnt-guard-wasi.log`, sparql-12 and calendar-ext).
- `bash "$V6/edition-gates.sh" counts8`: the raw SHACL suites passed
  120/120 and 609/609 with both engines and zero untested. Each SHACL
  test run (default and without defaults) passed 1,071 tests. The
  isolated build passed five controls without store or HTTP. The three
  Clippy runs, lean and wasm32-unknown-unknown checks passed, and
  the library group passed 745 tests with two ignored doctests. Cargo
  still warns about future compatibility of proc-macro-error2 2.0.1.
  These supplier runs do not establish Mere's W3C counts, timings,
  or parity across the remaining optimizer cases.

## 2026-12-31 Rule identity, SERVICE and source coordinates

T-PC, Rust 1.99.0, local changes over Mere bfd778084, Oxigraph 4e7be9fe
and Rudof 697b588b. Evidence in
`~/Code/testing/mere/standards/decisions/impact147/ox06/integration/`.

- Held 0.5 bytes (`held1.log`, working stable) and 0.6 before and
  after the identity writer (`can2.log`, `can3.log`). Six of seven
  changed before the correction. All seven files compare byte for byte
  after it: RDF, two RDFS editions, OWL, DATA, authored inequality and
  an allocated template node. The permanent test checks the held digests.
- `z-eq2.log`: the two SERVICE controls failed. `z-svc2.log` passed all
  three plan and six counting tests in release with all features.
  The separate fixed-value and batched lookup failures remain open here.
- `mlib1.log`: 269 passed, five failed, one ignored. The missing-source
  controls and held digest checks passed. Four failures compared rendered
  errors; the fifth counted callbacks. `load1.log` found 2,418 checks
  including one for each of 1,800 cells. `load3.log` passed all 26 selected
  tests, including the direct source-read bound and Unicode positions
  through all three line endings. These are not the final family gates.

## 2026-12-31 Engine W3C and Rudof value comparisons

T-PC, same local bases, compiler and integration folder as above.

- `mlib3.log`: 302 Mere library tests passed, one ignored. The JSON-LD
  and canonicalization library runs passed nine and eighteen tests
  between them. These counts precede the SELECT * change.
- `mw3b.log`: all 21 tests reported success, yet the four engine CSV
  rows all failed. After restoring order, `mw3c.log` passed all 21
  tests and all four CSV cases with paredros cda5fac76. Across 93
  layer rows the only failed cases were the 15 known RDF 1.1 TriG
  adapter relative IRIs. Direct OWL cases 9/9, supplementary proofs
  16/16 including replay and removal, RDF conclusions 5/5. This is
  not the complete 28-row check.
- `u-val1.log` failed to build the held literal tests against the new
  base. Restored the missing functions, adapted the XSD vocabulary
  after `u-val2.log`, and retained the upstream term conversions.
  `u-val3.log` passed 339 rudof_rdf library tests with query algebra
  and without default features. `sh-lib1.log` passed the eight shared
  adapter tests but aborted in the SHACL property-path checks.

## 2026-12-31 Indexed validation and matcher comparison

T-PC, Rust 1.99.0, paired local sources. Evidence in the same
`ox06/integration` folder.

- `z-style2.log`: strict Clippy on spargebra, sparopt and spareval
  libraries and tests, then nine coordinate, limit and projection checks.
  Local fork 74fab20a, including 2ecb0bea and 24311cfa.
- `paths-stack.log` traced the abort to a cycle during report traversal.
  `sh-report1.log` found three distinct subjects where 121 were needed.
  `u-blank1.log` reproduced the input collision. After restoring fresh
  nodes in 3a2351162, `u-val4.log` passed 340 tests and strict library
  Clippy with query algebra. `sh-lib2.log` cleared the abort but found
  nine failures. `sh-lib4.log` passed all 12 selected checks, including
  report identity, message language, typed limits, shared time, named
  graphs, comparison, malformed input and unused queries.
- `sh-a-*` missed the five fixture roots. With the same absolute
  paredros roots as the scorecard, `sh-b-*` passed SHACL 1.0 Core
  98/98 and SPARQL 22/22. For 1.2, Core 162/162, SPARQL 98/98, node
  expressions 284/284 and inference 48/48. Eleven Core and two SPARQL
  entries were skipped by the existing selection. Counted verdicts and
  report fields using the scorecard's denominator. Before the subsequent
  cache fix, seed 528263 exposed a verdict used in place of a nested
  finding (`sh-lib5.log`, 68 passed, one failed, one ignored).
  `repro1.log` reproduced this on three triples.
- `rbe1.log` exposed missing group, match and stop operations.
  `rbe2.log` passed 109 tests but failed the module layout lint.
  `rbe3.log` passed all 109 and strict all-target Clippy. Local Rudof
  38062523c keeps the upstream nullable-expression fix and its test.

## 2026-12-31 Indexed reports and list termination

T-PC, Rust 1.99.0, local sources as above. Logs in
`ox06/integration` unless marked `rudof`.

- `sh-lib6.log` passed the property regression but seed 528263 still
  failed after seven successes. `repro3.log` isolates the missing
  `sh:shape` target. `sh-lib7.log` passed the same seed, 71 SHACL and
  eight shared tests, one ignored. `sh-lib8.log` passed report equality
  but found a list wrongly accepted after 243 cases. In `nil1.log`
  Rudof returned zero violations rather than two. In `nil2.log` Mere
  returned zero rather than one. After checking the terminator,
  `nil3.log` and `nil4.log` passed those regressions in both engines
  and through the index. `sh-lib9.log` passed 72 and eight, one ignored.
- `m18` and `m19` found 15 and 10 Clippy diagnostics. `m20` and
  `m21.log` passed strict all-feature, all-target Clippy without
  dependencies on mere-shacl and mere-shapes. `sh-c-*` returned
  the same 120, 544 and 48 passes as `sh-b-*`. A further 13 entries
  in 1.2 were unscored. The report column had 113 passes and seven
  skips for 1.0, 257 passes and 300 skips for 1.2. Neither the
  verdict nor the report column contained a failure.
- `sx-red.log` failed on the ShEx expression predicate and three
  materializer test arguments. `rudof/index1-lib.log` confirms the
  predicate mismatch prevents the wider library gate. The SHACL
  portion passed before the list correction.
- After the list fix, the SHACL portion of the supplier gate
  (`rudof/index2-*`, summary `ed-index2.log`, excludes the last
  library command) passed both raw suites, 120/120 and 609/609.
  Both feature runs passed 1,073 each including one doctest. The
  constraints-only run linked 178 packages and passed five controls.
  Lean, Wasm and all three Clippy runs passed. Local Rudof 7fda8d17e.
- The ignored shape-pack check passed separately (`sh-ignored.log`).
  The final run with seed 528263 and ignored cases included
  (`sh-lib10.log`) passed all 73 SHACL and eight shared tests.

## 2026-12-31 ShEx recursion and triple terms

T-PC, local S12 checkouts on Mere bfd778084 and Rudof ae76cb7c2
with Oxigraph 74fab20a. Logs under `impact147/ox06/integration`.

- `sx1.log`: eleven failures and two passes across three retained
  parser test sets before the port. `sx2.log` lacked the caller's
  validation hooks. `sxa2.log`: 319 passes including documentation.
- `sx4.log`: 126 passed and one failed. The generated counterexample
  reduced to `<S0> {} <S1> EXTENDS @<S0> {} AND NOT ( EXTENDS @<S0> {} )`.
  `sx-neg.log` reproduced it directly. `sx5.log`: 21 passes across
  extension selection, the definition comparison and RDF 1.2.
- `msx1.log`: 50 passed, one failed. The two differences are the
  same triple term with `MINLENGTH 2` in a populated and an empty dataset. The manifest
  rows at `1d011178` nevertheless passed 1,309 each for ShExC and
  ShExJ, 484 schema pairs, 105 negative syntax and 19 negative
  structure cases.
- Supplier submodule `a2f67d66`, `sx6-*.log`: 1,195 ShExC,
  1,193 ShExJ, 444 schema and 105 negative syntax passes. The
  ShExJ runner lacked a document address for two relative cases.
  Negative structure passed 17. The two failures match the held
  supplier's documented exceptions, `1focusRefANDSelfdot` and
  `Cycle2Extra`. Mere checks both separately. The runner returned
  success even on the four failed cases.

## 2026-12-31 ShEx document addresses

T-PC, Rudof cbc67b12f and Mere bfd778084 with S12 work in progress.
Logs under `impact147/ox06/integration`. Local supplier paths only.

- Before the last runner change, `sx6-tests.log` passed 562.
  `sx6-combined.log` passed 1,437 in coshamo, rudof_lib, rudof_rdf
  and sparql_service. Two documentation examples were ignored:
  `Bindings` and `cancelled`. The strict check found two redundant
  borrows.
- `sx7-*` after the correction: strict Clippy, Wasm and 562 tests
  passed. The two validation runs passed 1,195 each on a2f67d66
  and 1,309 each on 1d011178. Schema counts were 444 and 484.
  Both revisions passed 105 negative syntax tests and rejected 17 of
  19 negative structures. The only failures on either revision were
  `1focusRefANDSelfdot` and `Cycle2Extra`. The comparison script
  reads the counts and the two names, not only the return code.
- `msx2-check.log`: all-feature libraries and tests compiled for
  mere, mere-shacl, mere-shex, mere-ontology and mere-test-surface.
  `msx2-strict.log` passed for mere-shex. `msx2-tests.log` passed
  51 including the ignored manifest and the value comparison. The
  five rows passed 1,309, 1,309, 484, 105 and 19, with zero failures
  or skips. The raw supplier and indexed counts are not additive.

## 2026-12-31 Value probes and named graphs

On T-PC, local 0.6 and Rudof over the selected bases, Rust 1.99.0.
Logs under `ox06/integration`. This precedes the volatile binding correction.

- `z-probe7.log`: 34 release tests across value equality, counts, plans,
  limits and callbacks. Following that run, `read1.tsv` exposed a scan
  after the planner moved the equality above LATERAL. Over 100 items,
  two correlated patterns read 10,100 and 36,100 quads. After batching,
  `read2.tsv` records 200 and 120. Both used two index calls instead
  of 101 with missing, exact and four incorrect estimates. Both retained
  all 400 and 16 solutions respectively. Keep the original filter and
  disable value pruning for overridden comparisons.
- `mc27-graph.log` reproduced the missing estimate. `mc28-graph.log`
  passed the regression. In `ox06/compare/p5-primary.tsv`, feeding four
  occupied named graphs as an inexact estimate restored the plan for
  `statistics_bound_graph`. One and absent did not.
- `msx2-wasm.log` passed for mere-shex. `msx2-lint.log`, an additional
  warnings-as-errors check over other crates, failed on existing
  diagnostics as well as changes in the migration. After corrections
  `mc29-{strict,feature}.log` passed the query hook and the six-package
  all-feature Clippy check, with no reported warning on added Rust lines.
  These are not workspace-wide warnings-as-errors runs.
- `mc29-{rules,lib,wasm}.log`: 20 pack and admission tests including
  ignored ones, 283 library tests passed including the published rule
  hashes, one release-only cost test ignored. The query and data
  integrity check for wasm32-unknown-unknown passed.

## 2026-12-31 Optimizer controls and scorecard

T-PC, Rust 1.99.0, Oxigraph b526d18c, Rudof cbc67b12f, local
Mere over bfd778084. The ledger at 59ad8c46 lists the projection cases.
Local evidence under `ox06` in the S12 comparison.

- `compare/p5-extra.tsv`, case `bind_volatile`: eight different IDs
  instead of two IDs used four times each. `integration/z-volatile1.log`
  reproduces this even without estimates. After the planner correction
  `z-volatile2.log` passed with missing, exact and 50 generated estimates.
  `z-probe10.log`: strict Clippy in default and all-feature configurations,
  119 tests with all features and 13 further default-feature limit tests.
  The latter configuration omits the LATERAL-only comparison tests.
- `integration/z-suite11.log`: cargo exited 101. 43 tests passed and
  one test failed, the optimizer manifest. Its 37 IDs match the comparison
  exactly. All five external test trees were at the gitlink revisions.
  No failure in the parser diagnostic or execution manifests.
- `compare/run.py`, `cases.rs`, `verify.py` and `p8-audit.tsv`:
  all 171 actions compared, including the 102 older operation differences.
  134 exact. For the other 37 only the outer column order differed.
  The release replay checked the input order, the same projected variables
  with multiplicity, and exact equality below the projection. Giving
  the index statistics for supplementary data changed 11 plans whose
  fixtures did not provide data. The table records each cause. None
  differed on a supplied dataset after the graph estimate correction.
- Both inputs: compare optimized and plain execution on the same index
  and 168 Mere answers against unoptimized plain data. Two SERVICE
  queries also checked denial before a grant and resumed on local
  fixtures. The unregistered extension was rejected by Mere and compared
  with a supplied callback. Compare generated ID groups and both legal
  RAND outcomes. Repeat 11 cases with fixed expressions or ordering,
  including both sides of the random threshold. Six statically empty
  cases are identified in the table. Retain row multiplicity throughout.
- One warm pair, then five alternating pairs per case. Median of case
  medians for the 171 small inputs: 37.47 µs optimized versus 21.28 µs
  without optimization, 44.08 versus 22.61 on augmented data. For the
  102 historical differences: 45.90 versus 23.58 and 49.55 versus 24.28.
  This includes preparation. Planning cost dominates many tiny fixtures.
  These are comparisons with optimization turned off, not timings
  of the held supplier or the large index.
- `integration/mw3c1.log` failed to build the framing test due to
  a borrowed language tag. With the tag owned, `mw3c2.log` passed
  `scripts/spec_results.py --check` across 28 specifications and
  five further OWL measurements. The RL row remains 101/126 with
  16 failures and nine outside profile. The separate supplementary,
  direct and RDF observations passed 16/16, 9/9 and 5/5. Profile
  labels agree on 244/273 and the reviewed grammar on 273/273.

## 2026-12-31 Projection scope and replay slots

Rust 1.99.0, T-PC, local suppliers. Logs in `ox06/integration`.

- `mc30.log`: all 25 individual feature and library checks passed.
  Without queries, 186 tests passed and four were ignored. The first
  workspace Clippy run caught borrowed names in the Pandect assertion
  constructor and the generated JSON-LD comparison. Both now own them.
  A clean rerun of Clippy is still due.
- `mc30-query.log`: 373 passed, two failed and 15 were ignored.
  The two failures were a federated subquery and the reference
  evaluator's generated-value agreement. In `z-scope1.log` the
  optimizer gave zero solutions instead of two without a remote
  operation. `z-scope2.log` passed all five planner tests including
  the projected and hidden cases. `mc32-fed.log` passed the original
  federation test without parallel loading.
- `mc31-values.log` reduced the other failure to a two-edge path.
  `mc32-values.log` passed the generated comparison and a fixed
  path with an authored name resembling an anonymous slot. Both also
  passed in the single-core test binary during the full run.
- S12 scope in `ox06/family/first.json`: inspection of origin/main
  on each of the 28 named roots, before the rollout. Counted 532
  candidate manifests including 120 declaring workspaces. The initial
  path exclusions do not decide ownership. Review release placeholders,
  imported packages and independently rooted guests before changing them.

## 2026-12-31 JSON-LD migration timings

Y-PC `~/Code/testing/mere/standards/l18/s12-06/y1.log`.
T-PC compiled the existing load harness with Rust 1.99.0, release Mere
with default features plus query, local Oxigraph b526d18c. Compared
`06ec3694102b` with the L17 executable `5f92de1c8488` on Y-PC.
These compare with L17, not with the previous 0.5 release. Read each
file before measuring. Three alternating pairs for the smaller inputs,
one pair for each largest input. Medians in seconds and peak MB.

| Dataset and encoding | Statements both | L17 seconds | Local seconds | L17 MB | Local MB |
|---|---:|---:|---:|---:|---:|
| made_1 list | 992764 | 2.45 | 2.05 | 73 | 74 |
| made_1 graph | 992764 | 3.01 | 2.27 | 144 | 148 |
| made_1 jena | 992764 | 3.02 | 2.33 | 109 | 104 |
| dblp list | 1957900 | 4.65 | 3.89 | 116 | 116 |
| dblp graph | 1957900 | 5.80 | 4.31 | 290 | 273 |
| dblp jena | 1957900 | 6.00 | 4.45 | 198 | 195 |
| made_10 list | 9928668 | 26.14 | 22.19 | 595 | 592 |
| made_10 graph | 9928668 | 30.98 | 23.44 | 1430 | 1443 |
| made_10 jena | 9928668 | 31.76 | 24.32 | 891 | 890 |

T-PC `ox06/scale/smoke.log` is a separate partial comparison:
10,000 generator inputs at seed 14, 7,612 agreements and 50,943 joint
refusals, zero disagreements. This is not the complete sweep.

## 2026-12-31 Inverse ShEx constraints

T-PC, Rust 1.99.0, local suppliers, `ox06/integration`.

- `mc30-workspace.log` stopped on a borrowed predicate and the
  removed conversion of a quad in Pandect's reopen test. The query
  and data integrity Wasm check passed. `mc33-clippy.log` found an
  ambiguous conversion in the SPARQL update test. Both tests passed
  in `mc33-workspace.log` after the changes.
- `mc33-workspace.log`: 834 passed, one failed, 29 ignored.
  `tests::extending::answers_as_rudof_alone` shrank to a self-link
  `<x> <p> <x>` checked against `<S1> EXTRA <p> { ( ^<p> LITERAL {0,1} ) }`.
  The index reported a value error and the selected engine accepted.
  The supplier's `shex_validation/tests/closed_extra.rs` includes both
  accepting and rejecting examples. Upstream removed
  `1inversedotReifierExtra1_pass-extraIncoming` from both expected
  failure lists for RDF 1.2.

## 2026-12-31 Subquery recheck and inverse control

T-PC, Rust 1.99.0, Mere over bfd778084, Rudof cbc67b12f and
Oxigraph 6c024fd5 with ledger d5a33e75. Local paths, not a fresh Git
resolution. Logs in `ox06/integration` unless stated otherwise.

- `mc30-noparallel.log` passed 375 with 15 ignored.
  `mc33-query.log` passed 376 with 15 ignored. Both include the
  path regression, federation and generated-value checks.
  `mc34-clippy.log` and `mc36-clippy.log` passed the normal all-target
  check. Existing warnings remain. No diagnostics located on added
  Rust lines. The latter run includes the fixed inverse example.
- `z-probe11.log` passed strict all-target Clippy for sparopt and
  spareval with default and all features. 120 all-feature tests and
  13 default-feature limit tests passed. `z-suite12.log` exited 101:
  43 passed and the optimizer manifest failed. Five external suite
  trees matched their gitlinks and were clean. All 37 failed IDs
  match the ledger and the release comparison. Zero other failures
  including the diagnostic and execution manifests.
- `p9-check.log` and `ox06/compare/p9-audit.tsv`: same controls as
  p8, 171 cases including all 102 earlier differences in operations.
  134 exact, 37 input projection order only. Supplementary index
  statistics still change 11 plans. On the two inputs median of
  case medians in µs with and without optimization: 38.28 vs 20.96,
  43.13 vs 21.95. For the 102: 43.30 vs 23.54, 49.64 vs 24.44.
  These are small queries including preparation, not scale timings.
- `mw3c3.log`: `scripts/spec_results.py --check` passed with 28
  specifications and 33 measurements, including the unchanged
  OWL profile row with 16 failures. `mc35-inverse.log` then failed
  on the same optional inverse literal as the generated case,
  after the ordinary incoming and excess matching controls passed.

## 2026-12-31 Inverse EXTRA agreement

T-PC, local Oxigraph d5a33e75 and Rudof cbc67b12f over Mere
bfd778084, Rust 1.99.0. Logs under `ox06/integration`.

- `mc37-inverse.log` passed the fixed comparison including eight
  verdict controls. `msx3` passed all 52 tests including both random
  comparisons and the manifest: 1,309 in each syntax, 484 schemas,
  105 syntax and 19 structural negatives. Zero failures or skips.
  The all-feature check, strict mere-shex Clippy and Wasm passed.
- `mc38`: workspace 836 passed, 29 ignored, zero failed. Clippy
  and the Wasm check passed. `sh-d`: verdicts passed 120 of 120
  in SHACL 1.0, 544 of 544 scored in 1.2, 13 skipped. The report
  field passed 113 and 257 respectively with other rows skipped.
  Inference 48 passed, zero refused or failed. `mw3c4` verified
  the 28-specification scorecard again, not a change in OWL results.
- The batch returned failure on `gs1`: Graphshell's offline
  resolver lacked the cbor-core branch. The online metadata run
  `gs2-meta` selected one local Mere, oxrdf, spareval, shacl and
  rudof_rdf. This was not a Graphshell build.

## 2026-12-31 Family minimum declarations

T-PC, refreshed origin/main for 28 repositories. The S12 checkouts
for Retinue, wgpu-scry and wgpu-weld are detached at f8ea3677fbe,
f82ef40 and e2f70d8 respectively because their primary trees have edits.
Turnstone remains isolated at 14d2dd908. The other 24 use main. See
`ox06/family/{second.json,owners2.txt,floors1.txt,declared2.txt}` under the
local impact147 evidence. Outside the five direct consumers, 378
declarations in 352 owned manifests changed, including the tools in
Gemot, Netrender and wgpu-cue and the Soothsayer package. Across all 28,
Cargo 1.99.0 metadata without dependencies found the new minimum in
491 owned packages at 115 roots, including the three individually
addressed Cleromancy packages. The three imported workspace members
(parley, fontique and masonry_winit) keep their own versions. This
verifies declarations, not resolution or compilation. The Graphshell
host compile exposed four ownership errors in the Incipit RDF adapter.

## 2026-12-31 Original validation reports

T-PC local pair at d5a33e75 and cbc67b12, Rust 1.99.0. Graphshell
bdc4dfca + S12: the NOW regression failed in gs4 and passed with the
other pinned host test in gs5, including cancellation of the baseline.
The first builds exposed ownership changes in Incipit and RDF trail.
Turnstone 14d2dd90 + S12: after including the independent knot-document
package in the local overlay, the duplicate trait source disappeared.
The new tests identified an exclusive-directory test error, then fresh
anonymous shape labels changing the saved page. Store those labels
separately. The SHACL proof control checks the one proof actually
kept against the other route available in the original materialization.

Under `ox06/integration`, ts13: 14 focused tests passed, one explicitly
selected native test ignored by default. ts12-native passed that test
with actual wgpu readback and a substituted OS window. See
`views12/{shacl,shex,retry}.png`. ts12-related: nine passes. The
50,000-row storage control in ts13 measured 3,972,482 postcard bytes
and 161,154 compressed bytes in 52 pages. An insertion, a replacement
and a deletion reused 47 pages and added 18,168 bytes. Packing took
213 ms and retrieval 99 ms in a debug build on a busy machine. This
control excludes encryption, index bytes and validation work.

The release differential on seeds 14–17, 90,000 inputs each including
the earlier root-graph control population, recorded 275,150 agreeing
documents, 207,345 statements and 1,828,488 joint refusals including
reductions. The eight exceptions match the earlier case IDs; see
`sweep-agree-1.log` and the 2026-12-28 classification above. This is
not a zero-disagreement result. Rudof edq1: 120 and 609 raw SHACL
passes, zero failed or untested; isolated closure 178. sx8: 562 tests
and 1,437 combined passes (two ignored), Wasm and strict Clippy passed.
Selected and held ShEx validation, schemas and negative syntax passed.
Each raw negative-structure suite retained exactly 1focusRefANDSelfdot
and Cycle2Extra. They are distinct from Mere's manifest gate.

## 2026-12-31 Cross checks on the paired libraries

On T-PC, paired local suppliers. In `ox06/integration`, `mc39` ran
the L17 whole-file and pieces comparison twice per feature set (minimal
with bundled contexts; the same with parallel and query). For 100,000
texts at seed 41 each had 40,480 accepted and 615,867 cuts. For 100,000
at 42 each had 40,501 and 613,264. Both checked statements and errors.
The scale example built. The separate core-pack cost control passed.

Graphshell `gs6`: 23 passes with pinned SHACL. `gs7` and `gs8` exposed
test compilation errors. After adapting those fixtures, `gs9` passed
574 and ignored five with query; `gs10` passed 544 and ignored five
without it. Inker `ik1` exposed private remote-document fields;
`ik2` passed 17 tests including the offline JSON-LD context. Knot
`ke1` and `ke2` each passed 44 version tests, default and all features.
Turnstone `ts14-full`: 2,142 passed, one failed and 17 ignored. The
settings key lacked its storage prefix. After the correction `ts15`
passed 36 related tests. This is not the full Turnstone rerun.

## 2026-12-31 Paired validation and comparison reruns

T-PC, 1.99.0. Turnstone `ts16-full`: after correcting the setting
names, 2,143 passed, zero failed, 17 ignored. This includes writing and
reloading the limits, rejecting zero page size, and loading a preference
without validation fields. `ts16-ont`: seven passed. Graphshell `gs11`:
26 default host and two authoring-owner library tests passed; three
ignored. The authoring controls distinguish language tags and the
direction of grants.

`ox06/scale/reader-q1`: both release reader tests passed. Verified the
individual logs of seeds 59 through 160, 10,000 generated cases each.
All 102 passed: 999,243 accepted documents, 1,407,479 statements and
3,556,334 rejected attempts including reductions. The separate eight
exceptions in the larger differential above are not part of this run.

`ox06/integration/z-suite13.log`: all five external trees clean at
their gitlinks. Raw exit 101, 43 passed and the optimizer suite failed.
Its exact 37 names match both the fork ledger and
`ox06/compare/p10-audit.tsv`. Of 171 actions, 134 matched exactly
and 37 differed only in SELECT * column order. The audit includes
the 102 old divergences. Additional statistics changed 11 plans.
Both sets of 11 controlled comparisons and the answer checks passed.
Median optimized/unoptimized nanoseconds on small fixtures, under
load: 38,753/20,889 for all and 45,335/22,482 for the 102. With extra
statistics: 45,125/21,861 and 51,110/22,908. These include planning
and do not establish speed at scale. See `integration/p10.log`.

## 2026-12-31 Minimum compiler and loader rerun

T-PC local suppliers, Rust 1.99.0. `integration/mc40-all.log`:
25 standalone checks, Clippy and Wasm passed. Query, non-query and
non-parallel query runs passed 376, 186 and 375 respectively; ignored
15, four and 15. Workspace: 69 test summaries, 836 passed, zero
failed, 29 ignored. `mw3c5` ran the scorecard check; 28 measured
rows and the five separate observations held. OWL 2 RL remains
101/126 with 16 failed and nine outside. The raw optimizer exceptions
are a different comparison.

`d75-web1` exposed borrowed names in the permission checks.
`gs12`: 24 native host tests passed with SERVICE and pinned SHACL,
including revocation and invalid sharing. `d75-web2` exposed an
Oxigraph string at the browser's server list. `d75-web3` checked
the Turnstone product web workspace on wasm32-unknown-unknown. Its
independent authority guest passed on wasm32-wasip2 in `d75-web1`.
These were compilation checks, not browser interactions.

Y-PC `Code/testing/mere/standards/l18/s12-06/y2.log`, T-PC
`scale/c3-build.log`. Executable bb6e294ee78b vs L17 5f92de1c8488.
Query enabled; same alternating order and pre-read as the earlier
run. All 42 executions agreed on counts within each input. Medians
of three per small input; one per large input. Peak MB from VmHWM.
This compares against L17, not a benchmark of 0.5 against 0.6.

| Input | Statements | L17 s | Paired s | L17 MB | Paired MB |
|---|---:|---:|---:|---:|---:|
| made_1 list | 992764 | 2.41 | 2.06 | 72 | 72 |
| made_1 graph | 992764 | 3.03 | 2.26 | 149 | 141 |
| made_1 jena | 992764 | 3.05 | 2.31 | 108 | 105 |
| dblp list | 1957900 | 4.66 | 3.88 | 115 | 115 |
| dblp graph | 1957900 | 5.83 | 4.27 | 289 | 277 |
| dblp jena | 1957900 | 5.86 | 4.46 | 197 | 196 |
| made_10 list | 9928668 | 25.22 | 20.69 | 594 | 591 |
| made_10 graph | 9928668 | 30.93 | 23.48 | 1419 | 1428 |
| made_10 jena | 9928668 | 31.57 | 23.49 | 894 | 890 |

## 2026-12-31 Join and solution controls

T-PC, `ox06/scale/planner`, Rust 1.99 release. `verify.py q1` checks
all counts, repeated answers, timing medians and the first matched
pattern on the index. Order: selected upstream b3b209d7, held 58002557,
paired fork d5a33e75 (these three on the in-memory Oxigraph store),
then Mere on its own index. 256 and 1,024 keys; two equal names per
pair. Timings under load include parsing and planning. Each query
has a separate statistics run. These are not the ten-million scale
measurements.

On 1,024 keys, output and median microseconds over three runs:

| Query | Answer | Selected | Held | Paired | Index |
|---|---:|---:|---:|---:|---:|
| All statements | 4097 | 2674 | 2258 | 1827 | 68 |
| Rare award | 1 | 207 | 2788 | 88 | 142 |
| Equal names | 2048 | 345351 | 2686 | 1865 | 1325 |
| Lowercased names | 2048 | 473711 | 2983 | 2235 | 1627 |
| Equal numeric values | 1024 | 1014 | 837 | 938 | 954 |
| Join to four equal numbers | 4096 | 2282 | 2201 | 1908 | 3477 |

On each name join the selected engine emitted 1,048,576 candidate
pairs before the filter, the other three 2,528. At 256 keys: 65,536
and 600, returning 512. The index counted all statements without
emitting pattern rows. All three store runs emitted 4,097. For the
rare award the held first join emitted 1,024 rows and the other
three one.

For 25 solutions and two calls to BNODE with the same label, the
calls agreed within every row. The selected build reused one node
over all rows; each other build produced 25. At 122,500 ordered
solutions, five runs, median microseconds and process peak KiB:

| Engine | Plain | Label | Plain KiB | Label KiB |
|---|---:|---:|---:|---:|
| Selected | 277332 | 233964 | 59664 | 60268 |
| Held | 135701 | 364228 | 32436 | 36968 |
| Paired | 168660 | 299467 | 33804 | 57868 |
| Index | 181550 | 518385 | 16552 | 45704 |

The selected labelled result has different semantics. Its cost is
not a target for correct, distinct solutions. Logs `q1-*.txt`
include the complete intermediate plans, times and row counts.

## 2026-12-31 Superseded compiler checks

T-PC. The 1.99.0 default Inker check (`ik3`) passed. Fourteen
RustPython packages at 3c333958 require 1.100.0. The non-default
experiment passed 30 tests on 1.100.0 (`ik4`). The 1.99 Cleromancy
core target failed on nine native guest references; the root target
compiled. These exposed D77 and D78. Before the repin, renewed source
checks after ten local refreshes covered 115 roots. Metadata alone
does not qualify the builds. The guest-runtime tool is native; its
WASI invocation was an error in the harness and its native check passed.

With Turnstone at 80681fbc and Genet at b5d491af, `ts17-full` passed
2,144 and ignored 17 on 1.99.0; `ts17-ont` passed seven and
`ts17-native` repeated the readback. Murm's foreign-group fixture
now supplies the absent optional persona explicitly. `murmgk` passed
the session and rejection test. No change to admission.

Rust 1.100.0: `z-suite-stable1` returned raw 101 again, with the same
37 projection IDs and 43 other passes. `eds1` passed both SHACL
editions (120 and 609), the library gate (755, two ignored), Clippy
and Wasm. Its isolated test link initially failed because Cargo now
separates compiler outputs. Using the dependency directories in Cargo's
artifact records, `eds1-isolated2` passed all five controls; 178 packages.
`sxs1` passed 562 and 1,437 combined with two ignored; both raw
negative-structure runs kept their two documented exceptions.
Mere `ms41` passed the same 25 standalone checks, Clippy, Wasm, query,
non-query, non-parallel query and workspace counts as mc40; `msw3c6`
matched the scorecard. These precede 40C and are not 1.101 evidence.

## 2026-12-31 Family minimum and authority tests

T-PC, exact Rust 1.101.0 (4fe83d837), local paired suppliers. D77:
507 declarations in 469 manifests, 15 explicit toolchains updated and
30 stable channels unchanged. Cargo metadata for 115 independent roots
reported 491 owned packages at the minimum. The inventory assigns
86 native, 20 WASI preview 2 and nine web roots. Three vendor packages
in the reports are excluded. See `ox06/family/declared101.txt`.

D78: `integration/cl101-core.log` passed both shared tests. The
application in `cl101-app.log` passed all four, including registration
of the approved guest and comparison with native verdicts and refusal
text. Both test targets used their full case lists. The nested release
build used the same local sources on wasm32-wasip2. The split moved
the existing test bodies unchanged; the portable package still has
no resident dependency.

Retinue: all ten roots passed their target checks. `ret101-run`
passed 16 loopback cases including semantic conflict and the lost
response retry. Its fixture takes the token directly from the response
and clears the source as the client does. Woodshed's Hocket and
Redshank had resolved Scenograph f4d9e4c2 instead of 398b24a8.
`ws101-refresh` refreshed those ports and Ringdown. Hocket compiled
on the refreshed sources. Full family qualification remains open.

## 2026-12-31 Additional regression controls

T-PC, Rust 1.101.0. After integrating Mere 1ce3410cc and refreshing
the Woodshed recipe lock, 17 of 18 initial Retinue and Woodshed roots
passed. The remaining root exposed eight errors from importing the host
(storage modules, resident types, recording and wake clients). See
`family/d77-first-b` under the local ox06 evidence. D79 addresses that
boundary. Rudof `ed101a` passed 120 and 609 SHACL cases on the paired
source. Both unit-test feature sets then failed the three new controls
for parsing source constraints, cloning reports and sharing the data
common to findings. Keep these failed runs separate from the retests.

## 2027-01-01 Retained checks

T-PC, 1.101.0, local sources. The ox06 integration z101 runs gave
474 passes on ten libraries with all features, 342 on six with default
features and 86 on the store without RocksDB. Strict Clippy passed.
The first unknown-unknown invocation omitted the randomness backend;
the browser configuration with oxigraph/js passed. The native and WASI
executions of six query shapes each passed at 4096 and rejected 4097
with and without optimization (24 per platform). Node v22.12.0 executed
the digest-checked WASI binaries on T-PC: errors 5, construct 2,
limits 13, flat 4 and large cells 4, all passed. Logs z101-depth,
z101-unknown, z101-js and z101-wasi distinguish the runs.

Rudof 20cf752cf: ed101b gave 120 and 609 raw passes, then 1076 tests
in each SHACL feature configuration, including the three regressions.
Strict and reduced-feature lint, Wasm, the 178-dependency isolated
closure with five checks and 755 library passes (two ignored) passed.
sx101a: 562 and 1437 passes (two ignored in the latter), including
the same two raw negative-structure exceptions as before, outside
these unit counts. Additional local comparisons from b34cde49,
held101b: 46 passed and 36 failed. Adapted the scope import and
checked release of call depth by a fresh one-call expression at depth
one instead of inspecting a removed private counter. After the initial
repairs held101c gave 58 passes and 24 failures; the order-dependent
condition check also requires attention. These include diagnostic
assertions and are not a count of W3C failures. Parameters params101b
had seven regressions; params101i accepted an empty language range.
The six malformed-shape tests passed at params101j, including D80.
These results precede the next complete retest.

### 2027-01-01 Paired minimum

T-PC, 1.101.0, local suppliers, ox06/integration. Woodshed ws42b:
six passes, seed and reopen in separate processes. ws42host: 34
passes and two ignores, one exercised as a child by its parent.
The isolated keeper remained ignored. family/d77-first-c: 18 roots
across Retinue and Woodshed resolved and built. Inker ik101a: 30
Python engine tests passed.

Mere 1ce3410cc plus local changes: m101a-all passed Clippy, 25
standalones, query (376, 15 ignored), bundled contexts without query
(186, 4), query without parallel (375, 15), workspace (842, 29)
and browser Wasm compilation. eng101a: strict, feature and Wasm
checks passed, 20 rule tests, 283 library passes and one ignore.
msx101a: 52 tests, ShEx rows 1309 twice, 484, 105 and 19 with
zero failures and skips, Wasm passed. In sh-101a the two result
columns respectively gave 664 and 370 passes in 677 rows. Other
outcomes were skips. Inference passed 48. These are not 677 full
passes on both sides. msw3c101a stopped at a missing active_nodes
import during a source move, not a qualification result.

Rudof ed101f: raw suites passed 120 and 609. Both SHACL builds
failed the message precedence and expected predicate tests. Strict
lint rejected five tests behind a combined test and feature guard.

### 2027-01-01 Shape and query controls

T-PC 1.101.0. Rust tests in closed101a and reif101a failed on the
undeclared shape, writer and annotation cases. In reif101b all seven
focused controls passed. Rudof 08f8be0ef, ed101h: 120/120 and 609/609
raw, 1096 passes with each feature selection, 755 library passes with
two ignored. Strict, reduced-feature lint, lean, browser Wasm and
five isolated checks (closure 178) passed. The rule path check and
both custom message tests are included. The local overrides are not
part of the commit.

held101d: 64 of 82 controls passed. held102a: 73 of 82, including
the switch to the selected processor's registration of query
functions and explicit targets, and diagnostic translations. The
harness uses Cargo's SHACL test compiler arguments with the earlier
cases in a separate module. It recompiles inside the same target
without altering a library or a test in the checkout. This is not
nine new library fixes. tm101a exposed six further failures for
target focus, path substitution, prefix declarations, builtin
function names and lexical forms. tm101c passed those six.

Mere m101a-release: scale compiled and core_pack_boot_cost ran.
In each of the bundled-contexts and parallel query builds seeds 41
and 42 matched the whole-document result for 100000 inputs each.
The seeds exercised 615867 and 613264 cuts, respectively. These
earlier local builds are not final supplier qualification.

### 2027-01-01 Report detail and comparison

T-PC, Rust 1.101.0, local suppliers. msw3c101b and msw3c104a:
`python3 scripts/spec_results.py --check` exited 0. All 28 rows
held (10,218/10,243). The RL row remains 101/126 with 16 failures
and nine outside its profile. Separate observations: supplementary
16/16, Direct 9/9, RDF 5/5, original labels 244/273, reviewed
grammar 273/273.

m101a-compare, p101a: the raw Oxigraph suite exited 101, 43 passed
and the optimizer group failed. All 37 differing projections were
SELECT * column order. The other 134 plans matched. The audit covers
the 102 held differences, two sets of 11 controls and 11 changes
with additional statistics. Both data sets had 168 ordinary answer
comparisons, two controlled services and one unregistered extension
checked for refusal and compared with a stub. For the 102 the median
optimized and unoptimized times were 48,110 and 21,064 ns on the
primary set, 44,819 and 23,970 ns on the other. An explanation of
the difference is not a speed improvement.

tm101d exposed the cycle via a query, tm101e passed all nine controls.
cm101a failed two of three, cm101b passed all three after ending the
expression line. The 82 older regressions ran separately: held104a
passed 80. The list check expects a single detail for three identical
bad members. The other test still expects the old retry failure for
RAND and blanket refusal of GRAPH. D61 now evaluates the argument at
call time and finds no rows in an empty named scope. The unknown call
and the recursive call still fail, the latter as incomplete at depth 64.

The release differential sweep-agree-r101a on seeds 14 to 17
(90,000 inputs apiece) reproduced sweep-agree-1 byte for byte.
275,150 documents agreed, with 207,345 statements and 1,828,488
joint refusals including reductions. The same eight exceptions
remain. This is separate from the reader's generated suite.

Mere m104a passed two new detail and message controls. m104-all had
69 passes, four failures and one ignored. After the target group and
ordering corrections, m104g had 73 passes, one failure and one ignored.
m104h isolated the variation between full checks. On four shapes and
15 statements m104i observed one set of 23 top-level findings but
seven sets of explanations, with 36 to 39 direct details, in both
series (64 full and 64 accelerated checks). The strict repeat test is still
in the checkout. The observation run is not a pass of that test.
m104-wasm and m104-owned passed for the SHACL package. An additional
strict dependency lint stopped on two missing Errors sections in
mere-rdfc. These were intermediate inputs. Recheck after integration.

Rudof e9ef9bd58, ed104a: 120/120 and 609/609 raw cases, 1,105
passes with each feature selection, 755 library passes and two ignored.
The hidden dependency and trailing comment controls passed. Strict,
reduced and default lint, lean compilation, browser Wasm and five
isolated controls (closure 178) passed. The two local Cargo overrides
are outside the commit. This does not settle the two older assertions
in held104a or the recursive explanation in Mere.

### 2027-01-01 Completed reader and family runs

T-PC, exact 1.101.0. reader-r101a: both controls and all 102 release
seeds (59 through 160, 10,000 inputs each) passed. Each seed's totals
matched reader-q1. Including reductions: 999,243 agreeing documents,
1,407,479 statements and 3,556,334 refused attempts.

d77-first-c and d77-rest: rechecked resolved sources, metadata and
individual logs. 113/115 completed successfully (84 native, 20 WASI
preview 2, nine browser). Genet resolved Bole fdfce17b without the
module interfaces its source uses. Updating the existing main
dependency to bdba00ea exposed missing GStreamer development files.
The other failure was softbuffer without a Linux backend on the
Windows-only demo-servo-iced. Both failed logs are retained.

### 2027-01-01 Recursive traversal

T-PC, Rust 1.101.0. A direct Rudof test reproduced the varying
explanation without Mere (ru105-red). After ordering, m105a passed
the three selected cases. m105b: 76 passed, one ignored, including
the repeated lists and reversed input under both recursion modes.
Of 1,200 generated cases 780 had findings and 296 did not; 115 had
a cycle. A second 1,200 included 972 with a cycle. This comparison
still excluded some recursive differences; it precedes the stricter
comparison and final storage changes. ru-ed105b passed the direct
tests but failed three lint gates on shared vectors.

O-PC, wgpu-graft 3c276eb, iced105a: checked the 15 candidate manifests
against T-PC, then checked demo-servo-iced with all workspace targets
under 1.101.0 on Windows MSVC. The check passed. Restored the original
manifests and verified a clean checkout. Together with the Linux,
browser and WASI checks that accounts for 114 of 115 build roots
before the latest family edits and final resolution.

### 2027-01-01 Comparison without exclusions

T-PC, 1.101.0, local only. Rudof a43490c04 (ru-ed105c) passed
120 and 609 raw cases, 1,107 tests under each feature selection,
755 library tests with two ignored, all three lints, Wasm, lean,
five isolated controls (closure 178) and 82 adapted held cases.
Mere m105c compared full nested findings without filtering recursive
cases or exempting circular reports from RDF comparison. Seed
410051, 76 passed, one ignored. The runs of 1,200 each included 102
and 965 circular cases respectively, the first with 800 reports
with findings and 273 without.

ru-extra106a: four of nine additional cases passed. Two implicit
targets, two rule cases and the order of written conditions failed.
No intervening SHACL fix at Rudof dfd24d19. ru-extra106b passed the
nine and 25 focused tests, including the inherited property and
negative checks across serialization and the subgraph sinks.

After integrating Graphshell 6eb3121c, ts105-red lacked the joint
interface from Eidetic. Updating that branch to be8b8f40 exposed
six spareval errors in ts105-red2 (sha2 0.10.9 vs md-5 and sha1
0.11). The ranges were unchanged at upstream 7e6528bc. Oxigraph
98eba2df restores upstream 7d2dfd26's 0.11 requirements. ts105-red3
built spareval with sha2 0.11.3. z106a passed 120 evaluator and
optimizer tests and strict clippy. Raw suite exit 101: 43 passed,
only the optimizer comparison failed. Its 37 cases exactly match
the SELECT * column differences in the prior 171-case p101a audit
including the 102 held differences. Not a fresh timing run.

### 2027-01-01 Saved detail and pre-binding

T-PC 1.101.0. Graphshell gs106a, after resolving Eidetic be8b8f40:
25 host tests including the two recursion modes and shared clock;
574 query and 544 plain with five ignored in each. Turnstone ts106a:
16 passed, one ignored. The list case closed the store, removed its
shapes file and reopened the original. The native test then passed
using a test window and wgpu readbacks. Checked views106a/details.png:
the three details each show both English and French, as does the
parent. The added nested reference control in ts106b failed because
the fixture interned the unquoted IRI, not its RDF spelling. Corrected
the fixture; require the rerun. The 50,000-row sparse test used
161,154 bytes in 52 pages before edits (3,972,482 uncompressed).

Rudof 212524611, ru-ed106c: raw 120 and 609, both configurations
1,114 each, strict, lean, Wasm and 82 plus nine retained cases passed.
ShEx passed 562 tests. Both raw negative-structure runs retained the
same two exceptions. Combined run 1,436 passed, one failed, two
ignored. CoShaMo passed en_US to a parser that must now refuse it
before conversion. A separate pre107a test showed the converter
accepts the partial range en-x as a language stem. Check the parser,
the converter's well-formed partial input and its malformed direct
input separately. pre107red reproduced two missing pre-binding checks.
Mere m107direct passed nine cases including inactive validators, the
blank path matcher, nested terms and recursion, owned strict lint
and browser build. These are local, intermediate results.

### 2027-01-01 Nested checks and traversal cost

T-PC, Rust 1.101.0. On Turnstone b70d9264 plus local changes, ts107c
passed 17, one ignored, then the separate native test passed. The
corrected nested-reference test checked parent links, message order
and forward-link refusal. Checked views107c/details.png. The sparse
edit reused 47 of 52 pages and wrote another 18,168 bytes. The
same 50,000 rows took 3,972,482 bytes before packing and 161,154
afterwards. On Graphshell 6eb3121c plus changes, the prior host
success hid ten guest failures on 1.100. With the 1.101 tool
directory first in PATH, guest108a passed the host workspace and
all ten release builds (app 4, authority 1, document 2, mod 2, block
1). The initial hook inventory missed registrations in Git config.
All 27 configured roots have their declared hooks. Emblem only
declares pre-commit; Soothsayer has no hook configuration.

shacl-time108b, debug, seed 410051, three alternating pairs. Compared
the earlier workspace binary with the new standalone one. In 100
ordinary cases the median elapsed time was 1.36 then 1.33 seconds
and peak RSS 37,864 then 37,656 KiB. In 100 circular cases it was
2.41 then 2.54 seconds and 31,724 then 31,524 KiB. The memory-limit
test passed in both. Each completed the cancellation check on 500
pairs, once per binary. Two new recursive-detail controls passed
three times. Different feature sets and more comparisons make this
a workload comparison, not the cost of sorting alone. The first
timing script missed counts on the test-name line.

ru-ed107c, raw 120 and 609 passed. Each feature run had 1,117
passes and one failure. The SERVICE fixture expected a constraint
with ^$PATH to compile. The original query cannot parse with a
variable under the inverse operator. Keep this separate from
whether a SERVICE can ever run. Both retained groups (82 and nine),
the five isolated controls, strict lint, Wasm and lean checks
passed. The library passed 755 with two ignored. sx107c-combined
passed 1,437 with two ignored including the corrected CoShaMo
tests among the passes. Mere's count script passed eight unit tests.

### 2027-01-01 Rust 1.101 paired gate

T-PC, Rust 1.101.0. Fetched all 28 current mains (fetch108a).
Oxigraph 98eba2df, Rudof 212524611 plus the language and query
changes (the language tests and their documentation now in
f767d02e1), Mere 1ce3410cc plus the migration. Local sources.

- z108a: strict Clippy, 474 library passes with features and 406
  with defaults, 86 store, 97 default evaluator. Browser js passed.
  Native and WASI each passed 24 boundary cases (six shapes, 4,096
  and 4,097, optimizer on and off). Both passed the same 28 optimized
  error, construct, limit, flat sequence and large-cell tests.
- m108a: Clippy, all 25 standalone checks, query 376/15 ignored,
  without query 186/4, without parallel 375/15, workspace 846/29,
  browser build. The held rule digests and host grants passed.
  eng108a passed strict, features, 20 rule and 283 library tests
  (one ignored) and Wasm. Core pack boot passed in release.
- msw3c108a exited zero. All 28 main rows (10,218/10,243), five
  supplementary rows and suite revisions match. The remaining 25
  comprise 16 RL failures and nine outside RL. msx108a: 52 tests,
  1,309 validations each in ShExC and ShExJ, 484 schemas, 105
  negative syntax and 19 negative structure. sh-108a: all 677
  SHACL pairs matched sh-101a by individual case. Full 664 passes,
  accelerated 370, other entries skipped. All 48 inference cases
  passed. Two 100,000-text L17 seeds in both builds matched: 41
  had 40,480 accepted and 615,867 cuts, 42 had 40,501 and 613,264.
- direct108b: seven Turnstone ontology, 17 gather, 44 Knot version
  tests in each configuration, one Murm session and rejection test.
  Knot's lock changed; the 61 previous named suppliers retained
  their versions and sources. In the full Turnstone run, two menu
  tests failed. ts108b-menu repeated both apart from the suite:
  Enter activates the personal panes picker instead of Reload and
  three moves reach Map instead of Roster. c259c842 inserts the
  picker before the existing rows. This is outside the saved
  report path. The first direct command attempted to give a Rustup
  selector to Cargo itself; the rerun verified both executables.

### 2027-01-01 Guest sources and large results

T-PC, Rust 1.101.0. m108a-compare and rawmatch: 171 plans including
all 102 held differences, 134 exact, 37 SELECT * column order only,
11 changed with additional statistics. Raw upstream still reports
one optimizer group failure with exactly those 37 IDs and 43 other
passes. The queue stopped before the last build: its log name was
already used by the scale example. probes108a compiled the three
instruments separately. The broad 90,000-input sweeps at 14 to 17
were byte identical to sweep-agree-1, including all eight differences
classified on December 28. Separately, reader-r108a passed both
controls and the 102 seeds at 10,000 each. All matched reader-q1
(999,243 documents, 1,407,479 statements, 3,556,334 refusals with
reductions).

direct108b Turnstone finished with 2,154 passes, three failures and
17 ignored. In addition to the two menu tests above, the shortcut
test compared the display label to the new stable command key.
All three failures repeated in isolation. other108a passed the same
342-test Oxigraph combination, six Woodshed recipe tests and separate
seed and reopen. The Cleromancy application passed four. A request
for its separate core package at the root failed; cl108b in core/
passed two. Checking guest locks after the tests found the old
supplier 58002557 inside both the Cleromancy and Turnstone authority
guests. guestpair108a supplied the same local overrides at the nested
Cargo calls. Turnstone shared sessions passed two (two child entries
ignored by the direct invocation) and Cleromancy all four. Reopened
metadata and locks show the local graph, Mere and six local Oxigraph
packages in each guest, 192 and 266 packages respectively.

- cells108a: the 61,509,242-byte result stalled for 38.385 ms. Three
  repeats at 38.152 to 39.407 ms. ORDER BY reached the 15-second
  time limit. With a diagnostic 40-second ceiling it returned all
  8,996,019 rows in 17.23 and 17.18 seconds. lit109red failed both
  allocation reuse and shared cancellation. lit109green passed both.
  cells109a still missed the sort cutoff. One focused run had a
  14.500 ms gap. Replaced intermediate strings when unpacking terms.
- cells109b: same original 15-second ceiling. ORDER BY completed
  8,996,019 rows in 14.74 seconds. The first 100 took 199.75 µs.
  All 18 shapes matched the held result checks, maximum gap
  9.459 ms. In the cancellation passes the maximum gap was 917 µs,
  observation under one µs, return at most 16 µs. Cleanup is separate,
  up to 37.06 ms on cancellation and 75.95 ms on the full runs.
  Group concatenation returned 313 rows, largest 61,509,242 bytes.
  In six diagnostic repeats the maximum gaps were 5.822 to 5.958 ms
  and included the caller dropping the returned value.
- bench109b, one and ten million generated quads: loads 451.3 ms and
  5.90 s. At ten million 1,694,213 statements/s, longest wait to stop
  a load 22.8 ms, first 100 rows 110.3 µs. Whole process peak
  4,397,532 KiB, not a measure of the load alone. Planner r109b:
  selected, held, paired, and Mere index matched the generated answer
  checks. For the scope control the selected base counted one identity
  in 25 rows, the others all 25. The equal-value size 1,024 case
  took 258,765 / 1,246 / 1,450 / 1,069 µs in that order. These are
  local measurements, not fresh resolution against published forks.

### 2027-01-01 Checks after the transfer fix

T-PC, Rust 1.101.0, still on local sources.

- m109b: all 25 standalones, Clippy and Wasm passed. Tests
  passed/ignored: query 378/15, without query 186/4, without
  parallel 377/15, workspace 848/29. The engine passed 285/1 and
  20 rule tests. ShEx passed 52. SHACL matched the held result for
  each of the 677 cases: 664 full passes, 370 accelerated, the
  rest skipped. Inference passed 48.
- msw3c109b: scripts/spec_results.py --check exited zero. All 28
  ledger counts held, 10,218/10,243. The five additional OWL rows
  also held: supplementary 16/16, Direct 9/9, RDF 5/5, labels
  244/273 and grammar 273/273. Both L17 configurations matched on
  100,000 texts for each of seeds 41 and 42. The rebuilt agreement
  probe was byte-identical to probes108a. The p109b comparison
  accounted for the same 171 optimizer cases, including the same
  37 column order differences in the raw suite.
- gs109b: Graphshell host 25, query 574 and plain 544 with five
  ignored in each of the last two. cross109b: Turnstone saved
  reports 17 and one ignored, then ran that native test separately
  and viewed the three details and both languages on reopen.
  Ontology 7, Inker gather 17. guestpair109b: Turnstone two
  shared-session tests and Cleromancy four authority tests.
  Verified six local Oxigraph crates, Mere and incipit-graph
  within the 192 and 266 packages of the respective guests.
- fetch109b: all 28 bases matched their fetched main branches.
  fmt109b: 245 touched first-party Rust files checked, longest
  594 lines. aff109b: 24 of 26 affected roots built. Knot and
  Woodshed lacked mere_source_edit::joint. Updated the untracked
  resolutions of Eidetic main from 256718ca to be8b8f40 through
  mere-edit without changing declared pins. aff110a: 17 Linux,
  six WASI and three browser roots built and passed source checks.
  Knot passed 44 each with default and all features.
- guestpair110a: Woodshed storage passed 34, two ignored (the
  embedded child runs separately, the custody check needs an
  isolated keeper). Traced both nested release builds. Rechecked
  both guest graphs with the unchanged guest lock: music, 201
  packages, component 9a749a3c; listening, 204, component 67ac30ef.
  Each resolved all six Oxigraph packages, Mere and incipit-graph
  from the intended checkouts. These are local qualification
  results. The published-source retest remains open.

### 2027-01-01 Predicate checks in both SHACL editions

T-PC, Rust 1.101.0, Rudof ff5ffebb1 with the local Oxigraph
98eba2df. Checked the results of ru111a and its individual logs:

- ed111a: 120/120 and 609/609. The normal and no-default-features
  tests each passed 1,120, including the corrected service example,
  the invalid inverse shorthand and the independent service detector.
  Five isolated tests passed without the store. The library run
  passed 755 with two ignored. Lint, lean and Wasm checks passed.
  Previous comparisons passed 82 and nine.
- sx111a: 562 passed, combined 1,437 with two ignored. Both ShEx
  manifest revisions passed their own validation sets in each syntax:
  1,195 on a2f67d66 and 1,309 on 1d011178. They passed 444 and
  484 schemas respectively, and 105 negative syntax cases each.
  Both negative structure runs passed
  17 and still accepted 1focusRefANDSelfdot and Cycle2Extra.
  Mere checks the two additional refusals.
- m111a-reverse ran the incoming and outgoing edges together on
  Mere's index. Only the incoming subject was reported. Both
  editions rejected ^$PATH and separately identified SERVICE in
  the invalid query. All eight result-script tests passed.
- ts111a passed the three revised Turnstone keyboard checks and
  four menu controls. The first row now opens Personal panes.
  Reload and Roster are reached by their labels. The isometric
  command key is distinct from its label. This was a focused run.
- gen111a: the installed GStreamer version matched all three
  development packages. Verified the package signatures and used
  a private directory. Genet reported 136 compilation errors with
  Vano 64c0e663. Refreshed the existing main dependency to 98a627d0
  through nova_vm. gen111b reached the missing orc-0.4 development
  dependency of GStreamer Video. GL also requires gudev-1.0.

### 2027-01-01 Local checks after correcting PATH

T-PC, Rust 1.101.0. Oxigraph 98eba2df and Rudof ff5ffebb1.
Evidence in ox06/integration and ox06/family. These are local paths.

- z111a: strict and JS checks passed. Library 474, plain 406,
  store 86, plain evaluator 97. Native and WASI both checked
  the 4,096/4,097 boundary in 24 controls and 28 release cases.
  The raw suite exited 101: 43 passed, one optimizer group failed.
  Matched the failing IDs against all 171 operations in p111a,
  including the 102 held differences. 134 exact, 37 SELECT *
  column orders only. Extra statistics changed 11 plans.
- m111a: 25 standalone checks, strict lint and Wasm passed.
  Query 378/15 ignored, without query 186/4, without parallel
  377/15, workspace 849/29. Engine 285/1 and 20 rule checks.
  ShEx 52. All 677 SHACL case pairs matched (370 in both,
  294 only in the newer edition and 13 skipped in both).
  Inference 48. Both L17 modes agreed for seeds 41 and 42:
  100,000 texts apiece, 40,480 and 40,501 accepted.
- The scorecard check held 28 W3C rows at 10,218/10,243.
  The 16 RL failures and nine outside the profile remain distinct
  from the extra OWL rows: supplementary 16/16, Direct 9/9,
  RDF 5/5, labels 244/273 and grammar 273/273.
- gs111a: 25 host checks including the grant boundary, 574 query
  and 544 plain (five ignored each). direct111b: Inker 17 gather
  and 30 Python, Knot versions 44 in each configuration, Murm one
  and Cleromancy portable two. direct111a stopped on a busy checkout.
- ts111b: Turnstone 2,157 passed, 17 ignored. Three keyboard checks,
  17 kept-report tests and the ignored native window test ran separately.
  Three nested builds used the candidate pair. The guest binary
  (756c796b) and lock (d512d71b) matched the previous run. Checked
  viewsts111b/details.png (bf77f83f) for three details and two
  languages.
- gen111c: the missing private pkg-config dependencies have runtime
  libraries on T-PC. Used the signed development headers and native
  system-deps paths, without further downloads. The C probe reported
  headers and runtime 1.28.10 and ldd -r found all symbols. The Rust
  bindings compiled. The Unix renderer referred to NativeDisplay
  without importing it since 5c3af8ca0f2.

### 2027-01-01 Family minimum and fork comparison

- T-PC gen111d checked Genet b5d491af with the floor edits and the
  Unix display import. All targets finished on Rust 1.101.0 (871
  packages in metadata). gen111e checked the renderer separately
  with the three features disabled and with EGL, X11 and Wayland
  together. The header and runtime versions are in the preceding
  entry. The extra orc and gudev development downloads were unnecessary.
- Rechecked the d77-first-c and d77-rest logs against the inventory:
  84 Linux, 20 WASI and nine browser checks. Genet and Windows
  iced105a complete the initial 115. This is cumulative coverage
  before fresh resolution. fmt111a counted 249 edited Rust sources,
  all within 594 lines. For three Turnstone tests the rustfmt
  differences were identical before and after the test changes.
- direct111c: seven Turnstone ontology tests. recipe111c: all six
  standalone Woodshed tests. A second process reopened the store
  with edits, selections, evidence and source Set intact. Then
  ff112a integrated Woodshed 7814c414 and Isocosm a651232c. Checked
  the Isocosm index against both changes. Its only remaining local
  difference is the toolchain line.
- Rudof rwin111-red failed on a canonical Windows drive name.
  rwin111-green passed nine manifest runner checks and three
  deep recursion tests on Linux. Commit fe3846851. This checks
  Windows spelling on Linux, not a native Windows run.
- rdeps111a checked all targets of rudof_cli, shacl_testsuite,
  shex_testsuite, shex_validation and pgschema. Mere's local
  resolution now has only dirs 7, TOML 1 and itertools 0.15 for
  those names. No tabled_derive. Rudof's separate development
  workspace still has other itertools versions from third parties.

### 2027-01-01 Repeat local gates with the shared dependencies

T-PC, Rust 1.101.0. Code through Oxigraph 98eba2df and Rudof
a49b111b9. The next commits (7c342cdc and d0e1e44bf) change
only the two upstream ledgers. No published revision is implied.

- gen112a: after 50A, checked the signatures again and used the two
  matching packages in the private test directory. pkg-config found
  orc 0.4.41, gudev 238 and GStreamer 1.28.10. The C probe, Genet
  workspace and both renderer checks passed by ordinary lookup.
- ru112a: ed112a passed 120/120 and 609/609, both 1,120-test
  configurations, five isolated tests (165 packages in the dependency
  closure), strict lint, lean and Wasm. Library 755 passed, two
  ignored. Nine runner tests passed. The two compatibility runs
  passed 82 and nine. rdirect112a passed 71 in prefixmap, rudof_iri,
  rudof_config and dctap. sx112a passed 562 and the combined run
  passed 1,437 with two ignored. Verified 1,195 in each syntax
  and 444 schemas on a2f67d66, 1,309 and 484 on 1d011178. Both
  passed 105 negative syntax and 17 of 19 negative structure checks.
  Checked the two names: 1focusRefANDSelfdot and Cycle2Extra.
- m112b-queue (logs m112a) repeated the direct reverse test,
  eight script tests, all 25 standalone builds, strict and Wasm,
  query 378/15 ignored, plain 186/4, serial 377/15, workspace
  849/29, engine 285/1, rules 20, ShEx 52, the 677 SHACL pairs
  and 48 inference cases. spec_results.py --check exited zero.
  The 28 counts, five extra OWL rows and both pairs of L17 seed
  results match m111a. p112a confirmed the same 171 comparisons,
  37 column orders and 11 changes with statistics.
- sweep111a: release s12_agree 0043d4e9 also matched the c112a
  binary. Seeds 14 to 17, 90,000 inputs each. Compared the entire
  output byte for byte with sweep-agree-1, including the eight
  differences described on 2026-12-28. reader-r111a: two tests
  and the earlier differences control, then all seeds 59 to 160
  matched individually. Totals: 999,243 accepted, 1,407,479
  statements and 3,556,334 matched refusals including reductions.
- guestpair112a: Cleromancy authority four, Woodshed storage 34
  with two ignored. Checked the nested builds and their locks.
  Resolved Mere, incipit-graph and six local Oxigraph crates in
  both applications. Both Woodshed guest binaries match 110a.
  recipe112a passed six and reopened the seeded store in a second
  process. gs112a passed 25 host, 574 query and 544 plain, five
  ignored in each library configuration. The ff112b and aff112a
  checks cover the 22 Isocosm and Woodshed build roots after
  merging main. These are repeats, not additions to the 115.

### 2027-01-01 Consumer and load checks for the local pair

- T-PC ts112a: 2,157 passed and 17 ignored, three keyboard controls,
  17 kept reports plus the separate native check. Viewed details.png
  (9ef9626a): the original explanation retained the three failing
  positions and both languages. Checked three nested calls, the same
  guest binary and lock as 111b.
- aff112a and aff112b verified 17 native, six WASI and three browser
  roots including the Graphshell browser control. guest112a rebuilt
  the ten nested guests (4, 1, 2, 2, 1) and checked the release output.
- ff113a integrated Dramatis d58a909, Genet a4ad7e833b3, Isocosm
  d515f31c and Woodshed bcb300fb. Added the minimum to pattern-export
  and midi-export-guest and used the same compiler for the latter.
  The new independent root built for wasm32-wasip2. The first wrapper
  expected 116 lines. It also printed three vendor rows. audit113.py
  checked the three by path and verified all 116 owned roots (494
  packages). Checked the actual logs for all 26 rebuilt roots.
  Repeated the Woodshed native tests after merging: 34 passed, two
  ignored. Both nested builds used the pair. All six recipe tests
  passed, including separate seed and reopen checks after the tests.
- cells112a: all 18 longer queries stopped within 10 ms. Maximum
  check gap 9,354 microseconds on the full runs and 853 on cancelled
  runs. The first hundred rows took 148 and 143 microseconds. The
  61,509,242-byte cell matched, and the full sort of 8,996,019 rows
  took 14.66 s. full112a: generated one and ten million in 444.5 ms
  and 5.67 s for loading, maximum load stops 1.9 and 8.5 ms.
  The quiet check postponed the following planner run.
- Y-PC l18_113a.log (53659571): T-PC release binary 11735d68
  and L17 5f92de1c. All 42 observed counts matched. Another job
  started after the initial idle check. The indexed dataset brief
  distinguishes this comparison from a quiet run.

### 2027-01-01 Two published suppliers

- T-PC, Rust 1.101.0. The four-way planner run r112a repeated
  the comparison with selected upstream, held fork, paired forks
  and the Mere index. The scope case returned 25 rows. Selected
  upstream reused one blank node across them. The other three gave
  25 distinct nodes each. At size 1,024 the equal and computed joins
  each emitted 1,048,576 rows upstream and 2,528 on the other three
  before filtering to the same 2,048 matches. The skew case found
  the same single answer. These counts do not establish a timing
  advantage in every case.
- Graphshell 56ecdcf6 added mere-places. Seven domain-store tests
  passed. The host, query and plain runs passed 25, 574 and 544,
  the latter two ignoring five each. All ten affected roots
  resolved and built (nine native and one browser). floors114a
  checked 495 owned packages in 116 roots, excluding three vendor rows.
- Pushed 7c342cdc88f58de0d47f3c35783738c29fc0ad0c to mark-ik/0.6,
  retaining 58002557 on mark-ik/0.5. After fresh resolution,
  zgit114a (lock c3ee3a4f) passed strict, JS, native depth and WASI.
  Library 474, plain 406, store 86, plain evaluation 97, release
  28, combined planner and evaluator plus limits 133 and the six
  libraries 342 passed. The raw runner exited 101, 43 passed and
  one optimizer group failed. Compared all 171 plan pairs with
  p112a. The only differences were 37 projections with different
  column order. All 102 historical comparisons accounted for.
- Rudof resolved all 12 Oxigraph packages exactly once at 7c342cdc.
  rugit114a (lock 2f5bb3f6) checked all targets of the CLI, both
  runners, shex_validation and pgschema. Both SHACL suites passed
  (120 and 609), both feature runs 1,120, library 755 (two ignored),
  compatibility 82 and nine, isolated five (closure 165). Strict,
  lean and Wasm passed. ShEx 562, combined 1,437 (two ignored).
  Both syntaxes passed 1,195 and 1,309 on their respective revisions,
  schemas 444 and 484. Both passed 105 negative syntax and 17 of 19
  negative structure cases. The same 1focusRefANDSelfdot and
  Cycle2Extra differences remain covered at the Mere boundary.
- Fast-forwarded mark-ik/main from b34cde49 to
  81cd57effb2cf1bd992064583544995294742076. The integration has
  the verified d0e1e44bf tree and the prior public tip as second
  parent. Both supplier lock digests held through their checks.
  Neither temporary resolution was committed to upstream's lock.

### 2027-01-01 Mere against the published suppliers

- T-PC m115a on 1ce3410cc plus the migration. Full update on Rust
  1.101.0. Checked the Git sources in the 572-package graph. The
  b5929041 lock held through the last reader comparison. The
  25 standalone builds, strict lint, browser target, eight scorecard
  tests and the incoming-path control passed. Query 378/15,
  plain 186/4, query without parallelism 377/15 and workspace
  849/29 (passed/ignored). Engine 285/1, rules 20, ShEx 52.
  The 677 SHACL pairs and 48 inference checks held.
- The scorecard comparison exited zero. All 28 primary counts held:
  10,218 of 10,243. In the RL row, 16 failures and nine cases
  outside the profile. Separately, the five additional measurements
  remain 16/16, 9/9, 5/5, 244/273 and 273/273. The separate rows
  are not added to the primary score.
- p115a accounted for all 171 optimizer comparisons including the
  historical 102. The same 37 projections differed only in order.
  Across the 171, optimized and unoptimized medians were 36,498 and
  18,034 ns respectively. Preserving answers does not imply a
  performance improvement on the small cases.
- L17 seeds 41 and 42: 100,000 texts each. 40,480 and 40,501
  accepted, with 615,867 and 613,264 cuts. S16 seeds 14 to 17
  reproduced the earlier output byte for byte including the eight
  known differences. Reader seeds 59 to 160 matched individually:
  999,243 documents, 1,407,479 statements, 3,556,334 matched
  refusals. The earlier differences control also passed.
- Y-PC l18_115a.log (7ef1d537). Reader 5b1650d0, L17 5f92de1c.
  Same nine input digests, 42 counts matched. See the
  [load measurements](../../mere_docs/technical_architecture/2026-11-09_indexed_dataset_brief.md#2027-01-01-the-oxigraph-06-development-reader-s12-and-l18).
- The Windows-only iced check used the 15 matching wgpu-graft
  manifests and the same 733-package resolution as T-PC (dc86c658).
  The ESP libclang could not parse MSVC headers. Retried with
  the installed Windows LLVM 21.1.8 in the test process. The
  all-target check passed. The original manifests were restored.
  The Unix GStreamer check used the matching development headers
  without installing them system-wide. The renderer compiled
  separately both plain and with the three GL features.
- post115a: the first 100 rows took 201 and 161 microseconds. All 18
  long queries met L6. The longest intervals between token checks were
  8,814 microseconds on complete runs and 898 on cancelled runs.
  Cancellation returned within 23 microseconds of detection. The
  61,509,242-byte cell matched. The complete 8,996,019-row sort took
  14.94 seconds. Releasing memory is separate from returning the stop.
- Full loads at one and ten million took 446.7 ms and 5.75 s.
  Longest load stops 1.9 and 22.7 ms (L4 budget 50 ms).
  The four-way check r115a used the Git sources b3b209d7,
  58002557 and 7c342cdc, plus the newly built Mere index. The scope,
  join and answer counts matched r112a, including the upstream reuse
  of a single blank node. Concurrent builds during the planner check
  preclude treating its times as a controlled comparison.
