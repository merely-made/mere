# Conformance ledger

Opened 2026-11-09 by P0 of the [engine split plan](../implementation_strategy/2026-11-07_engine_split_plan.md).
Rule (plan, Constraints, "Standards follow the suites"): engine capabilities ship behind a ledger
row (spec revision or pack version, supported profile, fixture suite, result), and no capability
is claimed without its row. Rows are appended or revised when a suite is rerun; a rerun states its
date and the adapter commit. Run evidence (commands, per-manifest counts, failing test names) is in
the [receipts](../../archive_docs/receipts/2026-11-07_engine_split_plan_receipts.md), not here.

## How a result is scored

- **Harness**: `crates/graph/engine/tests/w3c_conformance/` (`main.rs` and its modules) (package `mere`, lib
  `mere`; moved from `crates/graph/linked-data` by engine split P5 L2, 2026-11-12). Ignored by default. A missing suite is an error (until 2026-12-24 it was skipped). Command:
  `cargo test -p mere --features query --test w3c_conformance -- --ignored --nocapture`
  (`W3C_VERBOSE=1` lists failing tests). Without `--features query` the same command runs the RDF and JSON-LD
  rows at every layer, engine included, and skips the SPARQL rows and the evaluation controls (P6 L1, 2026-11-12).
- **Suites** (from 2026-12-24): `rdf-tests`, `json-ld-api`, `json-ld-framing`, `rdf-canon`, `data-shapes`,
  `rdfa.github.io` and `shexTest` are read from [paredros](https://github.com/merely-made/paredros), cloned beside
  Mere's main checkout. Its `suites.toml` names each suite's upstream commit. Two state no licence, so they are not in
  it and are read from `Code/crates`: `microdata-rdf` ([upstream](https://github.com/w3c/microdata-rdf)) and
  `owl-test`, which holds `profile-RL.rdf`.
  `W3C_SUITES_DIR` names another folder with the suites in it, and `MERE_DATA_SHAPES_DIR` another copy of
  `data-shapes`; plain upstream clones work there. The crate `crates/graph/test-suites` does the lookup
  for every test that reads a suite.
- **Counts for the public list** (from 2026-12-24): `python scripts/spec_results.py` runs the suites and writes the
  counts of 28 standards into `spec-results.toml`, which merelyllc.com's list of standards reads. With `--check` it
  changes nothing, and fails when the file and the run disagree. It looks for the suites where the tests do.
  Since 2026-12-29 the published row accounts for failed comparisons, unsupported features,
  observations outside the profile and untested cases separately. Counts are observations,
  not distinct fixtures across rows. An edition excluded from the measured scope remains
  outside its denominator. See [the rerun](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-29-test-outcomes).
- **Layers.** `parser` runs the parsers the adapter wraps (`oxttl`, `oxrdfxml`, `oxjsonld`, `spargebra`, `spareval`, `sparesults`)
  with the adapter's features and options, and scores what the suite specifies: accept or reject
  for syntax tests, isomorphism of the produced dataset against the expected one for evaluation
  and toRdf tests. `adapter` runs the crate's own public entry points (`from_nquads`, `from_trig`,
  `from_jsonld_with_contexts_and_base_iri`) and can score accept or reject only: they return a
  graph contribution, not an RDF dataset, and take no base IRI or processing mode.
- **The `engine` layer** (from 2026-11-12, engine split P5 L4, F8 and F9; RDF and JSON-LD rows need no `query` since P6 L1, SPARQL rows do) runs the
  engine's dataset entry points, `mere::parse_turtle`, `parse_ntriples`, `parse_nquads`, `parse_trig`,
  `parse_rdfxml` and `parse_jsonld`, each with the test's base IRI (JSON-LD through the offline
  `ContextCache` of the suite's contexts), and reads the returned `IndexedDataset` back through
  `IndexedDataset::quads(View::Live)` (P6 L1; before it, through the query seam, with identical rows). Syntax tests score accept or reject; evaluation and toRdf tests score isomorphism of that dataset
  against the expected one. SPARQL query evaluation loads every data file (manifest data, graph data and
  FROM graphs) through those entry points, merges the quads into one `IndexedDataset` and asks
  `mere::query::sparql_on`. The answer is written in each format that keeps its terms, read back, and scored as the
  parser layer is (from 2026-12-23; before it, `spareval` was called directly). SPARQL syntax is not scored here: the
  engine has no syntax-only entry point, so it stays the parser layer's. Update evaluation is scored here and at
  the indexed layer from 2026-12-23: the change set of `mere::query::sparql_update_on` is applied to the data and
  the result compared as a dataset, empty graphs included. The JSON-LD operations beyond toRdf are scored from
  2026-12-23 by exact JSON equality, except that fromRdf ignores the order of arrays outside `@list`. So does framing
  (from 2026-12-24), which is compared a second time after both sides are expanded. JSON-LD in
  HTML goes through `mere::acquire::markup::json_ld_document` first, then through the operation the test names. **The engine rows are
  the declared profile** (section below); the parser layer remains the control for them.
- **The `indexed` layer** (SPARQL query evaluation only, from 2026-11-10, quad index plan P2) loads each case's data
  through `mere::query::IndexedDataset::from_quads` and evaluates with the same `spareval`, scored as the
  parser layer is; it is the engine's own query dataset, so a difference from the parser layer is the dataset's.
- **Counts** are `pass / run`, where run excludes skipped tests. A skip is a test the layer cannot
  express (reason given); it is not a pass. Isomorphism uses `oxrdf`'s dataset canonicalisation,
  as an equality check only; it is not a claim on the RDFC-1.0 row.
- Parser, adapter and indexed stay beside the engine layer (F8). D61's provisional two-layer scoring ended
  when the engine API existed (P5 L4, 2026-11-12).
- **A fail is "engine" only with a control**: the test `engine_controls` in the harness (with `engine_controls_from_files` for RDF/XML, from the suite's files) loads the case's data by hand and runs `spareval`, `spargebra` or `oxrdfxml` directly, printing the result beside the expected one; a positive control (a plain pattern, and FROM NAMED over a plain GRAPH pattern) proves the instrument answers correctly. Fails with no control built are unconfirmed: the SPARQL and RDF/XML syntax fails, `ntriples-version-1`, and the JSON-LD toRdf fails. An engine-layer fail is confirmed upstream when the parser layer fails the same test, because the parser layer calls the dependency with no engine code in between; every engine fail below is such a case (the fail lists were diffed, 2026-11-12), and the controls above, or their absence, carry over.

## Starting point

Adapter commit: Mere `31dc9107d` (`linked-data` last changed in `60622438`, 2026-11-04). Parsers
as locked: `oxttl` 0.2.5, `oxjsonld` 0.2.7, `oxrdf` 0.3.5, `spargebra` 0.4.8, `spareval` 0.2.9
(the last two behind the `query` feature). Run 2026-11-09. Suites under `Code/crates`, plain
clones of `origin`:

| Suite | Revision (HEAD) | Commit date |
|---|---|---|
| `rdf-tests` (RDF 1.1, RDF 1.2, SPARQL 1.0, 1.1, 1.2) | `202a74eb81f4` | 2026-11-04 |
| `json-ld-api` | `55514738d854` | 2026-10-07 |
| `data-shapes` | `9c102cbb5309` | 2026-11-08 |
| `rdf-canon` | `15619df2fda7` | 2026-02-24 |

## Rows

"Spec revision" is the spec as the suite's directory encodes it; the suites carry no dated spec
snapshot, so none is recorded (a fork in the lane report).

The RDFS, identity and EdDSA rows landed together in Mere `311a826849`.
Its published `Cargo.lock` has SHA-256 `e4b5ec657785c2ef1730f6234a37c1da6147d3ba40a684af428bf382201879e9`.
It differs from the integration receipts' `4a6c1be8…` file by a comment header. On the published
lock, the Windows rerun passed 109 library tests, five RDFS pack tests and four EdDSA tests.
One pre-existing library test was ignored.

| Spec revision or pack version | Supported profile | Fixture suite | Result |
|---|---|---|---|
| RDF 1.2 (`rdf12`) | N-Triples syntax | `rdf-tests` `rdf/rdf12/rdf-n-triples/syntax` | rerun 2026-12-23 (fork `mark-ik/oxigraph` `19b67b61`): parser 34/34; adapter: no N-Triples entry point; engine `parse_ntriples` 34/34. Before: 33/34 at both, `ntriples-version-1` (`VERSION` directive rejected), fixed by the fork |
| RDF 1.2 | N-Quads syntax | `rdf-tests` `rdf/rdf12/rdf-n-quads/syntax` | parser 31/31; adapter `from_nquads` 31/31; engine `parse_nquads` 31/31 |
| RDF 1.2 | Turtle syntax | `rdf-tests` `rdf/rdf12/rdf-turtle/syntax` | parser 77/77; adapter: no Turtle entry point; engine `parse_turtle` 77/77 |
| RDF 1.2 | Turtle evaluation | `rdf-tests` `rdf/rdf12/rdf-turtle/eval` | parser 32/32; adapter not scorable (no dataset out); engine `parse_turtle` 32/32 |
| RDF 1.2 | TriG syntax | `rdf-tests` `rdf/rdf12/rdf-trig/syntax` | parser 38/38; adapter `from_trig` 38/38; engine `parse_trig` 38/38 |
| RDF 1.2 | TriG evaluation | `rdf-tests` `rdf/rdf12/rdf-trig/eval` | parser 26/26; adapter not scorable; engine `parse_trig` 26/26 |
| RDF 1.2 | RDF/XML syntax and evaluation | `rdf-tests` `rdf/rdf12/rdf-xml` | rerun 2026-11-14 (Mere `0d7e587ca`, fork `mark-ik/oxigraph` `d3ba9ecc`; `oxrdfxml` 0.2.5 from the fork): parser (`oxrdfxml`) syntax 2/2, evaluation 29/29; adapter: no RDF/XML entry point; engine `parse_rdfxml` syntax 2/2, evaluation 29/29. Before (2026-11-09, crates.io `oxrdfxml` 0.2.5): evaluation 27/29, fails `rdf12-xml-an-13` and `-14` (`rdf:parseType="Literal"` not written in exclusive canonical form), fixed by the fork's RDF/XML literal patch (D155) |
| RDF 1.2 | N-Triples and N-Quads canonical form | `rdf-tests` `.../c14n` | 2026-12-23, Linux x64 (fork `mark-ik/oxigraph` `19b67b61`): engine `mere::canonical_ntriples` 41/41 and `mere::canonical_nquads` 41/41; parser (what `oxrdf` prints, sorted, the control) 82/82; adapter: writes no canonical lines. The spelling is RDF 1.2 N-Triples (Candidate Recommendation Snapshot, 2026-12-22) and N-Quads (Working Draft, 2026-12-18), section 3. The order of lines (code point) and one line per statement are ours |
| RDF 1.2 | Semantics (entailment and consistency) | `rdf-tests` `3cbb83bd6d32`, `rdf/rdf12/rdf-semantics` | 2026-12-24, Linux x64, first run: engine `mere::entailment` **29/29**, each under the regime and with the datatypes that the test names. The parser and the adapter have nothing that concludes. `opaque-iri` is commented out in the manifest, under a regime that is not W3C's. [Run](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-24-s7) |
| RDF 1.1 baseline | N-Triples syntax | `rdf-tests` `rdf/rdf11/rdf-n-triples` | parser 70/70; adapter: no entry point; engine `parse_ntriples` 70/70 |
| RDF 1.1 baseline | N-Quads syntax | `rdf-tests` `rdf/rdf11/rdf-n-quads` | parser 87/87; adapter 87/87; engine `parse_nquads` 87/87 |
| RDF 1.1 baseline | Turtle syntax and evaluation | `rdf-tests` `rdf/rdf11/rdf-turtle` | parser syntax 168/168, evaluation 145/145; adapter: no entry point; engine `parse_turtle` syntax 168/168, evaluation 145/145 |
| RDF 1.1 baseline | TriG syntax and evaluation | `rdf-tests` `rdf/rdf11/rdf-trig` | parser syntax 214/214, evaluation 143/143; adapter `from_trig` syntax 199/214 (15 fail: relative IRIs, `from_trig` takes no base IRI); engine `parse_trig` (takes the base IRI) syntax 214/214, evaluation 143/143 |
| RDF 1.1 baseline | RDF/XML syntax and evaluation | `rdf-tests` `rdf/rdf11/rdf-xml` | rerun 2026-11-14 (Mere `0d7e587ca`, fork `mark-ik/oxigraph` `d3ba9ecc`): parser syntax 40/40, evaluation 126/126; adapter: no entry point; engine `parse_rdfxml` syntax 40/40, evaluation 126/126. Before: evaluation 124/126, fails `xml-canon-test001` and `-002`, same cause, fixed by the fork (D155) |
| RDF 1.1 Semantics | RDFS graph entailment over the held default graph with the first-party RDFS pack 0.1.0 | `rdf-tests` `3cbb83bd6d32`, `rdf/rdf11/rdf-mt/manifest.ttl` | 2026-12-01, Windows x64. Seven positive and five negative graph cases passed. The manifest marks 24 entries RDFS. Ten consistency verdicts and two cases requiring additional datatype interpretation are outside this profile. [Cases, controls and pack digest](../../../support/receipts/p6-rdfs-pack-20261201.md) |
| RDF 1.2 Semantics | RDFS pack 0.2.0: the triple term is a proposition and its predicate is a property | `rdfs_pack` nested-term, earlier-pin and altered-selection tests | 2026-12-29, Linux x64. Exact terms with support are available from `Closure::propositions`. The inner triples are not asserted. The engine suite below is a separate check. [Run](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-29-engine) |
| RDF 1.1 Semantics | Simple, RDF and RDFS entailment and consistency | `rdf-tests` `3cbb83bd6d32`, `rdf/rdf11/rdf-mt/manifest.ttl` | 2026-12-24, Linux x64, first run: engine `mere::entailment` **48/48**, among them the 12 RDFS entries that the pack's row above leaves outside. The parser and the adapter have nothing that concludes. [Run](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-24-s7) |
| SPARQL 1.0 | Query syntax | `rdf-tests` `3cbb83bd6d32`, `sparql/sparql10` | 2026-12-26, Linux x64 (fork `mark-ik/oxigraph` `79284b73`), first run: parser **199/199**. Before the fork's correction of that day `syn-bad-26` was accepted. [Run](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-26-s13-s14-and-s15) |
| SPARQL 1.0 | Query evaluation | Same | Same run: parser, indexed and engine **285/285**, layers as for SPARQL 1.1. Rows of a query that sorts are compared in their order. [Run](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-26-s13-s14-and-s15) |
| SPARQL 1.1 | Query syntax | `rdf-tests` `sparql/sparql11` (`manifest-sparql11-query.ttl`) | parser 106/106 (with the test's base IRI); adapter `query::sparql` parses with the same call and no base IRI, with no separate syntax entry point; engine: not scored (no syntax-only entry point) |
| SPARQL 1.1 | Update syntax | `rdf-tests` `sparql/sparql11` (`manifest-sparql11-update.ttl`) | parser 63/63; adapter: no update entry point; engine: no update entry point |
| SPARQL 1.1 | Query evaluation | same | rerun 2026-12-23 (fork `mark-ik/oxigraph` `2a208c38`): parser (`spareval` 0.2.10 over an `oxrdf::Dataset`, results read with `sparesults`) 247/247; indexed (`IndexedDataset::from_quads`) 247/247; engine (`mere::query::sparql_on` over data read by `parse_*`, each written answer read back) 247/247. Three of them were skipped before, because the harness did not read results that are written as an RDF graph; adapter: not scorable (its `query::sparql` evaluates SELECT and ASK over a kernel `Graph`). Row order is checked where the query sorts, since 2026-12-26; numeric results compare by value. Before (2026-11-09 to 2026-12-22): 230/244 at all three, fixed by the fork. The 14 fails were engine, each with a control that loads its data by hand and runs `spareval` or `spargebra` directly (`engine_controls`): `agg-groupconcat-04`, `-06` (ASK over GROUP_CONCAT of language-tagged strings answers false, expected true); `graph-from-named-1`, `-2`, `-3` (FROM NAMED is not applied to GRAPH over VALUES: VALUES leaves `?g` unbound, graphs outside FROM NAMED are visited); `graph-minus` (outer GRAPH variable treated as shared with MINUS: no rows); `zero_or_more_set_start`, `zero_or_more_set_end`, `zero_or_one_set_start`, `zero_or_one_set_end` (zero-length path with a constant end over an empty dataset gives no row); `subquery15`, `subquery16` (subquery with OFFSET and LIMIT inside GRAPH is evaluated once, not per graph); `bnode01` (BNODE(str) returns the same node across solutions, 2 distinct against 6 expected); `values-construct-group-by` (`spargebra` rejects a query with `VALUES` after `GROUP BY`) |
| SPARQL 1.1 | Query results in JSON, CSV and TSV | `rdf-tests` `3cbb83bd6d32`, `sparql/sparql11/manifest-sparql11-results.ttl` | 2026-12-23, Linux x64 (fork `mark-ik/oxigraph` `2a208c38`), first run: query evaluation 7/7 at parser, indexed and engine; the CSV form of an answer, from `mere::query::write_answer`, 4/4 at the engine, compared as text with rows in any order and any blank node labels. [Run](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-23-s3) |
| SPARQL 1.1 | Update evaluation | `rdf-tests` `3cbb83bd6d32`, `sparql/sparql11` (`manifest-sparql11-update.ttl`) | 2026-12-23, Linux x64: engine `mere::query::sparql_update_on` 94/94, indexed 94/94; the parser layer has no update evaluator. The suite's `LOAD` tests are all `SILENT` and get an error from the harness, which runs offline. Control: 32 of the 94 also pass when nothing is changed, so 62 decide. [Run](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md) |
| SPARQL 1.1 | Federated query | `rdf-tests` `3cbb83bd6d32`, `sparql/sparql11/service` | 2026-12-24, Linux x64, first run: engine `mere::query::sparql_federated_on` **7/7**. Each server of a test is a stand-in that reads requests by the protocol's rules alone and answers from the test's own data. Each test runs in the three formats for rows, with and without values from the graph in the requests. [Run](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-24-s10) |
| SPARQL 1.1 Protocol, as a client | The requests that `mere::acquire::remote` writes, and what it reads back | `rdf-tests` `3cbb83bd6d32`, `sparql/sparql11/protocol` | 2026-12-24, Linux x64. The suite tests servers, so there is no count for a client. First the stand-in is tested with W3C's own requests: it answers all 34 tests as they say, 14 of them refusals. Then our requests for the same operations go to it, each in three ways and three formats, and get the same answers. 11 of the 14 wrong requests can't be written with our client. [Run](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-24-s10) |
| SPARQL 1.1 Graph Store Protocol, as a client | Same | `rdf-tests` `3cbb83bd6d32`, `sparql/sparql11/graph-store-protocol` | Same run: the stand-in handles W3C's 14 lists of requests as they say, one of which the manifest has and doesn't list, and our 40 requests for the same operations get the same answers. [Run](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-24-s10) |
| SPARQL 1.2 | Syntax | `rdf-tests` `sparql/sparql12` | rerun 2026-12-23 (fork `mark-ik/oxigraph` `19b67b61`): parser 203/203; engine: not scored. Before: 200/203 (accepted `nested-aggregate-functions`, `tripleterm-subject-03`, `tripleterm-subject-06`, which the suite says to reject), fixed by the fork |
| SPARQL 1.2 | Query evaluation | `rdf-tests` `sparql/sparql12` | rerun 2026-11-14 (Mere `0d7e587ca`, fork `mark-ik/oxigraph` `d3ba9ecc`): parser 65/65; adapter: not scorable; indexed 65/65; engine 65/65. Before (2026-11-09 to 2026-11-12): 64/65, the one fail `select-variable-reuse` (`spargebra` with `sparql-12` rejected reuse of a variable bound earlier in the same SELECT), fixed by the fork's SPARQL fixes (D162) |
| OWL 2 Profiles §4.3 (OWL 2 RL/RDF rules) | Closure over the held default graph with the first-party OWL 2 RL pack 0.1.0 | Own cases, one per rule with a premise-removed control; W3C OWL 2 `profile-RL.rdf` (91 cases, BLAKE3 `9688061a…a745`), kept outside the repository because it has no licence statement | 2026-12-22, Windows x64. Every rule case and control passed. W3C, pass / fail / outside: consistency **73 / 0 / 3**, inconsistency **11 / 0 / 3**, negative entailment **6 / 0 / 0**, positive entailment **11 / 16 / 3**; a case can count under several kinds. The 16 conclude `differentFrom`, class expressions or schema axioms, which the profile's theorem PR1 does not promise of these rules, except `New-Feature-ReflexiveProperty-001`, since OWL 2 RL leaves reflexive property axioms out ([each with its cause](../implementation_strategy/2026-12-22_standards_scale_plan.md#the-16-conclusions-that-owl-2-rl-does-not-reach)). Rerun 2026-12-24, Linux x64, with a `dt-not-type` that reads every datatype of the profile: the same. Outside means W3C does not mark the case for RDF-based semantics or gives no RDF/XML premise. `tests/w3c_conformance/owl.rs` pins the list. The 91 profile-identification checks are not run. `eq-ref`, `dt-type2`, `dt-eq` and `dt-diff` are outside this profile ([L4](../implementation_strategy/2026-11-12_declared_lens_plan.md#l4-rules-and-shapes-in-packs)) |
| SPARQL 1.2 Rules, Working Draft 2026-11-26 | Rule syntax, well-formedness and stratification | W3C Data Shapes `e79670afeeff`, `sparql-rl/{syntax,wellformed,stratification}` | 2026-12-01, Windows x64. 212/212 syntax, 59/59 well-formedness and 21/21 stratification. Each negative case must fail at its declared stage. The production loader also checks revision, digest and budget. [Admission receipt](../../../support/receipts/sparql-rl-admission-20261201.md) |
| SPARQL 1.2 Rules, same draft | Stratified evaluation over the held default graph | Same suite, `sparql-rl/{eval,eval2,examples}` | 2026-12-01. All 66 evaluation entries, four additional entries and five examples matched the expected RDF graph on two runs. [Evaluation receipt and controls](../../../support/receipts/p6-sparql-rl-evaluation-20261201.md) |
| SPARQL 1.2 | Update evaluation | `rdf-tests` `3cbb83bd6d32`, `sparql/sparql12` | 2026-12-23, Linux x64: engine 3/3, indexed 3/3; none passes when nothing is changed |
| JSON-LD 1.1 | toRdf (JSON-LD to RDF) | `json-ld-api` `tests/toRdf-manifest.jsonld` (468 tests at `fd4f7eb41f67`) | rerun 2026-12-29 (Mere `c6593fbe7` with reporting changes, fork `mark-ik/oxigraph` `7a813cd6`, `oxjsonld` 0.2.8): 455 passes, zero failures, 13 skipped. Exclude 11 tests for 1.0 alone. The engine's 455/457 includes one unsupported generalized RDF case (`#te075`) and one untested load error (`#ter04`). These also appear in the API's 1,256/1,258. `rdfDirection` and `expandContext` are options of both now. A test that sets no `rdfDirection` runs with directions dropped, as JSON-LD 1.1 says; the engine's own default keeps them as RDF 1.2 directional strings. Adapter `from_jsonld_with_contexts_and_base_iri` accept or reject 442/442, 26 skipped. Before: 2026-11-14 (467 tests; Mere `0d7e587ca`, fork `mark-ik/oxigraph` `d3ba9ecc`; `oxjsonld` 0.2.7 from the fork): parser 443/449 (6 fail: `tc013`, `tdi02`, `tdi04`, `tdi05`, `tdi06` are dataset mismatches, `tli12` rejects its base); 18 skipped (11 are 1.0-only, 4 `rdfDirection`, 1 `expandContext`, 1 expected output unreadable, 1 rejected only for an out-of-suite context). Adapter `from_jsonld_with_contexts_and_base_iri` accept or reject 441/442 (fails `tli12`); 25 skipped (those 18 less 1 plus 8 `processingMode` 1.0 tests). Engine `parse_jsonld` (dataset isomorphism, base IRI, offline cache and `processingMode`; P6 L1 F-R2) 2026-11-14 443/449, the same 6 fails as the parser layer; 18 skipped, the same as the parser layer's. Before (2026-11-12): 439/449 with 10 fails, the six above and `t0122`, `t0123`, `te062`, `te091`, fixed by the fork; before F-R2: 432/442 and 25, the 8 `processingMode` 1.0 tests skipped. The adapter is unchanged (441/442, 25 skipped, fails `tli12`) |
| JSON-LD 1.1 | Expand, compact, flatten, fromRdf | `json-ld-api` `fd4f7eb41f67`, the four operation manifests | 2026-12-23, Linux x64: engine `mere::formats::jsonld` (the crate `mere-jsonld`, contexts from `ContextCache`) expand 380/380, compact 245/245, flatten 55/55, fromRdf 53/53. Skipped as JSON-LD 1.0 only: 9, 2, 3 and 1. The adapter and `oxjsonld` have no such operations. [Run](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md) |
| JSON-LD 1.1 Framing | Framing | `json-ld-framing` `3bf782b`, `tests/frame-manifest.jsonld` (92 tests) | 2026-12-24, Linux x64: engine `mere::formats::jsonld::frame` (the crate `mere-jsonld`) **90/90**, 2 skipped as JSON-LD 1.0 only. The adapter and `oxjsonld` have no framing. [Run](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-24-json-ld-framing) |
| JSON-LD 1.1 | Remote documents: what a host makes of a server's answer, through `mere::acquire::negotiate::json_ld::json_ld_source`, then expand | `json-ld-api` `fd4f7eb41f67`, `tests/remote-doc-manifest.jsonld` (18 tests, 3 of which must be refused) | 2026-12-26, Linux x64, first run: engine **18/18**. The suite's files stand in for the server; the host sends the requests, because the engine opens no connection. [Run](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-26-s13-s14-and-s15) |
| JSON-LD 1.1 HTML Content Algorithms | `mere::acquire::markup::json_ld_document` over a page tree that the host gives, then expand, compact, flatten or toRdf | `json-ld-api` `fd4f7eb41f67`, `tests/html-manifest.jsonld` (50 tests: 21 expand, 4 compact, 5 flatten, 20 toRdf, and 15 of them must be refused) | 2026-12-23, Linux x64: engine **50/50**, documents compared as exact JSON and datasets as graphs. [Run](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-23-json-ld-in-html) |
| JSON-LD 1.1 HTML Content Algorithms | Turnstone strict HTML script processing through Genet, Fleece and Mere | W3C `json-ld-api` at `fd4f7eb41f67`, `tests/html-manifest.jsonld` | Replaced 2026-12-23, Turnstone `e2a34a14`: it has no script processing of its own any more. `mere::acquire::markup` (the row above) reads the tree that Genet parsed, and this row's harness left with the old code. Rerun before that on the same day, Turnstone with Mere `3ecf6bf05` and the fork `mark-ik/oxigraph` `19b67b61`: all 50 cases score the same ([per-case scores](../../../../../testing/mere/standards/html_jsonld_turnstone/cases.tsv)). First: 2026-12-01, Turnstone `7e97453d`, Windows native library. All 13 positive ToRDF cases matched the expected RDF. In 13 Expand, four Compact and five Flatten cases, the RDF graphs matched. Exact JSON outputs for these 22 remain unscored. Seven missing-script cases produced the selection error and eight malformed-script cases produced a typed extraction error. The XHTML fixture ran through the HTML parser. Its XML parsing behavior remains unscored. The wrong-base control changed the graph. [Published harness](https://github.com/merely-made/turnstone/blob/7e97453dbc5a28023aa4ae7be5809228591de69b/src/trail_memory/kept_validation/tests/html_manifest.rs), [per-case scores](../../../../../testing/engine-split/p6_html_jsonld_turnstone/cases.tsv) and [run and pins](../../../../../testing/engine-split/p6_html_jsonld_turnstone/README.md). |
| RDFa 1.1 Core and Lite, HTML+RDFa 1.1, role attribute, vocabulary expansion, processor graph | `mere::acquire::markup::read` over a page tree that the host gives: HTML, XHTML 1 and XML | `rdfa.github.io` `b388107da890`, `test-suite/test-cases`: every RDFa 1.1 manifest, in HTML 5, HTML 4, XHTML 5, XHTML 1, SVG and XML | 2026-12-23, Linux x64: **1,222/1,222** queries, HTML 5 being 237 of them, and 35 in pages that are not valid HTML 5. The whole graph equals the expected one in all 1,115 tests that have a usable one. [`page_markup`](../../../crates/graph/engine/tests/page_markup/rdfa.rs). [Run](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-23-s8) |
| Microdata to RDF | `mere::acquire::markup::read` over a page tree that the host gives | `microdata-rdf` `f4162846153d`, `tests/manifest.ttl` | Same run: evaluation **83/83**, negative syntax 1/1. [Run](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-23-s8) |
| RDFa 1.1 and Microdata to RDF, over Genet's tree | Genet's `StaticDocument`, then `graphshell_host::page_markup::PageTree` (Graphshell `3228c544`), then `mere::acquire::markup::read` | The two suites above | 2026-12-24, Linux x64, each page read by its type: RDFa **1,222/1,222**, microdata **84/84**. With every page read by the HTML parser, as Turnstone reads XHTML, 17 of the RDFa tests fail: 10 XML, 5 SVG and 2 XHTML pages. [Run](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-24-w3cs-page-tests-over-genets-tree) |
| SHACL 1.0 Core | Live/default data graph via `mere_shacl::validate` | `data-shapes` `data-shapes-test-suite/tests/core/manifest.ttl` at `2f64c74e220d` | Rerun 2026-12-25 with `Edition::V1_0`, Rudof `b34cde49`, suite `e79670afeeff`, Linux x64: the same. [Run](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-25-s11). First: 2026-11-21, Mere `f8a413d16`, Rudof `b9ff1550`, Linux x86_64. Conformance flag **98 / 0 / 0**. Report-graph isomorphism **98 / 0 / 0** after the suite's prescribed normalization. Counts are pass / fail / skip. [Run and controls](../../archive_docs/receipts/2026-11-07_engine_split_plan_receipts.md#2026-11-21-shacl-10-core-through-mere-on-linux). |
| SHACL 1.0 SPARQL | Live/default data graph through `mere_shacl::validate` | `data-shapes-test-suite/tests/sparql/manifest.ttl`, suite tree `57ca544debba` | Rerun 2026-12-25 with `Edition::V1_0`, Rudof `b34cde49`, suite `e79670afeeff`, Linux x64: the same. [Run](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-25-s11). First: 2026-11-30, Windows x64, Rudof `a845b19e`. All **22/22** expected verdicts, including seven required validation failures. All **15/15** applicable report graphs matched. The same build passed both checks on all 98 Core entries. [Run, baseline and controls](../../../support/receipts/shacl-sparql-20261130.md) |
| SHACL 1.2 Inference Rules | Rules lowered into SPARQL 1.2 RL (`mere::rules::shacl`), then derived; Validate cases through `mere_shacl::validate` | `data-shapes` `shacl12-test-suite/tests/inference-rules/manifest.ttl` at `e79670afeeff` (48 tests: 42 Infer, 6 Validate) | 2026-12-22, Windows x64, and again 2026-12-23, Linux x64. **41 pass, 0 fail, 7 refused with a reason before anything ran**: `expectedPredicate-also-inferred`, `-example` and `-layers`; `temp-triples-example`; `run-once-blank-node-feed`; `same-order` and `SPARQLRule-focus-nodes-isolated`. [Why each is refused](../implementation_strategy/2026-12-22_standards_scale_plan.md#the-seven-refused-rule-tests). `crates/graph/shacl/tests/inference_rules.rs` |
| SHACL 1.2 Core | Data and shapes graphs through `mere_shacl::validate`, which reads shapes as 1.2 unless `validate_with` asks for 1.0 | `data-shapes` `e79670afeeff`, `shacl12-test-suite/tests/core` (173 tests, 11 of them not approved and not run) | 2026-12-25, Linux x64, Rudof `b34cde49`: verdict and report graph both right **162/162**. [Run](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-25-s11). Before, with Rudof `de6cbe12`: 113/162. [Every miss by name](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#shacl-12-first-scores) |
| SHACL 1.2 SPARQL | Same | Same revision, `shacl12-test-suite/tests/sparql` (100 tests, 2 of them not approved and not run) | Same run: **98/98** verdicts, 11 of them expected failures. The other 87 have a report graph, and all 87 are right. [Run](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-25-s11). Before: 80/98. [Every miss by name](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#shacl-12-first-scores) |
| SHACL 1.2 Node Expressions | Eight tests through `mere_shacl::validate`. For the others Rudof evaluates the expression over the index that a validation reads (`mere_shapes::IndexedGraph`) | `data-shapes` `e79670afeeff`, `shacl12-test-suite/tests/node-expr` (284 tests) | 2026-12-26, Linux x64, Rudof `b34cde49`, first run: **284/284**, nodes compared with their order unless the test says otherwise. [Run](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-26-s13-s14-and-s15) |
| SHACL 1.2 Core, syntax rules | The shapes of a pack before they are compiled, through `mere_shacl::load_shape_profile` | `data-shapes` `e79670afeeff`, `shacl12-test-suite/tests`: each of its 602 files as a shapes graph | 2026-12-24, Linux x64, first run: none is refused, and four get a warning. The suite has no wrong shapes, so ours has them: 144 for the rules and one for each of 52 parameters, each refused by its own rule. [Run](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-24-the-shapes-of-packs) |
| ShEx 2.1, and `EXTENDS` from the draft after it | Data, a schema in ShExC or ShExJ, and a shape map, through `mere_shex::CompiledSchema::validate`. Imports, definitions for `EXTERNAL` shapes and semantic actions come from the host. A shape map can't have `SPARQL` in it | `shexTest` `1d0111787140`, all of it | 2026-12-25, Linux x64, Rudof `b34cde49`, and Windows x64 over Rudof `28a78d35`: validation **1,309/1,309** with the schemas as ShExC and again as ShExJ, the two forms of **484/484** schemas say the same, wrong syntax **105/105** and forbidden structure **19/19** are refused. [Run](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-25-s11) |
| DID Core, did:key and did:web | Host-supplied controller documents, Insigne Multikey decoding and authorization for the requested relationship | Mere identity tests | 2026-12-24, Linux x64: the same tests pass, with three new ones. A controller document can have any absolute address as its id, such as the `urn:uuid` of a persona. A key that has ended or was revoked is refused, and so is a key with an end when the caller gives no time. [Run](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-24-s9). First: Windows x64. The did:key check binds the method to the embedded public key. The did:web check maps the identifier to HTTPS and checks the returned document's subject. [Resolver coverage](../../../support/receipts/p6-identity-resolution-20261201.md) |
| Controlled Identifiers 1.0 and WebID | Reciprocal `alsoKnownAs` between a did:web controller and an RDF profile in a host-selected graph | Mere identity tests with Turtle and TriG profiles | Windows x64. The profile side requires the exact WebID subject, ActivityStreams predicate and DID object in the selected graph. [Cases and limits](../../../support/receipts/p6-identity-resolution-20261201.md) |
| W3C Data Integrity EdDSA Cryptosuites v1.0, 2025-05-15 | `mere::identity::proof::verify`: `eddsa-rdfc-2022` and `eddsa-jcs-2022`, one proof or several, proof sets and chains, with a purpose, a domain and a challenge. Offline contexts, controller documents from the host, and a controller that the caller names | The Recommendation's three examples, its proof sets and chains, documents that Dramatis's `insigne` signs, and Mere's refusals ([`data_integrity`](../../../crates/graph/engine/tests/data_integrity/main.rs)) | 2026-12-24, Linux x64: **3/3** examples verify, and every canonical text, hash and signature equals the published one. The sets, the chains and `insigne`'s persona, device and root documents verify. [Run](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-24-s9). First: 2026-12-01, one `eddsa-rdfc-2022` proof for an assertion, Appendix B.1 and B.2, Windows x64. Both vectors verified and matched the published document and proof N-Quads, SHA-256 digests and signature bytes with Oxigraph `837751299e`. [Receipt and scope](../../../support/receipts/p6-eddsa-data-integrity-20261201.md) |
| W3C Data Integrity ECDSA Cryptosuites v1.0, 2025-05-15 | The same call: `ecdsa-rdfc-2019` and `ecdsa-jcs-2019` with P-256 and P-384 verification keys | The Recommendation's six examples | 2026-12-29, Linux x64: **6/6** verify, including each intermediate text, hash and signature. Corrupted P-384 signatures and malformed points are refused. [Run](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-29-engine) |
| W3C Verifiable Credentials Data Model v2.0, 2025-05-15 | `mere::identity::credential`: the members that a credential and a presentation need, their forms, the validity dates, and who secured each credential of a presentation. The proof is a call of its own, and a credential's status is for the caller to ask | Mere's own tests. W3C's suite has not been run | Same run: 6 tests pass. [Run](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-24-s9) |
| RDFC-1.0 | Canonical N-Quads, issued identifiers, poison refusal; SHA-256 and SHA-384; RDF 1.2 triple terms refused (RDFC-1.0 defines none) | `rdf-canon` `tests/manifest.ttl` (86 tests: 64 eval, 21 map, 1 negative) | engine `mere::canonicalize_quads` (2026-11-13, carried `mere-rdfc`) eval 64/64, map 21/21, negative 1/1; control (raw `oxrdf` 0.3.6 `rdfc-10`, no budget) eval 64/64, map 21/21, negative 0/1: it does not return on `test074c`. At the original fixed limit the engine refused `test074c` after 4,000 Hash N-Degree Quads calls (0.4 s release, 2.2 s debug); the positive tests use at most 468 calls and 2,880 permutations. Why a carried copy: [comparison](#rdfc-10-the-carried-implementation) |
| `mere.pack/2` (Eidetic `41ec454`); core pack 0.1.0 | Typed vocabulary and lens bodies; the loader's resolution (caret lower bounds, highest match, the core pack first), trust admission and interning ([declared-lens plan](../implementation_strategy/2026-11-12_declared_lens_plan.md) L2, D13) | No published suite: own fixtures, with Cargo's resolver, OCI manifests, TUF and `owl:imports` compared (plan §3.5); `mere` `profile::tests` and the placement test | 2026-11-13: one refusal per resolution rule, each beside a positive control: a cycle; two versions of one id; an unsatisfied requirement (three bounds and a missing id); an unsettled overlap; `Broken` at both origins; unsigned and unaccepted signers across trust. Two golden selection records (BLAKE3 of the record's canonical CBOR) and a pinned reopen; order independence over 256 shuffles of the offers (proptest). Pack-derived strata equal `built_in_relation_stratum` for all 44 sub-kinds, Traversal and an open predicate, with the core pack plus a test-only workspace stand-in; activation: 42 engine IRIs in the core pack, each with a generated constant, and 4 workspace IRIs in the stand-in only. Codec (Eidetic): body byte identity and set order, 16 body refusals, 10 authored-form refusals, CDDL with 3 negative controls, a row-order proptest |

## The declared profile (engine layer, 2026-11-12; rerun 2026-12-23)

Engine split P5 L4, Mere `65f27a4a4` (entry points) and `d3ed0ece8` (harness layer). `mere` 0.1.0,
`oxttl` 0.2.6, `oxrdfxml` 0.2.6, `oxjsonld` 0.2.8, `spargebra` 0.4.9, `spareval` 0.2.10. Counts are `pass / fail / skip` from the run's `ROW` lines. The table shows the rerun of 2026-12-23 (fork `mark-ik/oxigraph` `2a208c38`; `rdf-tests` `3cbb83bd6d32`, `json-ld-api` `fd4f7eb41f67`, `rdf-canon` `5ffaaa1`). No engine row in it has a failing test. The rerun of 2026-11-14 (Mere `0d7e587ca`, fork `mark-ik/oxigraph` `d3ba9ecc`, the Oxigraph crates through `[patch.crates-io]`, D155, D159, D162; the first run's suite revisions) had moved RDF 1.2 evaluation (85 to 87 pass), RDF 1.1 evaluation (412 to 414), SPARQL 1.2 query evaluation (64 to 65) and JSON-LD toRdf (439 to 443). D142 sets what is engine: RDF/XML
is parse only; Turtle, TriG, N-Triples, N-Quads and JSON-LD are engine, and so is SPARQL Update since 2026-12-23 (F7, D65).

| Suite and category | Engine | Parser (control) | Before the engine layer (adapter) |
|---|---|---|---|
| RDF 1.2 syntax | 182 / 0 / 0 | 182 / 0 / 0 | 69 / 0 / 113 |
| RDF 1.2 evaluation | 87 / 0 / 0 | 87 / 0 / 0 | not scorable |
| RDF 1.1 syntax | 579 / 0 / 0 | 579 / 0 / 0 | 286 / 15 / 278 |
| RDF 1.1 evaluation | 414 / 0 / 0 | 414 / 0 / 0 | not scorable |
| SPARQL 1.0 query evaluation (2026-12-26) | 285 / 0 / 0 | 285 / 0 / 0 | not scorable |
| SPARQL 1.1 query evaluation | 247 / 0 / 0 | 247 / 0 / 0 | not scorable |
| SPARQL 1.1 query results in JSON, CSV and TSV (2026-12-23) | 11 / 0 / 0 | 7 / 0 / 4 | none |
| SPARQL 1.2 query evaluation | 65 / 0 / 0 | 65 / 0 / 0 | not scorable |
| JSON-LD 1.1 toRdf | 455 / 0 / 13 | 455 / 0 / 13 | 442 / 0 / 26 (accept or reject) |
| RDF 1.2 canonical N-Triples and N-Quads (2026-12-23) | 82 / 0 / 0 | 82 / 0 / 0 | none |
| SPARQL 1.0, 1.1 and 1.2 syntax | not scored | parser | none |
| SPARQL 1.1 and 1.2 update evaluation (2026-12-23) | 97 / 0 / 0 | not scorable | none |
| SPARQL 1.1 federated query (2026-12-24) | 7 / 0 / 0 | not scorable | none |
| JSON-LD 1.1 expand, compact, flatten, fromRdf (2026-12-23) | 733 / 0 / 15 | not scorable | none |
| JSON-LD 1.1 framing (2026-12-24) | 90 / 0 / 2 | not scorable | none |
| JSON-LD 1.1 in HTML (2026-12-23) | 50 / 0 / 0 | not scorable | none |
| RDFa 1.1 in eight page languages (2026-12-23) | 1,222 / 0 / 0 | none | none |
| Microdata to RDF (2026-12-23) | 84 / 0 / 0 | none | none |
| RDFC-1.0 (`rdf-canon`; engine is `mere-rdfc`, parser column is raw `oxrdf`, the control) | 86 / 0 / 0 | 85 / 1 / 0 | none |
| RDF 1.1 and 1.2 semantics (2026-12-24) | 77 / 0 / 0 | none | none |
| JSON-LD 1.1 remote documents (2026-12-26) | 18 / 0 / 0 | not scorable | none |
| SHACL 1.0 Core (2026-12-25) | `sh:conforms` 98 / 0 / 0, report graph 98 / 0 / 0 | not run | none |
| SHACL 1.0 SPARQL (2026-12-25) | Expected verdict 22 / 0 / 0, report graph 15 / 0 / 7 expected failures without a report | not run | none |
| SHACL 1.2 Core (2026-12-25) | Verdict 162 / 0 / 11, report graph 162 / 0 / 11 | not run | none |
| SHACL 1.2 SPARQL (2026-12-25) | Verdict 98 / 0 / 2, report graph 87 / 0 / 2, and 11 expected failures without a report | not run | none |
| SHACL 1.2 Node Expressions (2026-12-26) | 284 / 0 / 0 | not run | none |
| ShEx (2026-12-25) | Validation 1,309 / 0 / 0 in either form of the schemas, schemas 484 / 0 / 0, wrong syntax 105 / 0 / 0, forbidden structure 19 / 0 / 0 | not run | none |

What changed against the adapter layer: the RDF 1.1 TriG syntax row went from 199/214 to 214/214 (the
15 fails were relative IRIs the old `from_trig` could not resolve), and N-Triples, Turtle and RDF/XML, which
had no entry point, are now scored on both syntax and evaluation. The engine's fails are the parser layer's
fails. As measured 2026-11-12 these were the two RDF/XML canonical-literal evaluation fails per suite (`xml-canon-test001`, `-002`,
`rdf12-xml-an-13`, `-14`), `ntriples-version-1`, the 14 and 1 SPARQL evaluation fails listed in their rows, and
the JSON-LD toRdf fails (nine dataset mismatches and `tli12`); the fork fixed the four RDF/XML fails, the SPARQL 1.2 fail and four of the nine mismatches (2026-11-14, rows above), and the fork of 2026-12-23 fixed the rest. No engine fail lacks a parser-layer fail on the
same test. JSON-LD's engine row first read 432 / 10 / 25, below the parser layer's by the 8 `processingMode`
1.0 tests the engine skipped (the adapter still does); P6 L1 F-R2 (2026-11-12, `parse_jsonld` takes a
`JsonLdOptions` with a `ProcessingMode`, default 1.1) scores them: the engine row is 439 / 10 / 18, the
parser layer's counts, and the two fail lists are the same ten tests. The RDF and JSON-LD rows above are the
same with and without the `query` feature (P6 L1 F-R1: the harness reads the dataset through
`IndexedDataset::quads`); the SPARQL rows need `query`.

The unconfirmed fails (no control built) are the ones listed under the scoring rule above; this lane built
none. The parser layer's pass on a case is what separates an engine-code fault from an upstream one, and no
case passes at the parser layer and fails at the engine layer.

Reading the starting point: the parsers behind the adapter are strong on syntax; the adapter
exposes less than the parsers do (no N-Triples, Turtle or RDF/XML entry point, no base IRI, no
processing mode, no dataset output, no update, no evaluation beyond SELECT and ASK); no capability
beyond the rows marked pass is claimed.

## RDFC-1.0, the carried implementation

Engine split P6 L2 (2026-11-13, D143 F-R7). `mere::canonicalize` and `canonicalize_quads` (module `formats::canon`) wrap
the crate `mere-rdfc` (`crates/graph/rdfc`), which is `oxrdf` 0.3.5's `rdfc-10` carried, not depended on. The reason is in
the comparison (`Code/testing/engine-split/rdfc_comparison.md`): `oxrdf`'s
`rdfc-10` and the other maintained Rust implementation, zkp-ld `rdf-canon` 0.15.3, both pass the 85 eval and map tests, and each
deviates from the spec elsewhere. `oxrdf` has no poison-dataset limit (`test074c`, a 10-node clique, does not return), builds all
n! permutations before iterating, and collapses repeated mentions in Hash N-Degree Quads step 3; `rdf-canon` double counts a
quad that names one blank node twice (4.4.3 step 2) and orders temporary identifiers as strings (`b10` before `b2`). Mark ruled
(2026-11-12) that upstreams are not to be bothered with AI-generated fixes, and (2026-11-13) to take and improve the more
spec-compliant of the two: `oxrdf`'s. Nothing was filed upstream.

What `mere-rdfc` changes, each marked in its source header: every mention kept (4.8.3 step 3), a budget on Hash N-Degree Quads
calls (base 4,000; the largest positive test uses 468) and on permutations (base 100,000; the largest uses 2,880),
each now increased by four per distinct blank node unless the caller sets an absolute limit (standards and scale D11),
lazy permutations, an own table interner, triple terms refused with `CanonError::TripleTerm`, `sha2` 0.11. There is no
blank-node-count limit: poison datasets are not told apart by it (the clique has 10 blank nodes, positive tests reach 19).
The arbiter was a differential fuzz against `rdf-canon` with its two deviations fixed in a scratch copy: 16 modes of 20,000
random datasets (default, named and blank-node graphs, literals, repeated mentions) and 48 cycle and chain shapes; the outputs
agree except where an implementation is not invariant under relabelling its input (both are, in a few of 20,000, since RDFC-1.0
leaves tie order open), and where both are invariant they agree on all 20,000.

Since 2026-12-26 it works with numbers in place of texts, and on all cores but for Hash N-Degree Quads (standards and scale
plan, L14). The table interner is gone. The code before was the arbiter: 100,000 random datasets gave the same text, labels,
counts of calls and permutations, and refusals. 42,517 of them needed Hash N-Degree Quads, 7,087 more than 20 permutations, and
4,240 were refused. Blank nodes that nothing tells apart get their labels in the order of the input, as before.

