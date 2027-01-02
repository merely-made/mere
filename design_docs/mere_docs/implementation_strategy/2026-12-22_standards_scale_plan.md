# Standards and scale plan: every ruled standard behind a row, and millions of statements without a stall

**Date**: 2026-12-22
**Status**: in progress, 2027-01-01. S12 covers the joint Rudof and Oxigraph 0.6
migration (D38 to D83). The two suppliers are published. Mere passed
the [fresh checks](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2027-01-01-mere-against-the-published-suppliers),
including transfers, durations, diagnostics and query plans (D33 to D37).
The downstream switch and full family recheck remain in progress. D21 to D32 extend S7, R1 and L6
with OWL profile checks, the nine observations outside the RL harness and
cancellation inside a large result. Graphshell delivers negotiated continuations
to the CLI and Turnstone. The original work through D20 landed on 2026-12-29.
Baseline Mere `bea6f7bcf`. S1 to S16 have engines,
L1 to L18 have implementations and R1 checks the ledger. D2 to D15 retain both JSON-LD
readers and extend the engines and hosts. Both hosts have shipped those changes. D16 to D20
add generalized JSON-LD output, the remaining SHACL rules, OWL questions and a breakdown
of the results. See S5, S6, S7 and R1 for their separate done-conditions.
**For**: Mark, 2026-12-22: "work on standards conformance. implementing performance strategies (given that
we might have to process linked datasets that aren't just some guy's 1000 tabs, lets get to the big numbers
with no lag!) is also cool, or making sure the stack is on the same page w/rt our various features".
**Related**: [engine split plan](2026-11-07_engine_split_plan.md) P6, D142 to D144, D150 to D162;
[standards stance](../technical_architecture/2026-11-12_standards_stance.md);
[conformance ledger](../testing/2026-11-09_conformance_ledger.md);
[quad index plan](2026-11-09_quad_index_plan.md) P3;
[indexed dataset brief](../technical_architecture/2026-11-09_indexed_dataset_brief.md).

## What this plan covers

The standards D142 gives the engine and that have no code yet, the tests the engine still fails, what stalls
at millions of statements, and whether the other repositories say and do the same things.

Owned elsewhere: rule evaluation and the comparison with `purrdf`
([rule evaluator plan](2026-12-22_rule_evaluator_plan.md)), frame timings
([application experience](2026-11-04_application_experience_plan.md)), `did:webvh` (waits on lessons D19),
VC-JOSE-COSE and SD-JWT (after P6 closes, D142).

## Baseline

Mere `bea6f7bcf`, engine layer unless a row says otherwise. Suites: `rdf-tests` `3cbb83b`, `json-ld-api`
`fd4f7eb`, `data-shapes` `e79670af`, `rdf-canon` `5ffaaa1`.

| Area | Pass / run | Not run |
|---|---|---|
| RDF 1.2 syntax and evaluation | 268/269 | 82 canonical N-Triples and N-Quads, 29 semantics |
| RDF 1.1 syntax and evaluation | 993/993 | 10 consistency and 2 datatype entailment |
| SPARQL 1.1 query evaluation | 230/244 | 3 |
| SPARQL 1.2 query evaluation | 65/65 | |
| SPARQL 1.1 and 1.2 query syntax (parser) | 306/309 | |
| SPARQL Update evaluation | | 97 |
| JSON-LD toRdf | 443/449 | 19 |
| JSON-LD expand, compact, flatten, fromRdf | | 748 |
| JSON-LD remote documents | | 18 |
| JSON-LD in HTML | scored by Turnstone as a consumer row | 50 at the engine |
| RDFC-1.0 | 86/86 | |
| SHACL 1.0 Core and SPARQL | 120/120 | |
| SHACL 1.2 Core (first run) | 113/162 fully right | 11 unapproved |
| SHACL 1.2 SPARQL (first run) | 80/98 fully right | 2 unapproved |
| OWL 2 RL entailment | 101/117 | 9 |

"Fully right" means the verdict and the report graph both match. In SHACL 1.2 Core twelve more tests get the
verdict right and the report wrong.

## Invariants

1. A capability is claimed by a ledger row and nothing else. A row moves backwards only under a ruling.
2. Every fast path answers exactly as a slow one does: an edited index equals one built afresh, a parallel
   load equals a serial load, a planned query equals the unplanned query. Each has that comparison as a test
   over generated data.
3. The engine never edits a person's graph. SPARQL Update returns a change set, and the kernel's assertion
   rules apply it for a named asserter (D65).
4. The engine opens no connection. A remote document, a `SERVICE` call or a remote store is a request the
   host carries out after a grant.
5. A load, a query, an update or a validation takes limits and a cancellation token, and ends in one of four
   outcomes: done, refused, failed or cancelled (doctrine Stack 8). An answer cut short says so.

## Standards

### S1. The known failures

Done, 2026-12-23, at `mark-ik/oxigraph` `19b67b61`. What the fork carries, and why, is in its `UPSTREAM.md`.

Twenty-four tests fail at the baseline: 14 SPARQL 1.1 evaluation, 6 JSON-LD, 3 SPARQL 1.2 syntax and 1
N-Triples. All of them are in Oxigraph's crates, so they are fixed in the fork, one commit per fix, each
listed in its `UPSTREAM.md`.

- Merge Oxigraph `v0.5.14`. It is a merge and not the rebase that `UPSTREAM.md` describes: a rebase would
  orphan the commits that recorded locks point at.
- Take upstream's fixes for `GRAPH` scoping, `ZeroOr` paths, `GROUP_CONCAT`, scoped JSON-LD contexts, invalid
  `@base` and the `VERSION` line.
- Write the ones upstream has not fixed on the 0.5 line:
  - `BNODE(label)` is scoped to one solution. A pass over the algebra binds a fresh node to each solution
    whose expressions call it and passes that node as a second parameter.
  - `GROUP BY` in `CONSTRUCT`, `DESCRIBE` and `ASK`, which have no `SELECT *` to refuse.
  - An aggregate inside an aggregate is a syntax error.
  - The subject of a triple term in an expression is an IRI or a variable.
  - JSON-LD's `rdfDirection` option. The parser always writes RDF 1.2 directional strings, which is what we
    want by default and not what JSON-LD 1.1 specifies when the option is unset. The option gives all four
    behaviours, and the engine's reader names the one it uses.
- Done when: the 24 pass in Mere's harness at every layer; the fork's own suite passes without a new ignore;
  no other row moves backwards; `UPSTREAM.md` lists every commit; the fork's branch is pushed and a fresh
  build of Mere resolves to it.

### S2. Canonical N-Triples and N-Quads

Done, 2026-12-23. RDF 1.2 defines one spelling for a line. `formats/canon.rs` sorted lines that `oxrdf` prints,
and nothing had checked that spelling.

- Built: `canonical_ntriples` and `canonical_nquads`, over statements in any order. The escaping, spacing and
  language-tag rules are in one function, `mere_rdfc::write_canonical_quad`, that RDFC-1.0 also uses.
- RDF 1.2 leaves the order of lines open. Ours is by code point, each line once. A character that an IRI can't
  hold is escaped, so a malformed IRI can't end its line.
- Done when: the 82 `c14n` tests have rows and pass; RDFC-1.0's rows are unchanged.

### S3. Results keep their types

Done, 2026-12-23. An answer holds the terms the query found, and Mere writes it in every format W3C defines for it.

- Built, in `query/answer.rs` and `query/write.rs`:

  ```rust
  // as built, shortened
  pub enum Answer { Rows(Rows), Boolean(bool), Graph(IndexedDataset) }
  pub struct Answered { pub answer: Answer, pub coverage: CoverageNote, pub ended: Ended }
  pub enum Ended { Complete, Limited(Limit), Cancelled }
  impl IndexedRead<'_> { pub fn query(self, query, options: QueryOptions) -> Result<Answering, QueryError>; }
  impl Answering<'_> {
      pub fn finish(self) -> Result<Answered, QueryError>;
      pub fn write(self, format: AnswerFormat, writer) -> Result<Ended, WriteError>;
  }
  ```

- `Answering` gives each row when it is asked for, so a host can show or write the first before the last is known.
  `sparql` and its variants give the whole answer. `QueryRows` is gone, and its callers in Graphshell moved with it.
- `QueryOptions` holds the base address, the coverage note, the limits and the cancellation token.
- Rows go out as JSON, XML, CSV or TSV, a yes or no as JSON or XML, and a graph in any RDF format. A format that has
  no form for an answer refuses it. No format can say that an answer is cut short, so `write` returns that.
- `SELECT *` keeps the order in which the query names its variables. It was alphabetical.
- `mere-cli` has `--format`, prints the graph of a `CONSTRUCT`, and writes row by row.
- Invited peers (D7, implemented): the versioned `chirograph` wire format writes each bound
  cell as an N-Triples term and keeps `None` in the
  unbound cell's position. Preserve the row and page structure. Round-trip a typed integer and a string with the
  same spelling, an IRI and its spelling, a language tag and repeated blank nodes across pages.
  Check the byte limit on encoded rows and reject a mismatched wire version.
- Done when: the result-format tests (`csv-tsv-res`, `json-res` and the 1.2 result tests) have engine rows;
  a directional string, a typed number and a triple term survive a round trip through each format that can
  carry them; `mere-cli` prints a `CONSTRUCT`.

### S4. SPARQL Update

The original gate passed on 2026-12-23. An update text goes in and a change set comes out.
S12 adds a check for absent and empty source graphs (D33).

- Built, in `query/update.rs` and `session/changes.rs`:

  ```rust
  // as built, shortened
  pub struct ChangeSet {
      pub asserted: Vec<Quad>,
      pub withdrawn: Vec<Quad>,
      pub graphs_created: Vec<NamedOrBlankNode>,
      pub graphs_dropped: Vec<NamedOrBlankNode>,
  }
  pub enum UpdateStep { Ready(ChangeSet), Needs(Box<PausedUpdate>) }
  pub fn sparql_update_on(dataset, update, options) -> Result<UpdateStep, UpdateError>;
  impl PausedUpdate { pub fn resume(self, document: Result<Vec<Quad>, String>) -> Result<UpdateStep, _>; }
  impl ChangeSet { pub fn edits(&self, resources, author, at_ms) -> ChangeEdits; }
  ```

- Operations run in order and each sees the ones before it. They run on a working copy that holds only its
  differences from the shared index, so starting one copies nothing. The change set is the difference, so a
  quad that is deleted and put back is in neither list. An error leaves nothing behind.
- Within an operation, `DELETE` and `INSERT` both read the state before it, and deletes go first. `WHERE` reads
  held asserted statements only.
- `LOAD` stops with `Needs`; the host fetches the document and resumes. `SILENT` turns a failed load into
  nothing. A loaded document that names a graph of its own is refused.
- Blank nodes in `INSERT DATA` and in loaded documents get fresh labels. A graph exists until it is dropped.
  Without `SILENT`, `CREATE` of a graph that exists and `CLEAR` or `DROP` of one that doesn't are errors.
- `max_changes` limits the difference, and a cancellation token stops the run.
- `ChangeSet::edits` turns the set into the session's own edits for one asserter, and
  `GraphSession::transact_deltas` commits them, so undo, redo and reopening work as for any other edit:
  - A statement about an IRI becomes an edge statement, `rdf:type` included, which keeps who said it. A literal
    becomes a property. A blank node becomes `urn:mere:bnode:change:<label>`.
  - Deleting withdraws my statement, removes my literal, or takes me off a type. Where others say the same it
    stays, and the caller is told who. (D13.) A property nobody is recorded for counts as mine.
  - `PersonalView` filters a graph by person and exact quad. Its `hide` and `show` never edit the graph.
    Pandect's `GraphSession::hide_statement` and `show_statement` store one device-local preference
    per quad and asserter in the root graph. `personal_view` and `personal_index` reload the same
    filter in all views of that graph. It is outside session data, exports, replay and personal sync (D14).
  - What a session has no record for is reported and left alone: a triple term, a literal with a text
    direction, a statement about a statement, a tag's own definition, and the history graph.
- Done when: the 97 update evaluation tests have engine rows with every fail named; a test applies a change
  set through the kernel, and the refreshed dataset equals the working copy. Both hold: 97 of 97, and
  `crates/system/pandect/tests/sparql_update.rs`.

#### S4 receiving portable proposals (2026-12-30, owner implemented)

Applies graphshell:common-authoring D2, D5 and D6 in
`graphshell/design_docs/graphshell_docs/implementation_strategy/2026-12-29_common_authoring_plan.md`.
The proposal grant names exact assertions and withdrawals. Graph creation and
drop require independent permission. Preflight against the current graph,
return every leftover reason, and commit a complete batch through Pandect only
if all edits are representable. Verify a compiled component through the host,
including refusal after a stale revision or a revoked grant. Reopen the
session and exercise history. A single-owner refusal must leave the original
graph and its journal intact.

### S5. JSON-LD beyond toRdf

The ledger's 748 expand, compact, flatten and fromRdf tests need an API, and D142 also rules framing. Two
libraries exist. `json-ld` 0.23 brings 118 crates and its own RDF types. `jsonld` 0.31 brings 180 crates and
calls itself experimental. I found framing in neither.

- Build: a crate `crates/graph/jsonld` (`mere-jsonld`) over `serde_json`, `oxiri` and `oxrdf`, on the
  precedent of `mere-rdfc` (D144: "If only inefficient paths exist, we'll make our own"). (D12.)
  Modules follow the specification's algorithms: `context` (processing, inverse context, term selection),
  `expand`, `compact`, `flatten` (node map), `frame`, `from_rdf`. `toRdf` stays with `oxjsonld`, which streams.
- A context that is not in the cache comes back as a named need, as it does today, and nothing is fetched.
- The crate builds for wasm and has no dependency on `mere`. `mere::formats::jsonld` re-exports it, and
  `ContextCache` answers its context requests and parses each context once.
- Nesting is limited to 128 levels and remote contexts to 32, both settable, and a caller can interrupt a run.
  A context inside a context counts as levels, and so does a term that needs another term defined first. A list
  nested too deep to write as `@list` stays as plain statements.
- Where the specification leaves a choice: entries are handled in code point order, language tags keep the case
  they were written in, an empty context is left out, and flattened nodes are sorted by identifier. From RDF, a
  list that loops stays explicit, a number becomes a JSON number only if it fits 64 bits, and a triple term is
  an error.
- Done when: expand, compact, flatten and fromRdf have rows with every fail named; framing has rows on
  `json-ld-framing`; the HTML and remote-document manifests have rows that say which half is the host's;
  expanding then `toRdf` on our own expansion agrees with `oxjsonld` on every toRdf test.
- 2026-12-23: the four operations pass every test they run (380, 245, 55, 53). `toRdf` over our own expansion
  gives the suite's expected dataset on all 334 tests then compared. `#te122` was set aside: `oxjsonld` refuses the
  null `@id` that the expanded form keeps.
- 2026-12-23: JSON-LD in HTML passes its 50 tests at the engine. `acquire::markup::json_ld_document` takes the page
  tree that S8 defines, the page's address and which scripts are wanted (the first, all, or the one a fragment
  names), and gives the JSON and its base. The remote-document tests stay the host's, because the engine opens no
  connection. (Since 2026-12-26 the rule in them is the engine's, S15.)
- 2026-12-24: framing passes the 90 tests of `json-ld-framing` that are for JSON-LD 1.1; 2 are for 1.0 only.
  `frame(document, frame, framing, options, contexts)` reads the frame as a tree of patterns first, and refuses a
  bad one before it looks at a node. The keywords in a frame win over the flags of the call, which are `Framing`.
- A frame can show the same node many times, so its answer can be much larger than its document.
  `Limits::framed_size` ends it, at about a million nodes and values unless the caller says otherwise. A frame that
  embeds always ends on a circle, because a node inside itself is only named.
- Where the text of the framing specification leaves a choice, or differs from its tests:
  - The first of `@id` and `@type` in a frame decides alone, unless `@requireAll` is set. An empty `@id` fits every
    node. Other processors do both.
  - A property with several patterns shows the values that fit any of them, and frames nodes by the first pattern
    for nodes. The text reads the first pattern alone, and `jsonld.js` refuses a second one.
  - A node held against a pattern for values is only asked for the pattern's `@type`, as test 0057 wants.
  - The texts `"true"` and `"false"` count as flags, because W3C's own frames use them.
  - `omit_graph: false` always answers with `@graph`, also around one result or none.
  - A blank node in a frame's `@id`, `@type` or default is refused: its label means nothing in another document.
- Follow-up: `to_jsonld_compact` still has a small compaction of its own. Graphshell's tests fix its output, so
  moving it onto the crate changes both repositories together.

#### Completing toRdf (D16)

- Provide opt-in generalized output whose predicate is an IRI or a blank node. Use one blank
  node map across positions. Do not widen ordinary RDF quads or put a placeholder IRI in them.
- Done when `#te075` compares both blank predicates modulo renaming, the ordinary mode still
  emits only legal RDF, and `#ter04` exercises an offline failed context load and checks the
  specified error rather than accepting any failure. A host sends each request after a grant.
- Also compare `#te122` through both routes. It belongs to the independent expansion check,
  not to the missing cases in the public toRdf row. Keep 1.0-only tests out of the 1.1 row.

- Landed: `mere::formats::jsonld::generalized_rdf` returns `GeneralizedQuad` with a
  named or blank predicate. Conversion omits a null reference without changing expansion
  or JSON literal content. The ordinary reader keeps its RDF type.

### S6. SHACL 1.2

D10: `ValidationOptions::recursion` selects the least fixed point (the default, requiring independent
support) or the greatest (a consistent cycle can stand). The quick check and Rudof use the same
choice. `ValidationReport::recursion` records it. Negative cycles remain refused.

Done, 2026-12-23, and the same at `mark-ik/rudof` `b91bd3a8`, 2026-12-25. What the fork carries, and why, is in its
`UPSTREAM.md`.

- Every approved Core and SPARQL test passes, and both 1.0 suites give what they gave before.
- `mere_shacl::validate` reads shapes as SHACL 1.2. `validate_with` takes `ValidationOptions`: the edition, and the
  severities that keep data from conforming.
- The editions disagree in three places, so a 1.0 pack that depends on one has to ask for 1.0. In 1.2, the
  severities below `sh:Info` don't keep data from conforming; a SPARQL constraint may use `VALUES` for variables
  of its own, and a subquery that hides `$this`; and `$shapesGraph` and `$currentShape` are ordinary variables.
- The shapes of a pack are checked by the syntax rules of SHACL 1.2 Core before they are used. The rules are shapes
  too, made from W3C's draft of them, and `crates/graph/shacl/assets/NOTICE` lists the changes.

#### The seven refused rule tests

Before D17, Mere accepted only selections equivalent to stratified SPARQL 1.2 RL.
These seven tests require execution order or values outside that lowering.

- `same-order`, `SPARQLRule-focus-nodes-isolated` and `run-once-blank-node-feed`: a rule asks what is absent while
  its own layer is still inferring it. Only the rounds define that result, so no lowering gives it. In the third,
  each round also creates nodes.
- `temp-triples-example`: a rule takes the first solution in an order. A rule body of SPARQL 1.2 RL has neither
  `ORDER BY` nor `LIMIT`.
- `expectedPredicate-example`, `-also-inferred` and `-layers`: a rule reads values that shapes compute, from
  `sh:values` or `sh:defaultValue`. Compute those values once per layer and keep a value after the layer
  only when a rule also infers it.

D17 retains the shared evaluator. Lower a rule to RL only where it has the same meaning.
Use a common snapshot for an equal-order group and all its focus nodes; merge at the
group boundary. Respect layers, computed values once per layer, temporary triples,
`sh:runOnce`, blank node identity and ordered limits. Keep supports and retractions,
saved revisions and explicit work limits. A cancelled or incomplete run cannot publish
a partial closure. Done when all 48 inference tests pass, including the seven above;
order permutations agree, edit and replay match a fresh run, and earlier rule hashes hold.

Landed: `mere::rules::shacl::compile` retains an equivalent RL lowering where possible.
Otherwise it schedules operations in the same evaluator. Run-once rules have a separate
iteration before the repeating groups. `Program::start` and `Inference::refresh` keep
supports for the completed revision and replace them only after a complete replay.
This path rebuilds after edits. It does not promise incremental execution of ordered groups.

#### What the first run missed

The first 1.2 run failed 49 Core and 18 SPARQL tests. The work is in `mark-ik/rudof` (D151). The Core misses fell
into these groups:

| Group | Tests |
|---|---|
| Lists: `sh:memberShape`, `sh:minListLength`, `sh:maxListLength`, `sh:uniqueMembers` | 8 |
| `sh:uniqueValuesFor` | 5 |
| `sh:rootClass`, `sh:someValue`, `sh:singleLine`, `sh:nodeKind` additions | 7 |
| `sh:closed` by types, `sh:in`, `sh:xone`, deactivation | 5 |
| Severity: new levels and `sh:conformanceDisallows` | 5 |
| Targets: `sh:shape`, `sh:targetWhere`, implicit class targets | 3 |
| Property pairs over paths, several datatypes | 6 |
| Report detail: messages, reifier shapes, default values, `sh:values` | 10 |

- Done when: Core and SPARQL have ledger rows for 1.2 with every approved test passing or a named reason;
  the 1.0 rows are unchanged; the seven refused inference-rule tests are each implemented or explained.

### S7. RDF semantics

Done, 2026-12-24. All 48 tests of RDF 1.1's semantics and all 29 of RDF 1.2's pass at the engine. Before, 12 of
them were run, by the RDFS pack.

- `mere::values` reads what a literal stands for, for 43 datatypes: 39 of XSD, and RDF's `langString`,
  `dirLangString`, `XMLLiteral` and `JSON`. `rdf:HTML` needs a parser for pages, which is a host's.
- `mere::entailment` answers two questions about some graphs of a dataset, which it reads as one.
  `contradictions` gives the statements that cannot all be true, each time with the cause. `entails` says whether a
  claim follows. Neither adds anything to the graph. The caller says which words have a meaning (none, RDF's, or RDF
  Schema's too) and which datatypes are recognized, and can set limits and stop it.
- Both use the rules of the RDFS 0.2.0 pack. What RDF 1.2 adds is given to the rules as statements:
  a triple term is an `rdfs:Proposition`, and its predicate is a property. A contradiction is a finding and not a
  derived fact, so the pack has no part in it.
- D9: RDFS 0.2.0 identifies the predicate even inside nested triple terms. `Closure::propositions`
  gives the exact terms and their support. A triple term cannot occupy the subject slot of a quad.
  The rule that types a term never asserts the triple inside it or creates a blank-node witness
  (D15). `reopen_local_selection` checks the entire earlier selection, including when
  the lens left the RDFS version implicit. OWL and the rule-text serialization are unchanged.
- `contradictions` does not run the rules over the whole graph. No rule joins two statements about ordinary things,
  so one made-up statement for each property and each class stands for all others with it. What follows for the
  things themselves is then looked up in the index. `entails` does run them over the whole graph.
- Two literals stand for the same thing if XSD calls their values identical, which is stricter than equal:
  - `0` and `-0` are two doubles, and a moment is another value in another time zone. No double is a decimal.
  - The strings, numbers and truth values of JSON are the same values as XSD's strings, doubles and booleans.
  - XML content is compared as DOM's `isEqualNode` compares nodes. So the prefix of an element counts, and a CDATA
    section is not the text that it holds.
  - A duration that is too long to add up, or JSON that is nested deeper than 128 levels, is never called wrong. Its
    value is unknown.
- Two kinds of conclusions are missed, and the documentation says so. One takes a look at the values of a datatype
  one by one: an `xsd:boolean` is one of two, but what holds for both of them is not concluded for it. The other is
  about a triple term that the graph does not have, where all of them are said to be classes or properties.
- A run of rules takes a limit on its statements and a token that stops it, as a query does.
- OWL 2 RL's rule `dt-not-type` asks `mere::values` now, so it covers every datatype of the profile.
- Done when: both suites have rows; the RDFS and OWL 2 RL rows are unchanged. OWL 2 RL's 16 failing positive
  cases are each given a cause here. A cause in the rule evaluator goes to its plan.
- State: done. Over 40,000 random graphs the answers are those of a slow second version, which tries the
  specification's rules one after the other. Each rule of the search was taken out once, and a test fails for all but
  three, which change nothing that can be seen. In 10 million statements `contradictions` takes 0.1 s, and 0.4 s if
  their vocabulary gives ranges to its properties.

#### The 16 conclusions that OWL 2 RL does not reach

None has its cause in the rule evaluator. Theorem PR1 of OWL 2 Profiles promises three kinds of conclusions from the
profile's rules, all about named individuals: that one is in a class, has a property, or is the same as another.

| What they conclude | Tests |
|---|---|
| Things are different | `New-Feature-DisjointDataProperties-002`, `New-Feature-DisjointObjectProperties-001`, `-002`, `WebOnt-differentFrom-001`, `owl2-rl-rules-fp-differentFrom`, `owl2-rl-rules-ifp-differentFrom` |
| A class expression, such as everything but girls | `DisjointClasses-001`, `-003`, `New-Feature-ObjectQCR-002`, `WebOnt-I5.26-010`, `WebOnt-I5.5-005` |
| An axiom about a property | `WebOnt-I5.8-006`, `-008`, `-009`, `chain2trans1` |
| Something that a reflexive property has, which the profile leaves out | `New-Feature-ReflexiveProperty-001` |

D18 adds a separate question over the selected closure, not new stored statements.
Check the requested conclusion, including joint blank node witnesses, against that graph.
Return its support when proved; distinguish an unsupported question or incomplete search
from a disproof. Done when all 16 conclusions above have supported answers and removal
of essential premises invalidates the proof. Check bounds, replay and unchanged results
for ordinary graph queries and pinned OWL 0.1.0. Report the additional checks separately
from what the RL rules alone entail.

Landed: `mere::profile::owl2rl::conclusions::check` checks a conjunction over an
`IndexedRead` of the selected default graph. It can return a proof with supporting
quads, unknown, unsupported, a limit or cancellation. Witnesses exist only within the
question. It does not materialize them or decide arbitrary OWL entailment.

#### Profile recognition and the nine observations outside the RL harness (D21 to D23, D25 and D26)

- Use Mere's RDF reader and a first-party Functional Syntax reader. Both feed one
  structural representation. Use Horned OWL for independent comparison only. Check
  the two readings of each dual-syntax input against one another and investigate
  differences with the comparator against the specification. Check native and Wasm
  builds, limits and cancellation without adding network access to the engine.
- Pause on missing imports and name the required document IRIs. Resume with the
  exact inputs supplied by the host. Retain source attribution through cycles and
  through headerless RDF includes. Check that a cached document can satisfy a
  request, a denied request sends nothing, and missing declarations cannot yield
  a successful partial classification. Exercise both W3C import cases, a cycle
  and an interrupted resume.

- D29 and D30: independently address source graphs and the merged view.
  Check that a cycle does not duplicate data, blank nodes stay apart, conflicts
  show both paths, and the chosen resolution excludes the rejected graph.
- Identify EL, QL and RL from ontology structure. Explain the violated restriction
  for each rejection. Check both supplied syntaxes where present, including imports.
  Keep missing input, unsupported syntax and interrupted work distinct from rejection.
- Done when each of the 91 records has three profile judgments, including the
  explicit negative assertions. Add invalid RL controls: this file labels every
  record RL. Report agreement with the original labels and with the specification
  separately. Preserve each discrepancy with its axiom, cited provision and expected
  answer. A syntax variant is a cross-check, not another record.
- Check the nine observations from their original inputs. The two annotation
  examples require Direct Semantics for consistency and entailment. Keep their
  RDF-based negative counterparts negative. Check the five other observations
  under both interpretations: consistency and entailment for the property chain,
  and contradictions for two ages, the integer range and signed zero.
- Done when every applicable interpretation has evidence, including a model for
  consistency, support for each proof or clash and controls that break it. Distinguish
  a search that cannot decide from a negative answer. Count each observation once;
  keep the interpretation results separate from the RL pack and D18 checks.
  Preserve the pin, hashed rule serialization and ordinary answers. The engine
  opens no connection. A host sends each request after a grant.

### S8. Linked data inside pages

The engine's part is done, 2026-12-23: every W3C test for RDFa 1.1 and for Microdata to RDF passes, and a page
with all three syntaxes gives one dataset. So is the hosts' part: a page opened in Turnstone gives its RDFa and
microdata.

- `acquire/markup.rs` has the trait `Markup`, which a host implements for its page tree: elements with names and
  attributes, and texts, in document order. `read(markup, address, contexts, options)` gives `PageClaims`, as the
  JSON-LD reader did. `ReadOptions` says which syntaxes to read, the page's language, whether to read `role`,
  whether to give warnings, and the microdata vocabularies.
- Every block and every diagnostic names its syntax. Claims that were kept before are read as JSON-LD.
- RDFa's vocabulary expansion and processor graph are functions over the claims: `vocabulary_expansion` and
  `processor_graph`.
- `Limits` bounds what one page may state: 200,000 statements, 64 MiB of text and 256 MiB of work. A syntax that
  passes a limit gives a diagnostic and no statements.
- Mere and Genet don't depend on each other, so the adapter from Genet's `LayoutDom` to `Markup` is above both:
  `page_markup::PageTree` in `graphshell-host`, behind the feature `page-markup`. It also finds the element or the
  script that a statement came from.
- Turnstone reads a page through it for the resource neighborhood, the validation of a kept page, its declared
  schemas and the evidence of an inference.
- D8 (implemented): preserve RDFa and microdata attributes through extension capture and query them
  alongside JSON-LD in kept pages. Check the same mixed page through both paths, retaining the
  source syntax. For HTML WebID profiles keep JSON-LD alone. Verify that a visitor's attributes
  can be searched without becoming identity evidence for the profile owner.
- The suites' home (Mark, 2026-12-24): every suite that states a licence goes into `paredros`. RDFa's and JSON-LD
  framing's are there. Microdata's states none, so it stays a plain clone in `Code/crates`.
- Done when: the RDFa suite's HTML5 tests and the microdata-to-RDF tests have rows; a page with all three
  syntaxes gives one dataset whose statements each name the syntax they came from; a page opened in Turnstone
  gives its RDFa and microdata.

### S9. Proofs made by one repository are verified by the other

`insigne` writes `eddsa-jcs-2022` proofs and `mere` verified `eddsa-rdfc-2022` alone, so a document our own custody
layer signs could not be checked by our own engine.

- Built: `mere::identity::proof::verify` checks `eddsa-rdfc-2022`, `eddsa-jcs-2022`, `ecdsa-rdfc-2019` and
  `ecdsa-jcs-2019`. It follows the specifications' algorithms over `ed25519-dalek`, `p256`, `p384` and
  `serde_json_canonicalizer` (D143).
- The caller names a controller and a purpose. Every proof of that controller for that purpose has to hold, and so has
  every proof that one of them was made over. The answer says for each proof what it covers, and which proofs nobody
  checked.
- A domain or a challenge has to be the one that the caller expects. One that the caller did not expect is refused too,
  since nobody would have compared it. A proof or a key with an end is refused when the caller gives no time.
- A `did:key` needs no controller document. The caller hands in every other one and vouches for it. Its id can be any
  absolute address, such as the `urn:uuid` of a persona or of a device.
- `mere::identity::credential` reads Verifiable Credentials 2.0: the members that a credential and a presentation need,
  their forms, and the validity dates. In a presentation, a credential without a proof counts only when the holder
  issued it. Asking for a credential's status is left to the caller.
- Turnstone checks a kept page's signature with it. Its panel says when a credential has expired or is not valid yet,
  that its status was not asked for, and how many signatures of a block were not checked.
- D5: Dramatis's `insigne` (`d499ec1`) reads compressed P-384 public keys. Mere verifies both
  ECDSA suites using SHA-384 for P-384. Signing is unchanged.
- D6: the full cache includes the three [Data Integrity §2.4 contexts](https://www.w3.org/TR/vc-data-integrity/#contexts-and-vocabularies)
  from `https://w3id.org/security/`: `data-integrity/v2`, `multikey/v1` and `jwk/v1`. Check the
  published SHA-256 digest of each at build time. All three resolve offline. An override with different
  bytes makes the URL unavailable. Other remote documents still require host grants.
- Done when: each suite has rows on the specification's vectors; a document signed by `insigne` verifies in
  `mere` in a test that uses both. All nine examples must verify, with controls for malformed keys and invalid proofs.
- State: all nine examples verify. Each canonical text, hash and signature equals the published one.
  Damaged signatures and malformed keys are refused. W3C's proof sets and chains verify. So do the documents
  that `insigne` signs for a persona, a device and a root, and `insigne` reads W3C's example. 18 rules of the check
  were taken out one at a time, and a test noticed each.

### S10. Remote stores, by grant

A query can ask servers of other people, and a host can read and change their graphs. The engine writes the requests
and reads the responses, and the host carries the requests out.

- `acquire/remote.rs` has a `Grant` for one address. With it a server gets the text of a query and nothing else.
  Values from the graph here and changes of what a server holds are each allowed by a word of their own:
  `with_values` names the variables, `with_writing` allows changes.
- Queries and updates travel as a form unless the grant says otherwise. Every server reads one, and no value ends up
  in an address that somebody logs. Rows are read as JSON, XML and TSV. CSV has no types, so it is neither asked for
  nor read. `PATCH` on a graph is left out: the draft only describes it, and an update does the same.
- `query/federated.rs` answers a query with `SERVICE` clauses in steps. `sparql_federated_on` gives the answer, or a
  `PausedQuery` with its requests, and `resume` takes the responses. It stands beside the query code because all of
  its work is on the algebra of the query.
- `services` lists the servers that a query wants to ask, and the variables whose values would make the questions
  smaller. A host can put that before the person first.
- If one server of a query has no grant, nothing is sent to any of them. A server that another server would ask needs
  a grant too, and a value goes to the first one only if both may see it. Which servers are the values of a variable
  is known only on the way. If one of them has no grant, the query ends there.
- What is sent to a server is its clause and, in a `VALUES` after it, the values that the rest of the query leaves
  over. For that a pattern about the graph here is taken from the query: everything that a row of the clause has to go
  together with, and each `FILTER`, `MINUS` and `EXISTS` that can be checked before the server answers.
- Never sent: a blank node, since it means nothing elsewhere; an address or a language tag that could end its place in
  the text; and the host's own base address. A clause whose rows only go together with blank nodes is not asked. If
  it is `SILENT`, it is asked for no rows, because an answer and a failure mean different things for the query.
- More than 100 rows of values go in several requests, unless the clause has something that each request would
  choose anew, such as `LIMIT` or `RAND`. More than 10,000 rows, or 64 MiB of responses, end the query with an error.
  A host can set all three. Asking without the values instead would change what a server sees and answers, so the
  engine doesn't do it by itself.
- Clauses are asked in the order of the text, each with what the ones before it brought. `NOW`, `RAND`, a `LIMIT` and
  whatever else would come out differently in the next step is worked out once.
- An answer is checked: its columns, that each row has the values it must have, and that a row is about the values
  that were asked for. A server that ignores `VALUES` costs time and changes nothing. Blank nodes of two responses are
  different nodes.
- A time limit also counts the waiting for servers. A server that fails under `SILENT` is named in the coverage note.
- An update with a `SERVICE` is refused as before.
- Done when: the federated-query tests have rows against a local stand-in; a query with an ungranted
  `SERVICE` is refused before any binding leaves, and a test proves it by recording requests.
- State: done, 2026-12-24. All 7 tests of W3C's `sparql11/service` pass over the stand-in, in three formats, and with
  and without values sent. A table of 151 small queries says for each which values go to a server and which
  rows come back. 995,415 random queries asked in steps give the rows that one evaluation gives.
- Hosts (D3, implemented): Graphshell's `mere query` takes explicit server flags for one invocation.
  Turnstone's saved queries let a person inspect and revoke grants. Both are done when a host sends
  each request after a grant, a missing static grant prevents all sends, and only separately granted
  variables leave the local graph. Test the requests each host actually sends. An invitation to query
  a peer does not grant access to a server named inside the query.

### S11. ShEx, the other language for shapes

D142 left ShEx out unless the library for SHACL brings it, and D143 gave it rows only if it is small. Rudof brings the
readers, the compiler and an engine, and the way to them is small. The engine alone is not enough for this plan: it
makes a term of every value, and its answers for single values, for imports and for shapes that extend others had
faults that ShEx's own suite does not see. Those are corrected in our fork.

- `crates/graph/shex` (`mere-shex`) checks an indexed dataset against a schema in ShExC or ShExJ and a shape map. What
  it shares with SHACL's quick check is in `crates/graph/shapes` (`mere-shapes`): the values, the rows of a node,
  circles, the parts that threads take, and when to stop.
- The check works with the index's numbers. For each triple constraint it counts the values that fit, and an interval
  says how often each part of the expression can match with these counts. Where values fit several constraints of one
  predicate, it looks for a way to divide them.
- A shape that leads back to itself has ShEx's meaning, the largest typing in which all rules hold. D10
  does not change ShEx. A schema in which such a circle goes through a `NOT` or an `EXTRA` is refused, as ShEx asks.
- Under D76, `EXTRA` also permits an incoming link that satisfies none of the inverse constraints on
  that predicate. Matching links still count. Test both directions, other predicates and inherited constraints.
- Shapes that extend others are checked the same way, as long as each predicate says for which of them a statement is.
  Rudof's engine checks those where the statements of one predicate have to be divided, and shapes with semantic
  actions. It asks the quick check about every other node and shape.
- The engine opens no connection here either. An import that nobody gave is an error with its address. A schema with
  start actions can't be imported, as ShEx says. A shape that is `EXTERNAL` can be given a definition.
- Semantic actions run what the host registers, once for each match, and only when all that they depend on holds. The
  names of all others are listed. Without a host's extension, nothing in a schema runs.
- A finding says why, in the terms of the schema: which rule, which value, how many, which shape. Limits, stops and
  parts are L9's.
- Not here: `SPARQL` in a shape map, since it would run a query that somebody else wrote.
- Done when: ShEx's own suite passes, forbidden schemas included; the check agrees with ShEx's definition, and with
  Rudof's engine, over random schemas and data; a schema from elsewhere always gets an answer; numbers at 10 million
  statements.
- State: done, with the numbers in the brief (§1). All 1,309 tests of validation pass with the schemas as ShExC and as
  ShExJ, all 484 schemas are read, and all 124 wrong or forbidden ones are refused.
- Hosts (D4, implemented): Turnstone's kept validations must reopen the source revision, ShEx schema,
  shape map and findings with their evidence. Graphshell's `mere validate` must check files with
  either ShEx or SHACL. Compare both hosts' findings for the same inputs under the same language.
  Each language keeps its own semantics. D10 adds a choice for positive SHACL recursion.

### S12. What Oxigraph's authors have corrected since

The published consumers still use Oxigraph 0.5 (engine split D155, D159 and D162).
D39 selects a separate 0.6 line for the migration below.
The W3C rows did not distinguish the original corrections below. At the
first comparison seven of Oxigraph's own nine suites failed over the fork.

- 23 corrections are in the fork, each with a row in its `UPSTREAM.md`: ten for RDF/XML, four for JSON-LD, two for `IN`
  with an empty list, and one each for SPARQL's results as XML, doubles without a digit before the exponent, a duration
  plus a date, blank nodes that several threads read, a prologue between two updates, the canonical form of blank
  nodes, and texts of a language that name none. The file also says what was left out, and why.
- In Mere, each operation of an update has its own `BASE`. The value of a property of a node that has the datatype
  `rdf:langString`, but no language, becomes plain text.
- `mere-rdfc` had the canonical form right already. It has the test of upstream now.
- Upstream's newest own tests are the fork's second measure, next to W3C's. They run whenever the fork moves.
- Done when: upstream's newest tests pass over the fork but for differences with a reason in `UPSTREAM.md`; no count
  of the ledger moves; random queries get the same answers with every kind of plan.
- Original gate passed on 2026-12-25. Two more corrections came with L10: what follows an error in a named graph of Turtle, TriG or N3 stays
  in this graph, and RDF/XML names no invented namespace for a type such as `1Class`.

#### Joint Rudof and Oxigraph migration (D38 to D41)

Mere uses both published suppliers. Family qualification continues, 2027-01-01. Published
[Oxigraph 7c342cdc](https://github.com/mark-ik/oxigraph/commit/7c342cdc88f58de0d47f3c35783738c29fc0ad0c)
and then [Rudof 81cd57eff](https://github.com/mark-ik/rudof/commit/81cd57effb2cf1bd992064583544995294742076).
The [supplier checks](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2027-01-01-two-published-suppliers)
distinguish a difference in column order from a difference in answers.

Use the two selected revisions in D38 and D39, not
moving upstream heads. Preserve the published fork histories and consumers'
ability to rebuild older revisions. Test each claimed upstream replacement
against the held regression cases before removing a local change. Record
retained differences and their reasons in each fork's `UPSTREAM.md`.

- Rudof: verify both editions of SHACL, reports as well as verdicts, node
  expressions, rules, ShEx and cancellation. Exercise pre-bound blank nodes
  and triple terms, custom functions and rejected queries on Mere's own index.
  Keep the constraints-only build free of the store and network client.
- Oxigraph: verify the S4 working copy, the S12 comparison below, S16 and L17
  differential cases, the L5 and L10 planner and exact counting paths, L6
  cancellation including large cells, and L18 timings. Compare with the
  selected upstream development build as well as the held family build.
  Verify the serialized bytes for rules, existing pack identities, replay,
  derived results, and the grant boundary. Preserve valid SPARQL 1.1 queries.
- Family (D75, D77, D78, D79): identify direct dependencies, patch-only roots and independent
  workspaces. Test one coherent set of RDF types with the
  [selected minimum and working Rust](../../2026-08-12_family_composition_thesis_brief.md#shared-rust-toolchain-and-minimum-version-2026-10-13)
  on supported targets. Distinguish a manifest change from a tested build.
- Done when both local forks and consumers qualify together, including
  standalone configurations, native and Wasm checks, clippy, tests, the
  28 W3C regression counts and the three zero targets below. Publish suppliers
  in dependency order, Oxigraph before Rudof. Switch consumers together,
  resolve afresh against the published sources and rerun qualification.
  There is no intermediate consumer switch to Rudof over 0.5.

#### Compatibility at the switch (D42 to D45)

- Compare the selected Rudof tree to the held behavior. Restore only
  demonstrated gaps and retain a regression case for each. Preserve both
  histories when integrating the result.
- Direct consumers take the Oxigraph crates from the same Git branch.
  Keep root patches only for transitive requirements that need them. Check
  each resolved graph for duplicate sources, versions and unintended
  registry fallbacks, including independent guest and web roots.
- Implement Rudof's `query_select_prebound` and `query_ask_prebound` over
  Mere's indexed graph. Test term identity, restricted queries and the
  custom functions used by the shapes. Avoid the text-only fallback for
  blank nodes. Retain the lightweight build and host grant checks.
- Mere owns the serializer for rule identity. Compare the exact bytes
  before hashing DATA and constructed queries, including generated names,
  on both RDFS versions, OWL 2 RL and authored-rule controls. Keep the
  general query formatter upstream's. Check pack loading, replay and
  derived results as well as the serialized bytes.

#### Upstream proposals and query compatibility (D46 to D49)

- Establish a failing control on the selected revision. Carry the relevant
  code and cases from each proposal separately, with its source and any
  adaptation identified. Compare the eventual upstream resolution before
  retiring the local difference. A proposal's own tests alone do not qualify it.
- Exercise both optimized and unoptimized execution. Compare multiplicity
  on alternative paths and negated sets, distinct solutions with hidden
  variables, ordered NaN comparisons, integer conversion at both bounds
  and conditions on malformed numeric literals. Check decimal multiplication
  on either side of zero and at actual overflow.
- Verify strict `GROUP_CONCAT` and explicit `STR` on mixed inputs, including
  a non-string after a string. Check `ASK` with and without modifiers,
  especially LIMIT 0, offsets past the last solution, ordering, grouping,
  HAVING and trailing VALUES. Cover both editions and the consumer paths.

#### Solution identity, fork coverage and canonicalization (D50 to D53)

- A labelled `BNODE` call shares its result with equal labels on the same
  solution only. Keep the scope in evaluation metadata, outside the query
  variables. Exercise duplicate rows, empty and space-containing strings,
  repeated calls across operators, grouped and distinct counts and updates.
  Compare time and memory with and without these calls.
- In the fork's SPARQL checker, one consistent renaming must cover the
  complete result, including blank nodes inside triple terms. Exercise
  reordered results, equal rows with multiplicity, ordered answers and
  both erroneous merging and erroneous splitting of identities. Keep
  Mere's independent whole-table comparison.
- Retain demonstrated correctness fixes throughout the fork, including
  N3. Carry regression cases even for readers Mere does not invoke.
  Compare to upstream before retaining a local change.
- Compare upstream `oxrdfcanon` to `mere-rdfc` on shared RDFC-1.0 inputs,
  including repeated relationships across quads. Keep production output,
  incremental writing, the separate limits of L14 and explicit caller
  overrides in Mere. Keep work-limit refusals separate from differences
  in canonical output.

#### Planner, diagnostic and shape boundaries (D54 to D57)

- Supply Mere's index statistics to the upstream planner. Restore value
  and expression joins and accelerated exact counts there, not in a
  parallel planner. Distinguish estimates from exact execution results.
  Verify L5 and L10 with duplicate values, skewed data and computed keys.
  Compare intermediate row counts, final results and elapsed time.
- The ordinary load API returns a structured syntax error. Carry both
  ends of the range, including the absolute UTF-8 offsets and byte and
  character columns, through chunk boundaries. Keep the readable message.
  Update callers in the same migration. A tool need not parse that message.
- In Mere, refuse the entire shapes document at preparation if any
  embedded SPARQL query contains `SERVICE`. Check unused shapes, nested
  queries, expressions, functions and rules even in the constraints-only
  build. Distinguish clauses from strings and comments. Verify refusal
  before any validation result, rule effect or request. This does not
  change the host grant boundary for ordinary federated queries.
- Restore the SHACL edition switch inside Rudof. Keep S6's default and
  explicit override. Compare 1.0 and 1.2 on severity, pre-binding,
  VALUES and subqueries, including nested validation and the indexed
  quick check. Compare reports as well as verdicts.

#### Expansion, query depth and evaluation context (D58 to D61)

- Transplant the held streaming JSON-LD expansion into the selected
  parser. Check upstream corrections individually, including free-floating
  lists, null term mappings and context propagation. Exercise graph placement,
  the independent expansion comparison and L17 and L18 on the new reader.
- Bound nesting and resource use separately from the length of flat
  SPARQL sequences. D74 sets the default to 4,096 operations in one
  flat sequence. Check 4,096 and 4,097 on native and Wasm, with and without
  optimization. Test overrides in both directions, queries and updates,
  and both sides of the nesting limit. Include planning, evaluation and
  cleanup. Preserve cancellation and the bytes of hashed rule text.
- A calculated integral decimal has no fractional suffix. Verify datatype,
  spelling, STR and sameTerm as well as numeric equality. Do not normalize
  supplied literal spellings. Keep the duration fixture's spelling
  difference visible, including on an evaluator that preserves input terms.
- Offer context-aware custom functions in the evaluator alongside existing
  callbacks. Give shapes functions access to the active graph through Mere's
  index within their granted scope and cancellation budget. Test calls with
  equal arguments in different graphs, including a variable graph name.
  Never substitute a wider graph or infer access from a graph name.

#### Validation calls and kept reports (D62 to D65)

- The new callback receives a missing optional argument as absence.
  Test both former sentinel IRIs as ordinary values, including in nested
  functions. Preserve the existing API for ordinary callbacks.
- Make depth, nested query calls and expression steps configurable at
  their existing scopes and defaults. Offer a work limit for the entire
  validation. Test exhaustion across focus nodes, nested calls and workers.
  A limit that stops validation must reach the caller as incomplete, even
  inside COALESCE, FILTER or BIND. Never report a partial pass as conformance.
- Capture the validation time once. Test NOW across constraints, nested
  functions and workers, including the asserted and combined passes of
  one inference check. Ordinary queries retain their own time semantics.
- Keep the original SHACL or ShEx report with its pinned inputs, settings,
  time and engine revision in Turnstone. Verify offline after restart that
  viewing it does not execute the validator. Distinguish a fresh check even
  when its verdict agrees. Test with a changed clock and changed engine.
  Preserve profile custody and revision checks on evidence access.

#### Validation history and evidence (D66 to D69)

- Give each explicit completed run its own identity. Check two runs with
  identical results, two with different findings and passive reopening.
  Share unchanged data without changing the time, settings or identity
  recorded for any run. A reference must resolve within its own revision.
- Open a history saved before reports were kept as "Saved inputs only".
  Keep the original pin. An explicit recheck creates a new result with
  its own execution context, even if the original engine is unavailable.
- Preserve structured findings and their original explanations. Check
  the exact source blocks, inferred statements, rules and supporting
  premises across restarts and changed engine versions. Test duplicate
  claims, blank nodes, missing sources and changed authority. Opening a
  source still requires custody and the matching journal revision.
- Use separately sealed pages and configurable limits. Distinguish the
  size of a value, the work to decode it and the space for history.
  When space runs out, keep older reports intact and show the new one
  as unsaved. Retry saving that result without running validation again.
  Test an interrupted write, a full store and a successful retry under
  the proper custody. A failed save is not an incomplete validation.

#### Repeated details and recursive shapes (D81 and D82)

- Keep one top-level member-shape result with a detail for each bad
  position. Test distinct and repeated members, languages, order,
  save and restart. Verify compatibility with the first saved format.
- Exercise overlapping recursive targets and different input orders.
  Compare the whole explanation on fresh full and accelerated runs,
  including both recursion modes. Check cancellation during ordering,
  bounded memory, and the cost on recursive and ordinary checks.

#### Storing the original without copying shared facts (D70 to D73)

- Keep the exact rule and identify each premise in the pinned input.
  Assemble the explanation from those references, without running the
  inference engine. Store a premise directly if a reference cannot
  guarantee its availability. Test against the original explanation,
  including two possible proofs for the same conclusion.
- Use the same distinction for terms in a finding. A reference must
  resolve to the original term for the lifetime of the report. Store
  independently generated values directly. Check that a later revision
  with different values at the same positions cannot stand in for it.
- Compress the pages. The default is 1,024 findings, with configurable
  byte limits. Choose boundaries from content so an insertion does
  not displace every later page. Test sparse edits, oversized terms and
  repeated identical findings. Reuse only unchanged content and verify
  order, multiplicity, custody and the separate identity of every run.

#### Current upstream comparison (D33 to D37)

Open, 2026-12-30. Keep the raw upstream run separate from the W3C ledger.
Each upstream test must be accounted for. An old failure is still a failure.

- S4: keep the operation and its `SILENT` flag until evaluation. Check the
  source before touching the destination. Test empty, missing and populated
  graphs, self-transfers, retries, default and named destinations, per-operation
  `BASE`, cancellation and rollback. Check both the fork and Mere's change sets.
- Run upstream's duration cases through Mere's evaluator, including the
  unbound results. Compare direct queries, derived results and replay. Keep
  rule serialization and existing pack identities unchanged.
- Check the offending ranges as well as the text of each diagnostic. Exercise
  Unicode, LF, CR and CRLF across read boundaries and in serial and parallel reads.
- L5: read upstream's structured actions with their graphs. Record exact plans,
  differences in generated names and different operations separately. For
  each different plan identify the responsible optimization, compare answers
  including duplicates and supply comparative measurements. A shared benchmark
  can cover related cases if each case points to what it tests. Control ordering,
  nondeterminism and empty results. A host sends each request after a grant.
- Done when the latest upstream run has zero functional failures, zero
  diagnostic defects and zero unexplained plan differences under those checks.
  A new unexplained difference fails the gate. Keep the fork's `UPSTREAM.md`
  current, the W3C rows at least level and the generated comparisons passing.
  Qualify the local fork and Mere before moving the shared branch. Resolve
  afresh against the published branch and retest its consumers.

### S13. SPARQL 1.0's tests

Mere claimed SPARQL by the suites of 1.1 and 1.2. The suite of 2008 has what these two leave out, because it was
settled then: sorting, `DISTINCT` and `REDUCED`, `OPTIONAL` inside of `OPTIONAL`, `FROM` and `FROM NAMED`, and
comparisons of values whose datatype nobody knows.

- Build: the harness runs `sparql/sparql10`, 285 tests with answers at three layers and 199 of the syntax. It compares
  rows in their order where the query sorts them, takes what `REDUCED` leaves open from the manifest, and gives each
  file that it loads blank nodes of its own.
- Done when: the suite has its rows in the ledger, with every miss named.
- State: done, and there is no miss. One test of the syntax needed a correction in the fork.

### S14. SHACL's node expressions

SHACL 1.2 computes nodes with expressions, in `sh:expression`, `sh:nodeByExpression` and other places. Rudof evaluates
them over Mere's index, so shapes could use them, and no row said how well it does.

- Build: the runner of SHACL's suites also runs `tests/node-expr`. Eight of its tests validate data, and 276 evaluate
  an expression by itself. There the runner asks Rudof over Mere's index and compares the nodes with their order.
- Done when: the suite has its row in the ledger and in the public list, with every miss named.
- State: done, 284 of 284.

### S15. What a server says about JSON-LD

18 of W3C's JSON-LD tests are about the answer of a server: its media type, its redirects, and `Link` headers that name
a context or another form of the document. They had no count, as the engine opens no connection. What an answer
means is the same for every host, though, and a host that gets it wrong reads a document without its context.

- Build: `json_ld_source` in `mere::acquire::negotiate::json_ld`. The host gives the status, the address after all
  redirects, the media type and the `Link` headers. It learns that the body is the document and where its context is,
  that the body is a page with the document in a script, that the document is at another address, or that there is
  none. `JSON_LD_ACCEPT` and `CONTEXT_ACCEPT` are what to ask a server for.
- A page can stand for a context too. `Scripts::Profile` finds the script that says it is one.
- The host still sends each request, and asks its person before it goes to another address (invariant 4).
- Done when: the 18 tests pass, with the suite's files in place of the server.
- State: done, 18 of 18. No host loads contexts or JSON-LD documents over the network yet.

### S16. The JSON-LD reader follows the expansion algorithm

- The streaming reader in the Oxigraph fork uses W3C's expansion steps. It drops the entire value of an
  unknown property. Previously it could read statements or report errors from inside that value.
- A relative `@vocab` or `@base` without a base IRI is an error. Previously the reader could silently omit
  statements. Property and type contexts apply consistently even when one term needs another term's
  definition before its turn.
- Graph containers accept sets, lists and literals. A root graph wrapped in a set still gives
  default-graph statements. An array containing that graph keeps its named graph. Lists nested in
  arrays keep their form where the context calls for a list. The fork's `UPSTREAM.md` records the remaining differences between
  streaming and expanding a complete document.
- Mere's independent expansion preserves an unknown ID map key as a null identifier, restores the
  enclosing context after a null type-scoped context and preserves term protection when processing a
  scalar. `crates/graph/jsonld/tests/reader` compares the resulting RDF datasets and checks refusals.
- Done when: the fork gate passes, the upstream failure list is unchanged, the differential runs
  agree or their differences are explained, and all 28 Mere conformance counts hold on a fresh resolve.
- The fork passed qualification and is published at `7a813cd6`. The matched upstream fixture
  still has the same 114 failing tests. The raw upstream fixture also reports nine GeoSPARQL
  failures from the additional fixture set. All 28 Mere conformance counts held after a full
  dependency resolve. See the receipts for the remaining differential cases.

## Scale

### L1. Measure

What is recorded today stops at 800,000 quads: a build takes 1.8 to 3 s, the index is 38 MB with 27 MB of
per-source records, and an edit refreshes in 0.3 to 1.7 ms.

- Build: `examples/scale.rs`, with a seeded generator (people, documents, a skewed set of predicates, long
  literals, reifiers) at 1, 5 and 10 million quads. It times the load, the first answer, a two-hop join, a skewed
  join, a property path, an aggregate, filters, a sort and how long each takes to stop, and records peak memory.
  Single edits are timed by `quads_apply` in Eidetic. The first 250 MB of dblp's own RDF dump are measured beside it.
- Done when: the table is in the indexed dataset brief at the three sizes, from a quiet machine; quad index
  P3's open item (`externalize_expression_term` on a numeric `FILTER`) has its number.
- State: done. The tables are in the brief (§1, 2026-12-23): 1 and 5 million on a laptop of 2014, 10 million and
  10 million statements of dblp on the ThinkPad. A numeric `FILTER` at 5 million takes 65 ms, and took 75 before L5.

### L2. One copy of each term

`Dictionary` holds every term twice, once in a vector and once as a hash key.

- Build, in Eidetic's `quadstore`: the hash table holds only `u32` ids and hashes through the vector. Terms
  the engine stores are packed: text in shared blocks, with the namespace of an IRI and the datatype of a
  literal kept once. `resolve` returns a borrowed view, and `lookup` takes a borrowed term, so a query
  constant allocates nothing.
- Done when: `term_bytes` is reported beside `memory_bytes`; at 1 million quads term memory is at most half of
  L1's figure; every existing test passes unchanged.
- As built, 2026-12-23: `quadstore::HashIndex` finds ids by hash and keeps nothing else, and `Dictionary` uses it.
  The packed store is the engine's own (`src/dataset/terms.rs`), because it knows what an RDF term is. An IRI is
  the number of its beginning and the rest, a literal the number of its datatype or language and its text. Terms,
  hashes and all, take 22 MB at 1 million statements, where they took 109 MB. Every number, date and text comes back
  as it was written.
- A numeric `FILTER` built a term from the text before it read the number. L5 reads it from the packed text.

### L3. An index that edits and copies in small pieces

An ordering is one long vector, so an insert moves everything after it. That cost grows with the dataset: six
moves of 40 MB each at 10 million quads. A working copy for S4 would copy all of it.

- Build: each ordering is a list of blocks of at most 2,048 row numbers behind `Arc`, with each block's first
  key beside it. A search picks a block, then a place in it. An insert copies one block. A full block splits.
  Copying the index copies the list of blocks.
- As built, 2026-12-23, in `quadstore` 0.2.0: a block holds the rows themselves and no row numbers, up to 256 of
  them, each column in as few bits as its values in that block need. So there is no base table, a wide read never
  leaves its ordering, and six orderings take less memory than the one table and its six lists did. 64 blocks make
  a group, and a copy shares the groups. Blocks of row numbers were built first and measured: they edit as fast,
  but keep the wide read slow and the memory high.
- This replaces the direct insert chosen in quad index P4. A merged overlay was measured there and stalled for
  about 80 ms at each merge; blocks have no merge. It also replaces quad index D4 (quad index D11, 2026-12-24).
- Done when: the P4 equality tests pass over blocks; one edit costs under 0.1 ms at 1 and at 10 million
  quads; copying the index at 10 million costs under 5 ms; a wide read is no slower than L1's.
- State: the tests pass, a copy at 5 million takes 0.06 ms, and a wide read takes 1.2 ms where it took 1.7 (100,000
  statements). One edit is not one row: a statement of ours has eight, and each goes into six orderings.
  Adding one takes 0.13 ms at 0.8 and 0.18 ms at 10 million rows, on a laptop of 2014. The 0.1 ms is met per
  row and missed per statement.

### L4. Load in parallel, and in the open

- Build: a text is read in parts, each part is parsed and numbered on its own core, and the parts' numbers are
  joined once. The orderings are sorted in parallel. A build without threads (wasm) runs the same code in one piece.
- Quads go to the store as they are parsed. Before, each reader collected every quad first, so a load held the
  text, the quads and the index at once.
- A loader reports how many statements it has read, can be stopped, and leaves the previous dataset in place
  until it is done.
- Done when: a parallel load equals a serial one; peak memory while loading is at most 1.5 times the finished
  dataset; 10 million quads load at no less than 1 million per second on the ThinkPad; cancelling returns
  within 50 ms.
- As built, 2026-12-23: `mere::load` reads from any reader and never holds the whole text. N-Triples and N-Quads
  are cut at line ends, which is exact. `oxttl`'s splitter for Turtle says of itself that it "can fail or return
  wrong results", so one core parses Turtle and TriG (until L11), RDF/XML (until L12) and JSON-LD while the others
  number the terms. An error names the same line and says the same as on one core. The limits are a number of
  statements and an amount of memory.
- State: the comparison is a test over made-up data, with parts of 300 bytes. The peak is 1.5 times the dataset, and
  a load stops within 9 ms. Two cores load 0.93 to 1.09 million statements a second. The ThinkPad's four load 1.7
  million a second, and 2.5 million of dblp, and stop within 43 ms at 10 million.

### L5. Plans from real counts

`sparopt` orders joins by fixed guesses about how many rows a pattern has. The index can count a pattern
exactly with two searches.

- Build: the fork's optimizer takes an optional counter, `Fn(pattern) -> Option<usize>`, and falls back to its
  guesses. `IndexedDataset` supplies the counts.
- `externalize_expression_term` is implemented for literals, so a filter does not build strings.
- Done when: with and without counts every W3C query test gives the same answer; the skewed join in L1 starts
  from its rarest pattern and is no slower on any other query in the table.
- As built, 2026-12-23: a bare count is not enough, because the size of a join depends on how many different terms
  the patterns have in the place they share. A dataset answers `estimate_internal_quads` with the quads of a pattern
  and, for each place, how many different terms these have and how unevenly they use them. `QuadIndex::estimate`
  counts the quads exactly with its searches and estimates the rest from 16 sampled rows. The planner takes the
  order with the lowest cost, and a hash join or a for loop at each step. Without estimates it guesses as before.
- Numbers, dates and booleans are read straight from the packed text (`externalize_expression_term`).
- State: done. Every W3C row is as before. 88,000 random queries gave the same answers unplanned and planned from no,
  exact and three kinds of random estimates. The skewed join takes 0.5 ms at 5 million, and took 595. The counts cost
  a query of one pattern 0.02 ms, and no other row got slower by more than the 8 % that two runs differ by.

### L6. An answer without a wait

- Built with S3: `QueryLimits { rows, time }` and a cancellation token on every query entry point, and rows through
  an iterator. Whatever a query gave before it was stopped is right. A test checks that over 18 shapes of query,
  stopped at every point.
- Build: a limit on memory, for what a sort, a group or a join holds; and a check for the token inside a large sort,
  which has none.
- The host's rule: whatever passes one frame runs off the drawing thread. The engine's types that cross
  threads are `Send`.
- Done when: at 10 million quads the first 100 rows of an unordered query arrive within 10 ms; a cancelled
  query stops within 10 ms; a query stopped by a limit says which limit.
- As built, 2026-12-23, in the fork's evaluator: the rows that a join, a sort, a group, a `DISTINCT` or a path keeps
  are copied into pieces of 1,024, and not into an allocation each. The pieces are counted, and every loop over them
  looks at the token. A sort compares bytes that are in SPARQL's order and sorts only what is read. A hash table
  that is full is split, because growing a large one was a stall too. The error comes before anything is freed.
- `QueryLimits::memory` limits what is kept, and the terms that a query computes. An update has no such limit.
- Counts come from the index: `COUNT` over one pattern, alone or for each value of one variable, and
  `SELECT DISTINCT` of one variable. `QuadIndex::counts` skips through the blocks, and a dataset passes it on through
  `count_internal_quads` and `count_internal_quads_by`. A view that leaves out a layer of derived statements still
  reads each one, and so does a query inside of an update.
- State: done, with the numbers in the brief (§1). The first 100 rows of 10 million take 0.05 ms. Of 18 kinds of
  query, 17 looked at the token at least every 9.5 ms, on a machine that was busy. The other took 112 ms: a
  `GROUP_CONCAT` of hundreds of megabytes into a single cell. A memory limit ends that one early.
- D24 recheck, 2026-12-30: all 18 shapes met the 10 ms target, including
  GROUP_CONCAT. See the indexed dataset brief for the separate stop and
  cleanup measurements and the two long runs stopped at 15 seconds.
- D24, verified 2026-12-30. Bound work between cancellation checks while assembling,
  transferring and converting a large cell, including the last row. Preserve complete
  results without imposing a new cell limit. Done when the 18 query shapes meet
  the 10 ms target, including a large single-cell `GROUP_CONCAT`. Measure token
  checks and actual cancellation separately. Check exact uninterrupted results,
  limits, cancellation during the last cell and absence of partial cells in answered
  rows. Requalify the fork and fresh Mere resolution before claiming the fix.
- D28: also offer incremental cell delivery. Callers can consume a large literal
  in pieces with an explicit end or interruption. Keep ordinary rows as whole
  typed terms. Check that reassembly preserves RDF types, language, direction
  and exact text across chunk boundaries. Distinguish empty, unbound and
  interrupted values. Exercise cancellation during delivery and compare the
  complete stream with the ordinary answer.

- D31 and D32: test late type errors and failed HAVING without a text event.
  Reject unsolicited, missing, changed and out-of-order fragments. Exercise a
  large typed term and an unbound neighbor under a real grant. Reject a changed
  query on a continuation. Preserve whole rows on the existing wire form.

### L7. Larger than memory

On the ten-million-statement generated input the packed index takes 162 MB of the 384 MB loaded
dataset, down from 480 MB of 1,426 MB (indexed dataset brief §1). Keeping the entire dataset
resident still limits its size, and reopening the source requires another parse.

- D2: keep a versioned, disposable disk index. Its dictionary and rows may retain dense term ids
  together for that index alone. Resource UUIDs and statement ids remain the durable identities.
- Done when a dataset larger than available memory can be queried, a matching index reopens
  without reparsing the source, and a stale or incompatible index is discarded and rebuilt.
  Compare answers with a fresh build and show that replacing the index preserves durable identities.
- State: `mere::query::disk::DiskIndex` (native `disk-index` feature) holds six row orders and a
  dictionary in a disposable redb database. It hashes the input, format, base and, for JSON-LD,
  context revision. A rebuild replaces the previous snapshot only after the whole source is read.
  The page cache is bounded separately from the memory a query plan or its answers may need.
  A 249,737,780-byte source was queried and reopened under a 160 MiB address-space ceiling.

### L8. A person's own map, after every edit

L1 to L6 measure a dataset that is loaded and stays as it is. A person's map changes with every page. Quad index P4
gave the engine a refresh that reads only what an edit touched, but no host used it: Graphshell built the whole index
again after each edit, while the window waited. That took 154 ms with 10,000 pages and 1.9 s with 100,000.

- The refresh needed the list of edits from whoever records them, and a holder that only sees the map has none. So the
  map says itself what changed. `model::ChangeLog` keeps the last 2,048 changes with the version before each, and
  answers `since(version)` with the names, or with nothing if it can't say. Mere's resources and Graphshell's pages
  both use it. A change without a name makes the log forget, and then all of it is read again.
- A page or a resource that is gone is taken out in place. Before, that was a rebuild.
- A term stays in the dictionary when its last statement goes. A held index is never rebuilt for an edit now, so its
  terms would only grow. It is built anew when it has more than 16,384 terms and twice as many as at first.
- That build, and the first one, read the map on every core with the feature `parallel`: each core numbers the terms
  of 1,024 pages or resources by itself, and the pieces are joined in order. So the numbers are the same as on one.
- `kernel::rdf::HeldIndex` in Graphshell holds an index and follows its graph. The saved queries use it. Knot's kept
  document versions follow their graph over it too (`74828fd`). With 100,000 pages they take 55 ms after an edit
  where they took 206, and nothing without one where they took 81.
- Done when: an index that followed any sequence of edits equals a fresh one; one edit and one lookup fit into a frame
  at 100,000 pages; the terms of a held index stay within a bound.
- State: done, with the numbers in the brief (§1). Finding one page after an edit takes 0.08 ms at 10,000 pages and
  0.10 ms at 100,000. 1,631 edits of 26 kinds gave the same index as a fresh build after each. The first build of
  100,000 pages takes 0.57 s on four cores, and took 1.85 s on one.

### L9. Shapes over a large dataset

L1 to L6 made loading and asking fast. Checking data against shapes was never measured, because W3C's suites have a
few statements for each test. Seven simple properties over 1 million made-up statements took 14.3 s and 3.3 GB on
T-PC, and nothing could stop it, which invariant 5 asks for. Rudof makes a term of every value that it looks at, and
an outcome for every node, right or wrong.

- A quick check goes first. It works with the index's numbers, and makes a term or a text only where a rule needs one.
  A node that it finds right is done. All others go to Rudof, so every finding in a report is still Rudof's.
- It has no answer for `sh:closed sh:ByTypes`, `sh:uniqueValuesFor`, node expressions, queries, computed values, and a
  `sh:deactivated` that isn't constant. Rudof checks every node for those.
- A shape that refers to itself is settled with lists on the heap, using the selected fixed point (D10). Rudof asks the quick
  check whether a nested node conforms, so it never follows a chain through the data. The question is a hook in our
  fork.
- Nodes are checked in parts of 1,024 on all cores. The parts have a fixed order, so a report that ends at a limit on
  findings has the same ones each time.
- `ValidationOptions` takes a query's limits and token: findings, time and memory. `ValidationReport::ended` says how
  it ended, and an incomplete report never says that the data conforms. The report as RDF is only made when it is
  asked for.
- Done when: the quick check and Rudof alone give the same report over random shapes and data, and only wrong nodes
  are left to Rudof; circular shapes have the verdicts of their definition over every small graph; W3C's four suites
  give what they gave; a validation ends within 50 ms of being told to, and says which limit ended it; numbers at 10
  million statements.
- State: done, with the numbers in the brief (§1). What took 14.3 s and 3.3 GB takes 0.75 s and 245 MB. Over 10
  million statements on a laptop with two cores, a rule that the data keeps takes 0.15 to 0.22 s, and the seven
  properties, with 890,061 findings, 8.9 s and 1.5 GB. A stopped validation ended after 46 ms at most, and after 0.5 ms
  where the data keeps the rules. S11 took the seven properties to 6.4 s and 1.1 GB, and the longest wait to 31 ms.
  Only one node with 321,000 wrong values takes longer, 48 to 71 ms.

### L10. Filters that name a value or compare two

`?s a ?type FILTER(?type = :Person)` read the type of everything. Two patterns that only `FILTER(?a = ?b)` connects
were compared row by row, all with all, which never ends with large data.

- A filter on a pattern can say which value one of its variables has: a constant, one of several with `IN`, or
  something computed from what is already known. Only the statements with this value are read then.
- For `=` that is not one term. `1`, `01`, `1.0` and `1e0` are equal, and so are two texts of the same moment. Where
  several terms can be equal to a value, a hash of the value finds them, and the filter itself still decides.
- Two patterns that a comparison connects are joined by the values it compares, also when these are computed, like
  `LCASE(?a) = LCASE(?b)`. The planner takes this for a connection like a shared variable, with its cost from the
  index's counts.
- The same holds in `OPTIONAL`, `EXISTS`, `MINUS` and `UNION`, and limits and stops hold in all of them.
- Done when: random queries over values that are equal without being the same term have the answers of the engine
  before; W3C's and upstream's tests and the ledger's counts stay as they are; a test says how many statements such a
  query reads; numbers at 10 million statements.
- State: done, with the numbers in the brief (§1). Over 10 million statements on a laptop of 2014 a filter on a class
  takes 4.3 ms instead of 206 ms. All pairs of equal names take 0.67 s, where the query did not end within a minute.
  Queries that it does not touch take as long as before, within 7 %.

### L11. Turtle and TriG on all cores

One core parsed Turtle and TriG. Such a text can only be cut where a statement ends, and a dot may as well belong to a
name, a number, a string, an IRI or a comment.

- Build: one core goes over the text as far as it must to find these places. It reads the directives too, so each
  piece gets the prefixes and the base that hold where it begins, and in TriG the graph that it is in. Each core
  parses a piece and numbers its terms, as for N-Triples and N-Quads.
- From the first piece on that can't be read alone, one core reads all the rest, as before. A mistake is such a case,
  because what the parser says about it can depend on what follows. The others are what can't be cut: a statement
  longer than 16 MB, more than 8,192 prefixes, or `5.PREFIX`, where the dot may belong to the number.
- Done when: random texts, with and without mistakes, give the statements, the numbers of the terms and the first error
  of one core, for pieces of any size; stops, limits and progress work as before; W3C's suites and the ledger's counts
  stay as they are; numbers at 1 and 10 million statements, and for dblp.
- State: done, with the numbers in the brief (§1). On a laptop of 2014 with two cores, 10 million statements in Turtle
  load in 10.9 s instead of 15.0 s, and dblp's in 2.02 s instead of 2.77 s. N-Triples and N-Quads take as long as
  before.

### L12. RDF/XML on all cores

Large ontologies, UniProt and many libraries give their data as RDF/XML, and one core parsed it.

- Build: such a file is one `rdf:RDF` with an element for each thing. One core looks for the ends of these elements,
  and the file is cut there. What holds inside of `rdf:RDF`, such as the entities, the prefixes, the base and the
  language, is said before the first of them, so each piece begins with that text and ends with `</rdf:RDF>`.
- No two `rdf:ID` of a file may be the same, and UniProt has hundreds of them for each protein. Each piece keeps its
  own, and they are compared when the pieces are put together. The fork's reader gives them and takes them for that
  (`2553580a`).
- As in L11, one core reads on from the first piece that can't be read alone. What can't be cut are a file without
  `rdf:RDF`, one with more than 64 KB before its first element, and an element longer than 16 MB.
- Done when: random files, with and without mistakes, give the statements, the numbers of the terms and the first
  error of one core, for pieces of any size; W3C's suites and the ledger's counts stay as they are; numbers at 1 and
  10 million statements.
- State: done, with the numbers in the brief (§1). On a laptop with four cores, 4.9 million statements of dblp load in
  2.70 s instead of 7.56 s, and on one of 2014 with two, 10 million made-up ones in 13.0 s instead of 17.8 s. JSON-LD
  follows in L17.

### L13. Rules over large data

With 1 million statements, the rules of RDFS and OWL 2 RL took longer than anything else that Mere does. For 4.9
million statements of dblp RDFS took 73 s and 4.6 GB until its conclusions were in the dataset, and OWL 68 s and
7.2 GB.

- Build: the evaluator uses the numbers that the dataset has for its terms, where it made a text of each before. It
  reads texts for one thing: the order of the held statements, which decides the proof that is found first.
- A rule runs on all cores. The rows of one of its patterns are cut into pieces, and what these find is put together
  in the order in which one core finds it. So each fact keeps the proof that it had before (evaluator plan, D1).
- A derived quad that nobody holds is a row of its own state in the dataset's index (D275). Many are added in one pass
  on all cores. What people hold is read and counted without a look at each derived row.
- An edit goes through the rules as before, and changes only the rows of the facts that came and went. All cores look
  for the facts that have lost their proof and have no other one, and a row that was withdrawn is not found again.
- Done when: the derived quads, their proofs and their routes are those of the evaluator before, for random graphs and
  for dblp; one core and many give the same facts in the same order, for pieces of any size, with limits and after
  edits; W3C's suites and the ledger's counts stay as they are; an edit takes as long as before; numbers at 1, 5 and
  10 million statements.
- State: done, with the numbers in the brief (§1). On a laptop with four cores RDFS over dblp takes 1.9 s and 0.8 GB,
  with its conclusions in the dataset, and OWL 4.9 s and 1.6 GB. Over 10 million made-up statements, which had not
  been tried, RDFS takes 4.7 s and OWL 3.0 s. An edit that many facts rest on takes about half as long as before. One of
  the smallest takes 20 µs where it took 15.

### L14. The canonical form of large data

The digest of a page's statements and every signature rest on the canonical form of RDFC-1.0. Two million statements
of dblp took 8.1 s and 1.6 GB, and ten million don't fit into the memory of a laptop with 8 GB.

- Build: `mere-rdfc` works with numbers where it had texts. All cores write each term once and sort these texts, and
  the place of a term in this order is its code. A statement is a row of four codes, and the rows sort as their lines
  would.
- Hash First Degree Quads runs on all cores. Hash N-Degree Quads, which only blank nodes with equal first hashes need,
  goes on one core as the standard describes it, with limits (declared lens, D8 and D11; refined by D11 here).
  The defaults add four calls and four permutations per distinct blank node to 4,000 and 100,000.
  Explicit limits stay absolute. Proof checks share the allowance across repeated transformations.
- The lines can be taken piece by piece, so a digest doesn't need the whole text in memory. A graph's resource digest
  is made that way, and says what it said before (engine split, D194).
- Done when: random datasets, also with blank nodes that only Hash N-Degree Quads can tell apart, give the text, the
  labels, the counts and the refusals of the code before; W3C's 86 tests pass; the resource digest stays; numbers for
  small documents and at 1, 2 and 10 million statements.
- State: done, with the numbers in the brief (§1). On a laptop of 2014 with two cores dblp takes 1.2 s and 0.4 GB, and
  the digest of ten million made-up statements 2.8 s and 0.85 GB. A document of ten statements takes 18 µs instead of
  43 µs.

### L15. A dataset is written on all cores

One core wrote a dataset. Ten million statements took 5 s in N-Quads, TriG or Turtle, and 9 s in RDF/XML.

- Build: each core writes 4,096 statements at a time. A writer remembers the graph and the subject that it is in, and
  what it has said about that subject. So it is first given the statement with which this subject began, and the last
  one before its own. What it writes for these two is thrown away.
- JSON-LD in the expanded form is still written by one core, because its lists and graphs are only known at the end.
- Done when: random datasets give the text of one core in every format, for pieces of any size; a writer that fails
  ends the work; numbers.
- State: done, with the numbers in the brief (§1). On two cores ten million statements take 3.6 s in N-Quads, TriG and
  Turtle, and 6.2 s in RDF/XML.

### L16. Vocabularies that many pages share

Most pages describe themselves in JSON-LD, with a line that names `https://schema.org`. The context there has 3,000
terms. Mere brings the file, and still processed all of it anew for each such script of each page. That took 13 ms
on a laptop of 2014, and the few lines of the page 0.2 ms.

- Build: the fork's reader can keep the remote contexts that it has loaded and processed, for all parsers that share
  the store. It keeps what they make out of an empty context, and only if nothing else is in it: a context of the page
  itself, one with an error, or an IRI that was resolved against the page's address.
- `ContextCache::full()` and `::minimal()` share one store in the whole process, so what reads pages today gets this
  without a change. A cache that is given another document begins a new store.
- One context can ask for the definitions of 2^20 terms, and then it is an error. For all contexts of a page together
  there are 2^18, as a part of `page_claims::Limits::work`. The page gets the message that it takes too long to read.
- Done when: random documents, over remote contexts that name each other, protect terms and have scoped ones, give the
  statements and the errors of the reader before; W3C's suites and the ledger's counts stay as they are; numbers for
  pages as browsers meet them.
- State: done, with the numbers in the brief (§1). The JSON-LD of a news article takes 0.20 ms instead of 13 ms. A page
  of 167 KB with JSON-LD, RDFa and 200 things in microdata takes 5.5 ms instead of 17.5 ms.
- `mere-jsonld` still processes contexts for each call, about 6.5 ms for schema.org's. It expands, compacts and frames
  what a person exports, and nothing calls it for each page. Its own limit is `Limits::context_terms`.

### L17. JSON-LD on all cores

One core parsed JSON-LD, in 3.2 s for each million statements where TriG takes 1.0 s. And a file that is one object
with a `@graph`, as most programs write it, was kept in memory until its end, 0.6 GB for each million. Ten million
didn't fit into the memory of a laptop with 8 GB.

- Build: the file is cut between the items of the list that it is, or that its `@graph` has. The context and the `@id`
  before the list are said again before each piece.
- They can also stand behind the list, where Apache Jena writes the context. The pieces are read with these keys then.
  What has no context before its list waits for the end of the file, because one could come there.
- As in L11, one core reads on from the first piece that can't be read alone. What can't be cut are a file with other
  keys beside its `@graph`, one with more than 64 KB before or behind the list, and an item longer than 16 MB.
- The text of an object is kept until its end, since what stands there can change what all of it says. It counts as
  memory for `LoadLimits`.
- Done when: random files, with and without mistakes, give the statements, the numbers of the terms and the first
  error of one core, for pieces of any size; stops, limits and progress work as before; W3C's suites and the ledger's
  counts stay as they are; numbers at 1 and 10 million statements and for dblp, for a list, and for an object with its
  context before and behind.
- State: done, with the numbers in the brief (§1). On a laptop of 2014 with two cores, dblp loads in 3.8 s instead of
  6.2 s as a list. As an object it takes 4.8 s instead of 8.1 s, and 0.3 GB instead of 1.1 GB.

### L18. Expand JSON-LD without copying nested objects

The reader buffers an object when a later key can change the meaning of earlier keys. It now
walks the buffered object without copying its contents again for every enclosing object. L17 still
splits large files into pieces. Each piece goes through the same reader as the whole file.

- Done when: L17's randomized tests match the whole-file parse with and without parallel loading.
  Measure elapsed time and peak memory on Y-PC with the same list and graph encodings as L17.
- On Y-PC the two 100,000-case seeds agreed in both builds. Cuts and statement counts
  matched across builds. Statements and first errors matched the whole-file readings.
- The measurements in the indexed dataset brief cover all nine inputs. Times fell 18–27%, with
  identical statement counts. At 10 million statements the context-first input took 24.10 s
  instead of 31.93 s. Peak memory for that input rose from 1,317 MB to 1,424 MB. At the same
  size the list and context-last variants used slightly less memory.

## R1. The repositories agree

- The public registry, `merelyllc.com/content/specs.toml`, is the shared list. This plan compares it with the
  ledger, the stance and each repository's code, and corrects it in the same change as the code it describes.
- The counts come from a run. `scripts/spec_results.py` runs W3C's suites and writes `spec-results.toml`, and the
  registry takes its numbers from that file. With `--check` the script says where the file and a run differ.
- What more than one repository does:
  - Linked data in a page. `mere::acquire::markup` makes statements of it. Genet's `fleece` collects the names of
    types and properties as text. Its README names the reason, and nothing outside Genet reads them.
  - Links. Genet reads the `<link>` elements of a page, Mere the `Link` header of a response.
  - `did:key`. The key and its encoding are `insigne`'s, and Mere builds the DID document around them.
  - Data Integrity proofs and canonical JSON. `insigne` signs the family's own documents and checks them where there is
    neither RDF nor JSON-LD: one proof, and no numbers. Mere checks what anyone signed. Both write canonical JSON with
    `serde_json_canonicalizer`, and Mere's tests have each read the other's.
  - Text selectors of web annotations. They are in `fleece::w3c`, and Inker takes them from there. Knot had the same
    two as types of its own, without a reason, and takes Fleece's now (`73176ad`).
- Done when: every linked-data standard D142 rules on has a registry row; every claim's depth matches the
  ledger; every feature two repositories share is either one implementation or a named reason for two.
- State on 2026-12-25: 27 standards had their counts from one run. The registry has a row for every standard that
  the stance rules on, and it is live at merelyllc.com/roadmap (Mark, 2026-12-25: "yeah"). Knot's two commits are on
  its main.

- D19 and D20: keep the measured denominators. In a detailed v1 row, passes, varying tests,
  failures, unsupported cases, cases outside the profile and untested cases sum to the total.
  An old row lacks that breakdown. Read it without attributing its remainder to failures.
  Done when the released shared reader, registry, and finally Mere agree on all 28 rows,
  and `--check` detects a changed category even with identical pass and total counts.
- 2026-12-29: `paredros` 0.1.1 and registry `5715486` support both original and detailed
  rows. Mere reports each outcome for all 28. The [ledger](../testing/2026-11-09_conformance_ledger.md)
  recorded the two toRdf skips separately. D16 now covers both.

- D22 and D27: show separate measurements inside one OWL entry on the public
  roadmap. Keep the RL rule pack, supplementary conclusions, Direct Semantics,
  RDF-Based Semantics, profile labels and specification judgments distinct.
  Show denominators and explain label disagreements. Do not sum overlapping tests.
  Check each measurement by name, not by its position. Prove the site reads both
  the old and new results before publishing the new file. Check the rendered
  entry and the live counts. Reuse the existing shared reader where possible.

## Findings

- 2026-12-30. The S4 change-set translator can produce both applicable edits
  and statements left to others. The portable proposal owner must treat that
  combination as refusal before invoking the session transaction.

- 2026-12-30, D21 to D23, D25 and D26: the distinction between checking a profile and
  applying the RL pack matters. The 91 records describe 273 judgments. Some
  authors labelled an input QL despite a chain or SameIndividual, others
  labelled a functional data property outside EL. The runner checks the
  [normative productions](https://www.w3.org/TR/owl2-profiles/) rather
  than the feature overviews, and includes conclusion documents under
  [Conformance §3.1.1.1](https://www.w3.org/TR/owl2-conformance/).
  The named disagreements and reasons live in the harness, never in the reader.
  The reader returns an error for an unsupported form instead of inferring a
  negative. The bounded checks have three kinds of evidence: a model, support
  for a consequence, or support for a clash. Other questions can be undecided.
- 2026-12-30, D29 and D30: an import request is not permission to fetch. The host can
  satisfy the requested IRI from its cache. Only a complete closure exposes
  the named document graphs or their explicit merge. Resolution records
  document substitutions, without rewriting imports in the source.
- 2026-12-30, D24, D28 and D31: checking growth alone left another stall. Splitting an
  index block rehashed the large results already in it. The transient
  dictionary now keeps those hashes. The normal row cursor and the optional
  cell reader advance the same confirmed bindings. The latter reports an
  interrupted stream without a row end. Type, language and direction travel
  separately from UTF-8 text.
- 2026-12-30, D27 and D32: the roadmap selects each measurement by name. For delivery
  between peers, a QueryV2 request can offer QueryV3. The peer checks the
  original digest and the result on a continuation. An older reader still
  receives whole rows or a refusal. The browser sees an assembled row, not
  incoming fragments. In Turnstone, `ports/graphshell/src/web_query.rs`
  consumes `RemoteSession::query_read`. The handoff requires the new
  Graphshell client. The table needs no fragment handling of its own.

- 2026-12-29: A second SHACL engine (2C) exists in the pinned Rudof source but is not
  enabled. Its [scheduler](https://github.com/mark-ik/rudof/blob/b34cde490800f46665b1a6b72a2144f32764fa5f/shacl/src/rules/engine.rs)
  could serve as an independent comparison. Its graph copy and a new store per SPARQL
  rule would work against L7 and L13. The result alone cannot replay Mere's saved supports.
  See the [two ordering checks and OWL growth check](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-29-remaining-conclusions).
- 2026-12-29: A versioned OWL pack (3B) could amortize frequent queries but would change
  what queries see, multiply some proofs and need new selections. A full reasoner (3D)
  needs structural admission and an explicit semantics choice. [OWL Direct and RDF-Based
  Semantics](https://www.w3.org/TR/owl2-overview/#Semantics) are not interchangeable.
  EL, QL and DL remain outside the stance. Neither alternative is a change to the existing pin.

- 2026-12-22, **the fork is behind its own line.** Oxigraph released 0.5.14 on 2026-12-09 with ten commits the
  fork lacks. Merged locally with seven of upstream's main-branch fixes, Mere's harness goes from 24 failures
  to 10 and nothing that passed fails.
- 2026-12-22, **upstream's fixes get harder to take.** Of ten more correctness fixes tried from Oxigraph's main
  branch, one applied cleanly. Main changed its string type, its error type and its parser.
- 2026-12-22, **the registry is thinner than the ledger.** It has no row for Turtle, N-Triples, RDF/XML, RDF
  Schema, RDF Semantics, SPARQL Update, the SPARQL protocols and result formats, JSON-LD's API and framing,
  SHACL 1.2 SPARQL or SHACL 1.2 rules. It calls SPARQL 1.2 "full" where the ledger named failures.
- 2026-12-22, **RDFa has two answers.** The registry skips it for Genet; D142 has the engine extract it. Both can
  hold: Genet supplies the tree and Mere reads it.
- 2026-12-22, **a proof written by `insigne` is not one `mere` can verify.** See S9.
- 2026-12-23, **a deeply nested JSON-LD document ends the process.** `oxjsonld` calls itself once per level. In
  a thread with 2 MB of stack, 1,000 nested nodes or lists are read and 2,000 overflow, which no caller can
  catch. A page's embedded JSON-LD can hold that many in under 20 kB. S1 limits it in the fork, because
  Graphshell and Inker call `oxjsonld` directly too.
- 2026-12-23, **`COPY` and `MOVE` from a graph that doesn't exist empty their target.** `spargebra` rewrites both
  into a silent drop and an insert. The specification says only that a service "may return failure". Refusing
  needs the fork to keep them as operations of their own.
- 2026-12-23, **a third of the update suite cannot fail.** 32 of the 94 SPARQL 1.1 update tests also pass when
  the update does nothing. The harness prints that count beside the row.
- 2026-12-23, **two W3C compaction tests ask for a result that loses data.** 842 documents of the suite were
  compacted and expanded again, and kept their statements. The expected output of `#t0080` and `#t0083` does
  not. We give the expected output.
- 2026-12-23, **the suite and the text differ on one compaction step.** For an index held in a property, step
  12.8.9.6.1 compacts the expanded key, and `#t0114` expects the key as the document has it. We follow the suite.

- 2026-12-23, **a cancelled query could end like a complete one.** The evaluator lost an error raised inside of
  `EXISTS` or skipped by `OFFSET`, and a cancelled path query over 1,000 rows went on for 501,000 reads. It
  broke invariant 5. Fixed in the fork, with a test over twenty query shapes.
- 2026-12-23, **merged graphs counted a statement once per graph.** With two graphs that share statements, 15,188
  of 89,597 random queries answered differently than over one graph that holds both. Fixed in the fork. Upstream
  removes the duplicates with a set as large as the result; L6 can merge the sorted orderings instead.
- 2026-12-23, **W3C's suites miss wrong plans.** Every suite passed while random queries gave different answers
  with and without the planner. Seven cases are now tests in the fork. S1's comparison is worth repeating
  whenever the planner changes.
- 2026-12-23, **planning can't be cancelled, so it has to be short.** 255 patterns about one subject took 33 s to
  plan and take 3 ms now. Queries are limited to 128 nested groups and a depth of 256.
- 2026-12-23, **a rule pack's fingerprint depends on how `spargebra` prints a query.** `rules/parse.rs` hashes
  that text. When the fork grouped `a && b && c` differently, Mere refused its own OWL 2 RL pack. The fork keeps
  the old form for up to 32 operands, and its `UPSTREAM.md` says why. A fingerprint over a form we own would end
  the dependence, and would change the identity of every pack that exists.
- 2026-12-23, **a conforming report can have results.** SHACL 1.2 has severities below `sh:Info`, and reports them
  without `sh:conforms false`. Code that reads "conforms" as "nothing to show" is wrong for them.
- 2026-12-23, **one SPARQL test of SHACL 1.2 passes for the wrong reason.** `pre-binding/unsupported-sparql-002`
  expects a failure for its `VALUES`. Its query also uses a prefix it doesn't declare, and that fails first.
  `scope-interactions/admission-prebound-values-draft` covers the rule itself.
- 2026-12-23, **reports with triple terms have no standard comparison.** RDFC-1.0 has none, so the runner compares
  reports with `oxrdf`'s own canonical form.
- 2026-12-23, **a small page can ask for a very large answer.** In both syntaxes, short pages exist whose
  statements, texts or addresses grow with the square of the page or faster. A limit on the page's size doesn't
  help, so `Limits` counts the result and the work. Eleven such pages are tests.
- 2026-12-23, **W3C's page suites miss rules.** With every test passing, a comparison with Rudof's readers over
  random pages found eight rules we read differently from the specifications. They are corrected, and
  `tests/page_markup/rules.rs` has a test for each. The differences that remain were judged one kind at a time,
  and in each kind the text or a W3C test is on our side.
- 2026-12-23, **RDFa's text and its suite disagree about lists.** By steps 8 and 13, the items below a link join a
  list of the link's subject. Test 0226 has them in a list of the link's object. We follow the test, also where
  the object is a new node.
- 2026-12-23, **a computed double is written `1.0E0`.** Oxigraph now writes the canonical form. A host that shows
  a computed number as it comes shows that; S3's typed results let it format the value.
- 2026-12-23, **`spargebra` sorted the columns of `SELECT *`.** SPARQL leaves their order open, and W3C's CSV tests
  want the order of the query. The harness had not run those tests: they are in a manifest of their own, which has
  rows now. Fixed in the fork.
- 2026-12-23, **W3C's tests want `@graph` around a single flattened node.** JSON-LD 1.0 said that flattening with a
  context keeps it. The text of 1.1 no longer does, and three HTML tests still expect it. Other processors disagree
  among themselves. We follow the tests: `flatten` with a context always answers with `@graph`.
- 2026-12-23, **CSV and TSV have no form for a yes or no.** Neither has one in SPARQL 1.1 or in the 1.2 draft, so a
  request for one is refused and nothing is invented.

- 2026-12-23, **a number of threads changes what an error says.** The parser's words about an unfinished statement
  depend on what follows it, and in a part nothing does. The loader reads the failing line once more by itself, so
  that an error is the same however many cores there are.
- 2026-12-23, **a cancelled query waited for its own cleaning up.** A sort of 1 million rows went on for 1.4 s after
  it was told to stop, a group for 0.3 s. A sort had no check inside, and a group freed its table row by row.
  L6 fixed both.
- 2026-12-23, **W3C's tests and random queries find different mistakes.** The planner was wrong twice about a
  `GROUP BY` in a for loop. W3C's tests found the first mistake. The random queries had missed it, because their
  generator never put `VALUES` after a `GROUP BY`. With that form added they found the second, in 1 of 128,000
  answers. Both times the evaluator and the planner disagreed about what a nested pattern returns.
- 2026-12-23, **two wrong answers that no W3C test covers.** A graph that a query names twice with `FROM NAMED` gave
  its rows twice, which 1 of 24,000 random queries showed. `COUNT(DISTINCT *)` also counted the blank nodes of a
  pattern and the unnamed middles of a path, which are not part of a solution. Both came with Oxigraph 0.5.14, and
  are fixed in the fork.

- 2026-12-23, **the refresh of quad index P4 had no caller.** It was built, tested and measured in November, and each
  host still built the index anew. The done-conditions named the engine's own time and no host's. L8 names the host's.

- 2026-12-24, **Mere could not find the keys of our own personas.** It knew controllers by `did:key` and `did:web`,
  and Dramatis calls the documents of a persona, a device and a root `urn:uuid:…`. It also passed over a key's
  `expires` and `revoked` without a word. S9 closes both.
- 2026-12-24, **`insigne` ignores the end of a proof.** A document whose proof has expired passes its check. That is
  Dramatis's to change.
- 2026-12-24, **the Recommendation and the draft of 1.1 sign different texts.** In the canonical JSON suites of 15
  May 2025 a proof is signed as it stands. The draft for Data Integrity 1.1 first puts the document's `@context` into
  it. Mere and `insigne` both follow the Recommendation.
- 2026-12-24, **what JSON-LD drops is found by leaving out each member in turn.** The verifier does that for at most
  128 members, and its time grows with the square of the document. An expansion that reports what it drops would do it
  in one pass, and `mere-jsonld` has none yet.
- 2026-12-24, **Turnstone read a signed block against the page's address.** Data Integrity 2.4.3 gives a signed
  document no base address. A block with relative addresses is refused now.
- 2026-12-24, **Turnstone reads XHTML with the HTML parser.** Over the tree that Genet makes of a page, W3C's 1,306
  tests for RDFa and microdata pass when each page is read by its type. 17 fail when all are read as HTML: 10 XML, 5
  SVG and 2 XHTML pages. Turnstone keeps only HTML and XHTML.
- 2026-12-24, **queries read numbers and durations that XSD does not have.** `oxsdatatypes` took `inf`, `infinity`
  and `nan` in any case, and a duration that ends in `T`. So `"nan"^^xsd:double` was a number for a query, and stood
  for nothing by `mere::values`. Fixed in the fork.
- 2026-12-24, **two rules with different meanings had one digest.** A rule set's digest is taken from the text that
  Oxigraph writes for its rules, and that text left out brackets: `(?a + ?b) * ?c` and `?a + ?b * ?c` came out alike.
  Filters in a group of their own, the `LIMIT` of a nested `SELECT` and the `WITH` of an update changed their meaning
  too. The fork now adds a bracket where the text would be read in another way without it, so a text that was right
  keeps its digest, and no built-in pack moved. A local pack is refused once if a rule of it needed one.
- 2026-12-24, **Oxigraph 0.6 prints extra brackets in expressions.**
  D34 and D39 now require the serialized text and existing pins to survive
  the move. Verify the effect on each pack rather than assuming every digest changes.
- 2026-12-24, **a path can begin at a number.** `:p*` and `:p?` also lead from a value to itself, and `^:p` begins at
  an object. Oxigraph took the start of every path for a node, so `FILTER(?x = 1)` on it became a comparison of terms
  and lost `1.0`. The random federated queries found it. Fixed in the fork; Oxigraph's main has it too.
- 2026-12-24, **a waiting query did not see that its time was over.** The token that carries a time limit looks at the
  clock at one check in 64, and a query that waits for a server makes hardly any. S10 looks at the clock before each
  step.
- 2026-12-24, **the planner took a server to know the row around its clause.** `BIND(?x AS ?y)` in a `SERVICE` counted
  as a value for `?y`, because `?x` has one outside. A server gets the clause without that row, so `?y` has none, and
  a join on it lost rows. The random federated queries found it twice, once after 12,291 that agreed and once after
  114,118. Fixed in the fork; Oxigraph's main has it too.
- 2026-12-24, **434,561 random queries agreed, and ten small ones were wrong.** S10 reads from the query around a
  clause which values matter to it. The variable of a `GRAPH`, of a `BIND`, or of the right side of an `OPTIONAL` can
  have another value there than in the whole row. A filter on such a variable left out values that were needed, and
  rows were lost. Reading the code found nine and one more after the correction. In the random queries, too many
  variables kept the parts from meeting in one. The comparison now puts a clause into one to six layers from a list of
  84, with three variables and few values. It finds the tenth mistake about once in 70,000 queries.
- 2026-12-24, **a `BIND` in an `EXISTS` has no meaning for a variable of the row around it.** The 1.2 draft of
  22 December leaves it undefined, and what Oxigraph gives depends on its plan. The comparison leaves such queries
  out.
- 2026-12-24, **inside an `EXISTS`, a `MINUS` also sees the row around it.** SPARQL 1.1 left open what the row does
  there. The 1.2 draft of 22 December puts it into both sides, as Oxigraph does, so a `MINUS` whose sides share no
  variable of their own takes something away after all. A condition with one can't be checked for a part of a row, and
  S10 waits for the server's answer with it.
- 2026-12-24, **W3C's shapes for shapes lag behind its text.** Packs were checked with the ones for SHACL 1.0, and
  these refuse 13 of the 289 Core and SPARQL files in W3C's own suite for 1.2. The draft for 1.2 can't be used as it
  is. Its shape for paths refers to itself through a negation, which has no defined result, and it lacks rules that
  the text has and has some that the text lacks. Mere's version follows the text.
- 2026-12-25, **the report of a shape that refers to itself changed from run to run.** Over three people who know each
  other in a circle, Rudof's report was empty 145 times in 200, and 55 times it named someone who is right. An outcome
  that was found while another one was only assumed went into the cache that all shapes share. Fixed in the fork, and
  compared with the definition over 40,000 random cases. Where `sh:property` alone leads a shape back to itself, how
  often a finding is repeated can still differ.
- 2026-12-25, **a triple term has no text.** SHACL 1.2 takes the rules about texts from SPARQL's `STR`, which has no
  answer for a triple term. One of Rudof's two engines matched a pattern against its Turtle form, and the other passed
  over it. Fixed in the fork: the term breaks such a rule.
- 2026-12-25, **a circular shape took 11 GB.** Over 10 million statements, the first quick check gave everything with
  a reference back to Rudof, which follows each chain and keeps an outcome for each pair. It takes 1.8 GB now, nearly
  all of it for 1.1 million findings.
- 2026-12-25, **random cases agree and a part is still wrong.** 600 random cases with circular shapes missed two
  mistakes that every way to join three or four nodes shows. Taking out each part of the quick check once showed
  sixteen gaps in the tests. Each has a test now.
- 2026-12-25, **a stopped check waited for what it had found.** Up to 256 parts were checked before anyone looked at
  their findings, and putting 130,000 of them together took up to 50 ms. 64 parts at once cost no time and take 20.
- 2026-12-25, **ShEx's suite passes over 40 wrong answers about single values.** All of its 1,309 tests passed in
  Rudof while `1e30` was at most 5, `"1"^^xsd:boolean` was in `[ true ]`, `"inf"` was a double, and no string was in
  `[ "a"^^xsd:string ]`. A table of values for each rule, written out from the texts of ShEx and XSD, found them.
  SHACL's `sh:in` and `sh:hasValue` had the second one too. Fixed in the fork.
- 2026-12-25, **a shape that leads back to itself through two `NOT`s got a wrong yes.** Rudof settled the inner one
  before the whole circle was settled, and which nodes were wrong depended on their order. The suite has no such
  schema. The comparison with the definition over random schemas found it. Fixed in the fork.
- 2026-12-25, **by ShEx's letter, `EXTRA` forbids more circles than its suite shows.** A shape must not lead back to
  itself through a predicate that it has in `EXTRA`. The text (5.7.4) leaves open the direction of the statement, and
  for a shape that extends others it also concerns the predicates of those. Mere refuses all of these. Rudof accepts
  some, and two that the suite forbids.
- 2026-12-25, **`EXTENDS` took 60 times as long as the other shapes.** Rudof's engine looks for a way to divide the
  statements of a node among the shape and those that it extends, 21.8 s for one shape over 10 million statements.
  Nearly always the predicates already say whose a statement is, and then the quick check takes 0.37 s.
- 2026-12-25, **a letter that is not ASCII ended the program.** Rudof's readers took the first letter of a name for
  one byte, so `:Überschrift` in a schema was the end. ShEx's own schemas with words and fields changed at random
  showed it once in 118,000 cases. Fixed in the fork, and 157,000 more cases found nothing.
- 2026-12-25, **a passed test had not run.** ShExJ is JSON-LD, so its addresses can be relative, and Rudof's reader
  refuses them. The suite's test for that was skipped here and counted as passed. Mere makes the addresses absolute
  before Rudof reads the schema.
- 2026-12-25, **with a limit, the findings were not the first ones.** Each part of the nodes was sorted before the
  limit cut it, so a report with a limit of ten had ten others than the full report has at its beginning. The parts
  keep the order of the data now.
- 2026-12-25, **no hook runs the tests of `spec_results.py`.** One of the four had failed since S7, because what it
  expected was out of date.
- 2026-12-25, **seven moments did not show the longest wait.** The measurement stopped each check at seven moments,
  and the longest wait was 46 ms. The longest time without a look at the stop was 139 ms, in the sort of what a check
  had found. Loops over one node with very many values took 62 to 75 ms, and giving back a million small lists 53 ms.
  The sort can be stopped now, each loop looks, and the lists are in one piece of memory.
- 2026-12-25, **one node can have very many wrong values.** Over 10 million statements, SHACL's check of one node with
  643,000 values, half of them wrong, took 3.6 s and 1.8 GB, and went on for 2.1 s after a stop. Nothing could stop
  Rudof's engine within a node, and it copied each result three times with all its texts. In the fork it looks at the
  stop for each value now, results share their parts, and the limit on results holds within one rule. It takes 1.45 s
  and 751 MB, and ends 48 to 71 ms after a stop, while the texts of its values go back to the system one by one. Every
  other row ended within 31 ms.
- 2026-12-25, **where texts lie in memory counts.** Dropping 643,000 texts took 130 ms when they were made in the
  order of the index and lay in a hash table in another. They are made in the table's order now, and it takes 33 ms.
- 2026-12-25, **a new blank node had the name of another one.** Rudof's graph in memory counted its new blank nodes,
  and number 10 was `_:a`. So a report as RDF, and what RDFa and microdata give, could take a blank node of the data
  for one of its own. They have random names in the fork now.
- 2026-12-25, **W3C's suites don't show what upstream corrects.** All of them passed over the fork, and seven of the
  nine suites of upstream's newest own tests failed. The errors were in answers too: `IN ()` with an error on its left
  side, the canonical form of two graphs with blank nodes that are related twice, whole numbers in JSON-LD.
- 2026-12-25, **an update could not have a second prologue.** SPARQL allows `PREFIX` and `BASE` after each `;`. The
  parser refused them, and no test of W3C has one.
- 2026-12-25, **a page could be kept and not read back.** A text with the datatype `rdf:langString` and no language is
  not a literal. The readers let it pass, and the reader of what Mere had kept refused it. Every reader says the same
  now: RDFa and HTML's JSON-LD take it for plain text, the others refuse it.
- 2026-12-26, **a filter was only ever a filter.** SPARQL's engine used an index for `?s a :Person`, and not for the
  same thing written `?s a ?t FILTER(?t = :Person)`. Generated queries, and people who compare two texts, write the
  second kind. It is a look-up now, and a comparison of two patterns is a join.
- 2026-12-26, **N3's reader mixed up two statements.** A statement may end after its subject there, as in `{ :a . }`.
  The reader kept this subject for the statement around it, so `:g :says { :a . } .` gave `:a :says` the formula. Files
  made at random found it. Upstream's main has the error too, and no suite has such a statement. The fork corrects it
  (`bcba8a2e`), nothing is filed upstream, and Mere reads no N3.
- 2026-12-26, **after an error, a graph's statements lost their graph.** The readers of Turtle, TriG and N3 can go on
  after an error. What followed one inside of a named graph went into the default graph. Of 20,000 random files, 12,186
  of them with errors, 7,973 were read wrong.
- 2026-12-26, **30 of 78 parts could be taken out unnoticed.** The random queries had shown no wrong answer, and still
  no test would have noticed that a look-up reads too much, needs memory that nothing counts, or misses a stop. One
  part was not needed and is gone. The other 29 have a test each now.
- 2026-12-26, **the allocator can invent 5 %.** Joins looked 3 to 8 % slower with L10. A longer way through the join's
  table was a part of it, and is gone. The rest was glibc: after a query it gave memory back to Linux and asked for it
  again in the next one, 293,000 pages where it had been 204,000 before. With `MALLOC_TRIM_THRESHOLD_` set high, the
  two programs take the same time, and a join of 120,000 rows takes 8 to 15 % less than without it.
- 2026-12-26, **two valid forms of RDF 1.2 were refused.** A text in triple quotes inside of a triple term, and a graph
  whose last statement is only a triple in `<< >>`. Random files found both. Upstream's main refuses them too, and
  W3C's suites have neither. The fork reads them (`5191710b`, `a32d1cbe`), and nothing is filed upstream.
- 2026-12-26, **a repair hides what it repairs.** A piece that is cut at a wrong place can't be read, and then one core
  reads it with the rest. The answers were right, so no test noticed: 30 of 132 parts of the loader could be taken
  out. Some were not needed and are gone. The tests now ask that each piece of a text without a mistake can be read
  alone, for pieces of every size.
- 2026-12-26, **`:.` ends a name.** In `:a :b :.base<c>` the dot ends the statement and `base` is a directive, although
  `:a.base` is one name. The loader missed this directive, in 2 of 200,000 random files. The tests write such places 14
  times as often now.
- 2026-12-26, **a page's vocabulary took 65 times as long as the page.** The measurements so far were of large files,
  where one context is processed once. With many small documents nearly all of the time went into it. The cache kept
  the bytes of a context, and not what the reader made of them.
- 2026-12-26, **a context could end the process.** When a remote context names one that can't be loaded, the reader
  forgot to take it off its stack, and the check of this stack failed. Upstream's main has the error too, and W3C's
  suites have no such context. Mere loads only the contexts that it was given, so a page could not do it, but a kept
  context that names another one could. The fork corrects it, and nothing is filed upstream.
- 2026-12-26, **a context of 200 bytes could take all memory.** One of 2.9 million random documents did. A context that
  belongs to a term may import a file, and it is checked when the term is defined. W3C's algorithm limits how deep
  contexts name each other, but it doesn't count imports. When two terms of a file import that same file, it is read
  2^64 times. The reader before did the same. Long lists of contexts that name each other were nearly as bad, and a
  page of 64 KB can name `https://schema.org` 2,900 times after a term of its own, at 13 ms each time. Now each context
  has a limit for its work, and the pages that Mere reads have one for all of theirs. That page ends after 0.54 s.
- 2026-12-26, **a filter without spaces could be read in two ways.** In `FILTER(?a<?b&&?c>?d)` the text from "<" to ">"
  is an IRI, because SPARQL takes the longest token, so the query is wrong and test `syn-bad-26` wants it refused. The
  parser read two comparisons. The fork follows the standard now, and Oxigraph's own list of tests that fail for a
  known reason is one shorter. A query like that has to be written with a space after "<".
- 2026-12-26, **the harness for SPARQL looked away in two places.** It compared the rows of a sorted answer in any
  order, and when a query loads two files it merged blank nodes that have the same label in both. All suites pass with
  both corrected, so no count changes.
- 2026-12-26, **nobody had measured the rules.** `examples/scale` has none, and the evaluator's own plan stopped at
  100,000 statements, where a run took a second or two. With a million they were the slowest part of everything.
- 2026-12-26, **a fact's proof depends on how the rules are planned.** A fact keeps the first proof that is found. So
  the order of the held statements, the order of the joins, and the numbers from which that is chosen decide which
  premises a person is shown. The new evaluator keeps all three, and 18 million facts over four large runs have the
  same proofs as before.
- 2026-12-26, **`Closure::holds` called a statement given that only a schema graph holds.** It asked whether any graph
  of the scope holds it. The answer is about the target graph now, as its description says.
- 2026-12-26, **a rule's new blank node could be one of the data.** An edit chose the names for `BNODE()` before it
  added its own statements, and one of these could bring the same name. They are added first now.
- 2026-12-26, **a canonical text had one line twice.** The canonical form writes a language in small letters. Two
  literals whose languages differed only in capitals gave the same line, and both were written. RDFC-1.0 is about a
  set of statements, so the line comes once now.
- 2026-12-26, **the canonical form refuses what is only large.** Its limit is 4,000 calls to Hash N-Degree Quads, which
  stops a poisoned dataset of 100 statements. An ontology with 2,000 classes, each a kind of one thing and a part of
  another, takes 6,000 calls in 0.06 s, because the ends of its lists all look the same. It is refused. With 50,000
  such classes it would take 150,000 calls and 1.7 s. dblp takes none. D11 changes the defaults.
- 2026-12-26, **a build of everything hides a missing feature.** The hooks, clippy and the tests build the whole
  workspace, and there some crate always asks for `query`. L15 had made the engine need it, which nobody saw until
  Woodshed, which takes `mere` without it, could not build. It took half an hour. Each crate is checked by itself now,
  and `mere` with each set of its features. A hook would find it before the push, and that would be Eidetic's `house`.
- 2026-12-26, **eight checks of the loader did nothing.** A mistake in the text before the items is a mistake in each
  piece, so nothing has to look for it there. The tests noticed this when each part of the code was taken out once.
- 2026-12-26, **a mistake can be told by chance.** If a term definition of a context has two mistakes, Oxigraph's
  reader names the one that its hash map gives first, which differs from run to run. One of a million random files had
  such a context. The comparison accepts what one core says at times.
- 2026-12-26, **a broken file with many items was told wrongly.** When the keys behind the items make the second
  reading fail, the pieces that no core had taken yet were lost. The reader then named the second mistake of the file
  as the first. That needs more pieces than all cores take in two rounds, so the tests showed it only on one core.

- 2026-12-29, **RDF isomorphism alone missed a replay change.** Parsing a sequence
  path gives its intermediate blank a fresh name. `rules/evaluate/algebra.rs` uses
  bound values and occurrences for scheduled solution keys, not the parser's labels.
  `shacl/tests/inference_rules.rs` compares exact output after reparsing and reversing
  both inputs. Keep the existing RL keys and hashed rule serialization.
- 2026-12-29, **An ignored identifier belongs to expansion, not to RDF.** In
  `jsonld/src/generalized.rs`, conversion omits such references before allocating
  blank nodes. A JSON literal containing the same object is data and stays intact.
- 2026-12-29, **A profile label can disagree with the grammar.** The file used
  by `engine/tests/w3c_conformance/owl.rs` labels `New-Feature-ReflexiveProperty-001`
  RL despite [the reflexivity restriction](https://www.w3.org/TR/owl2-profiles/#Axioms_3).
  It labels `Plus and Minus Zero are Distinct` EL despite the
  [exclusion of xsd:float](https://www.w3.org/TR/owl2-profiles/#Entities).
  Neither label changes the semantic question.
- 2026-12-29, **A row boundary is too late to interrupt one large cell.**
  The fork's `GroupConcatAccumulator` grows a string. Mere's `query/indexed.rs`
  interns computed terms and `dataset/terms.rs` returns owned literals.
- 2026-12-30, **An early string need not become a cell.** A later invalid
  input can invalidate the aggregate in the fork's `spareval/src/aggregate.rs`;
  a group can also fail `HAVING`. In `query/answer.rs` an unbound cell and an
  absent row have different meanings. A stream must preserve that distinction.
- 2026-12-30, **The current scorecard has two different keys.** Mere's
  `scripts/spec_results.py` formerly compared by specification alone. The shared reader
  (`eidetic/crates/paredros/src/results.rs`) also accepts engine and graphics
  selectors. D27 uses the engine selector for each measurement of one claim.
- 2026-12-30, **A failed comparison can precede planning.** Upstream actions
  can name both a query and data. The old runner failed to find a query for
  those actions. The comparable run needs Mere's `query/indexed.rs` estimates
  for these graphs. An equal answer alone does not explain a different plan.
- 2026-12-30, **The two application failures have upstream implementations.**
  Upstream keeps graph transfers distinct; the 0.5 parser lowers them before
  Mere's `query/update.rs` sees them. The evaluator has `calendar-ext` enabled
  but lacks duration scaling. The Turtle lexer misses a line break immediately
  after the first byte; `dataset/load/failure.rs` also translates positions.
  See the [upstream comparison](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-30-oxigraph-comparison-and-upstream-review).

- 2026-12-30, **A newer Rudof still names the older Oxigraph.** Its root
  manifest and Mere's current dependencies exclude the selected prereleases.
  Rudof's `QueryRDF` offers pre-bound SELECT and ASK; its `shacl/sparql`
  feature still brings in the store. Mere's `crates/graph/shapes/src/read.rs`
  instead accepts parsed queries. Existing coverage must follow the terms
  through that change of interface.
- 2026-12-30, **Rule identity is a separate serialization contract.**
  Both DATA and constructed queries pass through `rules/parse.rs` before
  stable identifier substitution. A pretty-printer change can alter the
  identity even when it preserves the answer. See the
  [migration comparison](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-30-joint-migration-bases).

- 2026-12-30, **An upstream answer can have the right number of rows and
  still share the wrong blank nodes.** On W3C `bnode01`, upstream 0.6
  shares labels across solutions even with optimization disabled. The
  held fork's `spareval/src/bnode_scope.rs` enforces per-solution scope.
  Compare identities within and across rows, independently of their spelling.
  See the [selected-base checks](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-30-selected-oxigraph-engine).
- 2026-12-30, **Upstream 0.6 narrows ASK syntax.** Its `spargebra` parser
  ends the ASK production after WHERE. The published
  [1.1](https://www.w3.org/TR/sparql11-query/#rAskQuery) and
  [1.2](https://www.w3.org/TR/sparql12-query/#rAskQuery) grammars both
  include solution modifiers. A trailing VALUES clause is distinct.
- 2026-12-30, **The six upstream proposals cover separate defects.**
  Returning one solution per endpoint loses alternatives on some paths;
  treating parser-generated variables as observable instead overcounts
  distinct solutions. The same answer controls matter with optimization
  disabled. See the [local comparison](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-30-oxigraph-proposal-checks).
- 2026-12-30, **A check within one solution misses aliases across rows.**
  The fork's inherited `testsuite/src/sparql_evaluator.rs` makes a fresh
  renaming map for each solution. Mere's W3C judge compares a dataset for
  the whole table. The held label-scope implementation also has a separate
  fault: its private variable can affect `COUNT(DISTINCT *)` in the presence
  of an aggregate that calls `BNODE(label)`. A solution's identity is not
  an extra query binding.
- 2026-12-30, **The N3 subject regression persists on the selected base.**
  A subject alone inside a formula can still replace the outer subject.
  Mere uses the crate but not its N3 reader. See the
  [independent controls](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-30-oxigraph-proposal-checks).
- 2026-12-30, **A term join is not a value join.** The 0.6 plan can
  correlate the two sides of a `sameTerm` filter. On the same store it
  enumerates all pairs before filtering integer against decimal values
  or comparing lower-cased names. The final answers alone hide the cost.
- 2026-12-30, **Error coordinates must survive loading.** The selected
  Turtle reader reports byte columns where the held reader counted
  characters. `dataset/load/failure.rs` reduces positions to a string
  before returning `LoadError::Failed`. Character and byte columns can
  differ on a single line even when absolute offsets agree.
- 2026-12-30, **Rudof's service check depends on the store feature.**
  The selected schema's `record_service` does nothing without `sparql`.
  Mere's constraints-only configuration supplies its own query execution.
  Test an actual clause, a nested clause and inert text separately. The
  selected validator also lacks the held `ShaclEdition` switch. S6 still
  requires both editions. See the [migration controls](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-30-solution-identity-and-migration-controls).
- 2026-12-30, **The selected JSON-LD reader still changes graph
  placement.** A root `@set` containing `@graph` reproduced the old
  default-to-named-graph regression. The 0.6 parser also accepts longer
  flat SPARQL patterns and deeper groups than the held parser. Parsing
  alone does not establish safe evaluation on all targets.
- 2026-12-30, **A numeric match can hide a term mismatch.** The
  in-memory Oxigraph store normalizes decimal spellings that survive
  in the RDF dataset evaluator. Check `STR` and `sameTerm` on the latter
  and through Mere as well as comparing numeric answers.
- 2026-12-30, **Arguments alone do not identify the active graph.** A
  custom query function can receive exactly the same argument in two
  graphs with different statements. The SHACL function evaluation
  [uses the active graph](https://www.w3.org/TR/shacl12-sparql/#sparql-functions-evaluation).
  See the [reader and query probes](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-30-reader-and-query-probes).
- 2026-12-30, **An RDF term cannot reliably signal absence.** The held
  and selected Rudof implementations use different ordinary IRIs for an
  unbound optional argument. Each can collide with an actual argument.
  An absent function result can also be handled by COALESCE, unlike
  cancellation or an exhausted validation budget.
- 2026-12-30, **A pinned input does not pin every query result.** The
  selected evaluator keeps NOW stable inside one query. A second execution
  can return a different time and fresh generated values. Turnstone's
  kept validation history rechecks its pinned input. See the
  [callback controls](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-30-shape-function-callback-controls).

- 2026-12-30, **The current history stores inputs, not reports.**
  Turnstone's `src/trail_memory/kept_validation/history.rs` stores one
  sealed history value. `kept_validation.rs` reuses an entry when the
  revision and shapes agree. Its display projection drops fields from
  `crates/graph/shacl/src/finding.rs`; inference links are built from
  the running validator. Neither the projection nor a new execution
  recovers the original report from an older entry. A single large
  [CLI result](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-30-kept-validation-history)
  can exceed the default limit on a history value.
- 2026-12-30, **Keeping evidence need not duplicate statements.**
  `KeptPageClaims` in `crates/graph/engine/src/acquire/page_claims/kept.rs`
  retains ordered source blocks and their statements. In the
  [storage comparison](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-30-validation-storage-comparison)
  exact references into pinned blocks retained the chosen rule and
  premises without rerunning inference. The space saved by dropping
  those references depends on how many statements explain a finding.
  A fingerprint alone verifies a reconstruction only if one can still
  be made. These were probes, not a choice of stored representation.
- 2026-12-31, **Solution identity crosses rows.** Restarting the
  expected-to-actual blank node map at each row concealed a query error.
  Oxigraph's local `lib/spareval/src/eval.rs` keeps labelled blank nodes
  outside the bindings. The checker must still reject both a split and a
  merge across rows. The per-solution label map has a measurable cost.
- 2026-12-31, **Graph scope constrains optimization.** Supplying the
  current graph to a callback is insufficient. Moving its BIND out of
  GRAPH, pushing a filter into another graph or losing the graph during
  grouping can change the answer. The candidate's
  `lib/sparopt/src/optimizer.rs` protects calls registered as graph-aware.
  Its evaluator distinguishes a bare unbound argument from a failed
  calculation. Verify both again through the Rudof adapter.
- 2026-12-31, **Carry reader state across parts.** In the Oxigraph candidate,
  `lib/oxrdfxml` carries known IDs between parts of a document. Turtle and
  SPARQL keep their byte positions alongside character columns. Mere still
  has to compose absolute ranges and expose them through the load API.
- 2026-12-31, **Flat syntax can hide recursive execution.** A long group
  followed by VALUES and a long UNION without optimization both exposed
  paths past the initial basic pattern fix. In the candidate's
  `lib/spargebra/src/algebra_builder.rs` associative runs can balance.
  OPTIONAL and MINUS must keep their left input. Check combined depth
  across groups as well as nesting before parsing, and test both optimization modes
  through dropping the result. D74 sets the separate flat work limit.
- 2026-12-31, **Check which engine the tests linked.** The selected
  Rudof development suite enables the full store through
  `shacl_testsuite/Cargo.toml` even with the default features off on
  the test command. In addition to the suite, exercise the service guard
  on the constraints-only library with its actual feature set verified.
- 2026-12-31, **An unused validator can still name a service.**
  Recording a custom query only as each shape uses the component missed
  an uninstantiated declaration. Check the declarations themselves in
  Rudof's `shacl/src/ir/schema.rs`. Check the whole document again at
  Mere's preparation boundary, including declarations not compiled to IR.
- 2026-12-31, **Keep function bindings local to one query.** In the local
  `rudof_rdf/src/rdf_core/query/term_binding.rs` a data blank node
  needs a function name that does not already occur in the query.
  Optional parameters receive absence directly. An ordinary expression
  failure can count as absence at an explicitly optional position, as in
  upstream Rudof. A cancelled execution must still fail.
- 2026-12-31, **An error is not a solution to skip.** In Oxigraph's
  `lib/spareval/src/eval.rs`, a plain iterator skip for OFFSET can
  consume a read error or a cancellation. Count successful solutions
  instead. ASK must stop on cancellation even when it is still looking
  for its first matching row. The slice counters need the full range
  of a SPARQL limit even when the host has 32-bit pointers.
- 2026-12-31, **The shape reader and the generator use different paths.**
  Passing the SHACL suite did not establish that Rudof's main library
  built. Its generator still passed borrowed strings where Oxigraph
  requires owned terms in `rudof_generate/src/engine/generator.rs`.
- 2026-12-31, **Count the operations that run together.** In the
  Oxigraph candidate the algebra builder counts the patterns of a
  property list after expansion. A VALUES table counts once, whatever
  the number of rows. UNION alternatives, BIND runs and group filters
  have separate counters. Check the filters lifted out of OPTIONAL too.
- 2026-12-31, **The generator needs owned terms, the report does not.**
  The local Rudof generator now owns the strings in generated terms.
  The graph difference gathers prefixes directly from borrowed triples
  and mapped terms without allocating a triple term for every row.

- 2026-12-31, **Check the raw suites as well as their regression harness.**
  Rudof's test harness compares with a list of known failures. The
  independent runner in `shacl_testsuite` exercises each manifest directly.
  Its summary matters even when the process exits successfully.
- 2026-12-31, **The shapes graph is an input, not the default graph.**
  The 1.0 validator can bind a shapes graph supplied by the caller. The
  candidate indexes that snapshot separately in
  `rudof_rdf/src/rdf_impl/oxigraph/in_memory.rs`. Other queries retain
  the data graph alone. The 1.2 validator treats the two special names
  of 1.0 as ordinary variables.
- 2026-12-31, **Check tokens before resolving prefixes.** An unresolved
  prefix could hide a SERVICE from a parser-only check. The candidate's
  `shacl/src/ir/prebinding.rs` uses the query lexer to distinguish clauses
  and path variables from literal text. Mere must also check query-bearing
  properties the shape compiler does not visit.

- 2026-12-31, **An empty answer can conceal a broken query.** In
  Rudof's in-memory store a missing query index looked like an empty
  graph. Index on demand and invalidate both views on mutation. Require
  an actual match in the selector regression, not just that every returned
  arc has the expected root.
- 2026-12-31, **Provisional answers are not cache entries.** The
  selected SHACL implementation could reuse the answer assumed to break
  a recursive call. The local candidate checks the assumptions before
  sharing answers between workers. A caller may supply a verdict when
  only conformance matters, not as a substitute for a requested result.
- 2026-12-31, **Check during traversal.** Checking only after collecting
  reifier violations did not bound work for a focus node with many values.
  Count results as they accumulate, including their details, and
  distinguish interruption from a negative answer.
- 2026-12-31, **Limits are not unbound variables.** The local Rudof
  candidate returns an incomplete check when a function reaches its
  limit, even inside BIND, FILTER or COALESCE. `ValidationRun` carries
  the clock and the whole-check allowance across worker forks and
  queries. Reuse it for related passes, not for a new validation.

- 2026-12-31, **Check the source before discarding unused shapes.**
  Rudof's local query guard can check a property and its text before
  compilation, without a store. The external function adapter must
  reject missing required arguments, blank arguments and reserved names
  just as the memory store does. Carry one run into each callback.
- 2026-12-31, **A single token can exhaust the stack.** A long
  multibyte literal overflowed in the generated lexer before the flat
  sequence or nesting limits could help. Use the iterative Logos
  backend in `spargebra`. In `spareval` keep the result cursor shared,
  check during concatenation and copying, and reserve space for the
  string's reference count to avoid a final unchecked copy.

- 2026-12-31, **Charge retained work, not streamed answers.**
  In Oxigraph 0.6 a path alternative can stream duplicates. Only
  explicit DISTINCT needs to retain them. In `spareval/src/rows.rs`
  the byte cost of a join depends on the target's term size. Return the
  reservation when the operator drops. Value hashes narrow the search;
  the original condition decides which pairs survive. The hash shortcut
  does not apply if the caller replaces equality or an operand function.
  Keep the comparison and the number of calls in that case.
- 2026-12-31, **A count must describe exactly the graph being read.**
  In `spareval/src/eval/counting.rs` a named-graph count excludes the
  default graph. Fall back to reading quads for merged graphs or repeated
  variables. A projected order can move past DISTINCT only if it depends
  on the projected value and uses unmodified functions. Check the end
  of the index iterator for cancellation even when it supplied no terms.

- 2026-12-31, **Rule identity includes the spelling of the root query.**
  The new CONSTRUCT printer omits the SELECT wrapper and changes how
  inequality and arithmetic are written. Keep the rule grammar's writer
  in `engine/src/rules/parse/identity.rs`. Blank nodes in a query body
  arrive as variables in 0.6. Keep anonymous bindings apart from authored
  variables and from fresh slots in a later block.
- 2026-12-31, **A remote evaluation and a local join have different
  inputs.** In the Oxigraph fork, infer SERVICE with the remote query
  alone, then merge its answer into the local binding. This preserves
  the active graph for a following EXISTS without binding a variable
  inside a request. In Mere, check a transfer's source in the working
  copy before clearing or creating its destination.
- 2026-12-31, **Cancellation checks are not a count of source reads.**
  The evaluator checks each cell as it returns a solution. Measure
  streaming by counting actual quads in the test read adapter in
  `query/indexed.rs`. Keep per-cell checks. In `dataset/load/failure.rs`
  carry both endpoints through the synthetic prefix and the preceding
  chunks. A diagnostic without a reader location has no invented range.

- 2026-12-31, **A successful harness can still contain failures.**
  Read the engine rows as well as the result of the test binary.
  Explicit SELECT * must preserve source order through a chain of BINDs
  to keep the W3C CSV output. Leave implicit projections sorted.
  Compare the OWL materialization trace separately from the direct and
  supplementary proofs.
- 2026-12-31, **A literal can have several orders.** Retain upstream's
  converted lexical forms. ShEx and SHACL still need RDF term equality
  for value sets and promoted numeric and temporal order for range
  constraints. Keep the latter separate from the order used for sorting.

- 2026-12-31, **Keep report nodes distinct across writers.** Each
  validation result can be written separately. A counter that starts
  at one in each writer joins unrelated subjects and can make the report
  point to itself. Keep upstream's per-document renaming and generate
  fresh nodes on output.
- 2026-12-31, **A verdict does not stand in for a report.** The fast
  check can answer a question about conformance without knowing the
  findings. A property that inherits this answer cannot then supply a
  detailed cached report. Mark this dependency in Rudof's recursion
  state as for an assumed answer.
- 2026-12-31, **One scope follows the check.** The lightweight graph
  adapter accepts query setup from the validation language, so ShEx
  does not need SHACL. SHACL registers its own functions and clock.
  The nested graph is the selected data or the exposed shapes graph;
  a callback does not grant access to other graphs or a network.

- 2026-12-31, **Discover data targets once for the selected graph.**
  Mere enters the engine one shape at a time. This bypasses the step in
  Rudof's processor that adds targets from `sh:shape` in the data.
  Use the processor's own helper to extend the schema for that run only.
  A node named by both graphs is still checked once.
- 2026-12-31, **Check the last node of a list.** A terminal
  `rdf:nil` with a value for `rdf:first` or `rdf:rest` invalidates the
  [SHACL list](https://www.w3.org/TR/shacl12-core/#dfn-shacl-list).
  The selected upstream reader stopped before that check. The quick
  comparison found the difference even though both raw suites passed.

- 2026-12-31, **Carry the sign of an extension.** A declaration that
  extends another and also denies that extension made the supplier
  assume a positive cycle. The edge into the base inherits the sign
  of the enclosing expression. A reverse edge belongs to the actual
  descendant, not every occurrence of an extension in an expression.
- 2026-12-31, **A triple term has no string length.** The direct check
  used the combined lengths of the three parts. The selected engine
  rejects string facets on the term. Match it, and retain its checks
  of the subject, predicate, object and reifiers.

- 2026-12-31, **Use the address of the schema.** The supplier read
  relative ShExC references against their file but treated the same
  names in ShExJ as if the file had no address. Its runner reported
  success even with failed cases. The shared ShExJ reader now takes
  an explicit document address. Mere supplies that address instead of
  rewriting the JSON itself. Imports still come from the host.
- 2026-12-31, **Keep the two measures distinct.** The selected
  supplier submodule predates the suite in paredros. Run both.
  Mere checks forbidden recursion through a direct reference or
  `EXTRA` separately, so the supplier's two known exceptions do not
  transfer to the application.

- 2026-12-31, **A graph estimate is not a graph count.** The index
  summaries count occupied named graphs. This helps plan a join into
  a bound graph, but it cannot enumerate empty graphs. Use an inexact
  estimate on both live reads and working copies, never as the result
  of COUNT. Check the filter around a lateral join as well as the
  filter inside its right operand. Upstream can move the test there.

- 2026-12-31, **Equal row counts can conceal a different answer.**
  An extra pair of triples changed the plan for a volatile binding.
  A lookup then generated an ID for each copy of a row. Compare the
  groups of rows sharing a generated value, not the spelling of the
  value or the total alone. Keep the same restriction on repeating
  a function when choosing a lookup as when lifting a binding.
- 2026-12-31, **The outer projection belongs to the input.**
  When the optimized query is written as another SELECT *, the
  variable order in that text can differ from the input. Compare
  every operation against the upstream fixture and check column
  order against the input separately. Do not change expected files.

- 2026-12-31, **A hidden name is absent during optimization too.**
  A binding outside a subquery can reach the evaluator only if the
  subquery projects it. Apply this rule before simplifying BOUND and
  while moving graph patterns. Otherwise a valid federated query can
  lose every answer even when every host sends exactly the right names.
- 2026-12-31, **Anonymous variables need their admitted labels in
  the reference reader.** The newer algebra represents a path step as
  a variable. `ValidatedRule::anonymous_label` distinguishes it from
  an authored variable. The reference evaluator now keeps separate
  anonymous bindings, as it did before the algebra change. Leave the
  production replay key and rule identity serializer unchanged.

- 2026-12-31, **Statement counts and peak memory tell different
  stories.** All nine JSON-LD encodings retained the same statement
  counts in the local migration run. The largest context-first input
  took less time but slightly more peak memory than the L17 baseline.
  Repeat with the final resolved suppliers before reporting a rollout.

- 2026-12-31, **An incoming triple can decide a ShEx check.**
  In `crates/graph/shex/src/check/shapes.rs`, the quick check compares
  the direction as well as the predicate for `EXTRA`. So does the
  independent definition in `src/tests/definition.rs`. In
  [Rudof's correction](https://github.com/rudof-project/rudof/commit/b692a7dcc44ec96664d700565d15cfb71a09cec1)
  the direction no longer matters. The assertion mark still does.
  [ShEx 2.1](https://shex.io/shex-semantics/#satisfiesShape) describes
  the remainder test in terms of outgoing statements. The difference
  concerns values that fit none of the constraints, not the number
  of values allowed to fit.

- 2026-12-31, **Ordinary scorecards do not catch the inverse case.**
  The manifest checks passed with the same code that disagrees in
  `crates/graph/shex/src/tests/extending.rs`. The fixed
  `inverse_extra_agrees_with_the_engine` compares both engines
  independently of the generator. The subquery correction in
  `lib/sparopt/src/optimizer.rs` preserved the optimizer comparison
  below the final projection.

- 2026-12-31, **Incoming and outgoing links now use the same exception.**
  In `crates/graph/shex/src/check/shapes.rs`, the enclosing shape
  decides whether a link may be left unmatched, including constraints
  inherited in `check/extended.rs`. Use Rudof's `is_extra`, not an
  exact comparison of directed predicates. The separate definition
  derives this from the named predicate. The recursion check stands.

- 2026-12-31 (S12, D75): Cargo's workspace membership includes three
  imported packages but misses standalone Cleromancy packages when
  started at the containing roots alone. Count the owned manifests at
  their own workspace roots. Genet owns its adapter to RTC, not RTC
  itself. Keep the name claims, imported patches and frozen releases
  outside the repin.

- 2026-12-31 (S12, D64 to D73): A value from NOW by itself made a
  finding look inferred in Graphshell. One shared run removes that
  difference. Turnstone's old history could not establish what an
  earlier engine had actually reported. Keep the original proof from
  the pinned view, not a newly enumerated route. Store generated
  blank labels by run, since anonymous shapes otherwise change
  whole finding pages even with the same inputs.

- 2026-12-31: The local Graphshell query and non-query builds exposed
  different uses of borrowed RDF terms. The adapters now consume owned
  terms, and Inker's offline fixture uses the upstream constructor. The
  broader Turnstone tests also caught a settings lookup that the focused
  storage tests missed. Check that changing each limit survives a reload.

- 2026-12-31: A passing local query comparison does not change the
  raw Oxigraph exit. Match every reported test to the fork ledger and
  check its operations, requested columns and answers separately. A
  column-order exception is not permission to lose a column or a row.

- 2026-12-31: The browser reads a SERVICE endpoint into a server
  list keyed by owned strings. The host also constructs a variable and
  endpoint from borrowed permission text. Adapt both boundaries to the
  upstream strings. The same per-request grant requirement applies.
  Ten initial family graph checks failed on old local resolutions.
  Refreshing them resolved the existing requirements without new pins.

- 2026-12-31: The selected upstream planner already starts at the
  single award on the skew control. It does not narrow either join
  between equivalent names. Retain the value probes and the final
  comparison. A count from the index need not enumerate intermediate
  rows. Keep the solution scope even where sharing a blank node
  across solutions would cost less.

- 2026-12-31: Inker’s default members built at 1.99, but its explicit
  workspace included the non-default RustPython experiment. The
  upstream move to Malachite 0.15 raised its minimum. Apply D77 to
  every owned root rather than omit the experiment. Test D78 at the
  new minimum. Keep the previous compiler runs as diagnostics only.

- 2026-12-31: Cargo metadata confirms the shared minimum, not whether
  a root will compile. The Retinue probe still built a receipt from
  the token bytes instead of taking them as its client does. Two
  Woodshed ports also resolved Scenograph before the gesture methods
  Graphshell needs. Refresh those resolutions, keeping their former
  locks for comparison, rather than changing the gesture code.

- 2026-12-31: Woodshed’s independent relationship check used only
  `FsBackend::at` but included the entire application storage tree.
  D79 keeps both boots on the same file implementation. Rudof’s
  manifest checks did not exercise every report field or sharing:
  preserve `sh:sourceConstraint` on both findings and details, and
  share invariant data across findings for the same focus.

- 2027-01-01: In Rudof, passing both SHACL manifests did not establish
  parity. The held cases also cover parameter cardinality and syntax,
  class discovery through subclasses, triple terms, overrides, derived
  values and queries made from expressions. Keep the selected upstream
  data model and restore the missing checks, including D80. Woodshed’s
  fixture must name the same three cards each time; normal insertion
  generates new identities in woodshedding/src/rehearsal/sequence.rs.
  In Rudof, validation can derive a value from a property shape during
  a path lookup. Inference instead makes only the expected predicates
  available to the rule. A rule must not see the other defaults through
  a second path lookup. A shape's message is the fallback after the
  validator and constraint component have supplied their messages.
- 2027-01-01: For [closed shapes](https://www.w3.org/TR/shacl12-core/#ClosedConstraintComponent),
  finding a shape by its parameters does not imply a declared type.
  Preserve that distinction when writing the graph. A declaration on
  sh:reificationRequired applies across the constraints using it, while
  a declaration on sh:reifierShape belongs to one such constraint.
  Evaluate a node target with its declaring shape as the focus in the
  data graph. Keep the spelling of literal arguments for STR and sameTerm
  even when the SPARQL store indexes their numeric values.
- 2027-01-01: A shape may depend on itself through a chain of calls
  inside SPARQL. Follow the parsed calls in both feature selections
  (Rudof rudof_rdf/src/rdf_core/query/calls.rs). End the expression
  line before wrapping it in a projection. Otherwise a trailing comment
  can hide a validation failure.
- 2027-01-01: Preserving only the selected message in
  [Finding](../../../crates/graph/shacl/src/finding.rs) lost other
  languages and nested results before a report could be kept.
  Preserve both, including a list's order. In the
  [shortcut](../../../crates/graph/shacl/src/quick.rs), a known clean
  result can avoid a check. A failure needs the original target group
  to explain it. For recursive shapes even two full validations can
  produce different details with identical top-level findings. Sorting
  the finished results cannot restore a branch cut earlier in a cycle.

- 2027-01-01: The order of focus and value nodes decides which path
  returns to an unfinished call. Visit terms by RDF spelling in a
  shape that can reach a cycle, including the callers outside the
  cycle. Leave ordinary shapes and singleton checks alone. Watch for
  cancellation during ordering. A list keeps its own sequence, even
  when two bad members have the same value.

- 2027-01-01: Inference can add an explicit target. Read sh:shape
  again on the next rule snapshot, just as for a new data graph.
  An intervening class need not be a shape for its own superclass
  to act as a condition. Reuse the shape condition compiler for
  rules and write only declared conditions.
- 2027-01-01: Turnstone can resolve two versions of the same trait
  inside spareval when an independent dependency changes. Keep the
  upstream 0.11 requirements before the ranges were widened for
  Debian. Test with both versions present elsewhere in the graph.
  See Oxigraph UPSTREAM.md and engine split D137.

- 2027-01-01: A constraint SELECT is not a node expression. The
  [1.0](https://www.w3.org/TR/shacl/#sparql-constraints-syntax)
  and [1.2](https://www.w3.org/TR/shacl12-sparql/#sparql-constraints-syntax)
  constraints require the focus in the projection. Check the
  predicate position of PATH before substitution; an IRI could
  otherwise become a subject or object. Include unused shapes.

- 2027-01-01: A successful host check can hide failed guest builds.
  Graphshell's builder clears the parent's Rust selection. Make the
  selected compiler the first executable on the build path and
  inspect each nested result. Count actual guest builds, not the
  host's status. Check hooks with Git as well as the hooks directory:
  Git can register a hook in the repository's configuration.

- 2027-01-01: The current consumer manifests have 151 Oxigraph 0.5
  patches in 23 generated blocks and five more hand-written entries
  in Woodshed's Redshank workspace. At the switch use house for the
  generated blocks, account for Redshank separately and inspect actual
  sources. Preserve Soothsayer's separate Mora revision.

- 2027-01-01: Converting an owned Oxigraph string to text by
  formatting it lost the interruptible transfer of D24. Move unique
  storage and copy a shared value at UTF-8 boundaries with a stop
  check per block. Charge only complete values. Allocate the final
  string directly when reading packed terms for an answer or sort.
- 2027-01-01: Passing a source override to a parent Cargo invocation
  does not set it for a guest built by an integration test. Check
  the guest's own resolution after running the parent.

- 2027-01-01: The [query syntax](https://www.w3.org/TR/shacl12-sparql/#sparql-constraints-syntax)
  allows PATH only as a triple predicate. Substitution can turn an
  invalid template into valid SPARQL. Check the unmodified query too.
  Rudof checks the template; Mere checks every query literal in the
  shapes graph for SERVICE before preparing any shape.

## Decisions

- **D1. Fix graph placement and rerun qualification (Mark, 2026-12-28):** The broad seed-14 comparison found 12 differences in 90,000 inputs. An isolated graph wrapped in a root set was assigned a blank-node graph, although the expansion algorithm puts its statements in the default graph. Mark answered "Fix graph placement, add regression tests and rerun qualification before publishing (Recommended)". The follow-up directed regression tests and requalification for all graph placement errors. The same correction covers an isolated graph introduced by a nest and graphs whose sibling values disappear in expansion. Arrays and expanded objects with other entries retain their named graphs. Outcome: applies engine-split D142.

  Links: area The stack · draws on engine-split D142 · plans engine-split P6 · summary Follow W3C root-graph placement for JSON-LD and rerun qualification with regression tests for the graph-placement errors found.

- **D2. Persist a rebuildable index (Mark, 2026-12-29):** "1A" (question 3). A versioned disk index may retain its own dense ids. They have meaning only with that index's dictionary and never replace durable identities. Outcome: refines indexed-dataset D2; applies Stack 6.

  Links: area The stack · draws on stack.6 · amends indexed-dataset D2 · plans standards-scale L7 · summary Allow dense ids within a disposable disk index, keeping UUIDs and statement ids authoritative.

- **D3. Remote SPARQL in both hosts (Mark, 2026-12-29):** "2C" (question 11). Use the same grants in Graphshell's CLI and Turnstone's saved queries. The engine prepares requests. A host sends each request after a grant. Sharing local values needs a separate grant naming the variables. Outcome: applies Stack 3.

  Links: area The stack · draws on stack.3, engine-split D142 · plans standards-scale S10 · summary Give both hosts server-specific SPARQL grants and separate permission to send named values.

- **D4. ShEx in both hosts (Mark, 2026-12-29):** "3C" (question 13). Extend Turnstone's kept validations and provide batch validation for both languages in Graphshell's CLI. Keep ShEx and SHACL distinct. Outcome: applies Stack 3.

  Links: area The stack · draws on stack.3, engine-split D143 · plans standards-scale S11 · summary Support ShEx alongside SHACL in kept page validations and the CLI.

- **D5. Read P-384 keys and verify proofs (Mark, 2026-12-29):** "4A" (question 8). Extend `insigne` and Mere using established libraries. This decision does not add P-384 signing or change the keys we issue. Outcome: applies Stack 2.

  Links: area The stack · draws on stack.2, engine-split D143 · plans standards-scale S9 · summary Read P-384 public keys in Dramatis and verify both ECDSA suites in Mere without changing signing.

- **D6. Bundle the three security contexts (Mark, 2026-12-29):** "5A" (question 9). Download and bundle the three digest-checked W3C contexts named in S9 so proof checking can use them offline. This approval covers those three documents only. Outcome: applies Stack 2.

  Links: area The stack · draws on stack.2, engine-split D142 · plans standards-scale S9 · summary Ship the three Data Integrity §2.4 contexts after verifying their published hashes.

- **D7. Keep types on query pages for invited peers (Mark, 2026-12-29):** "6A" (question 5). Version the wire change and encode each bound cell as an N-Triples term in the existing page structure. Outcome: applies Stack 3.

  Links: area The stack · draws on stack.3, engine-split D142 · plans standards-scale S3 · summary Preserve RDF types in peer query results with one N-Triples term per bound cell.

- **D8. Read page markup without widening identity evidence (Mark, 2026-12-29):** "7A (although i'd think authorship identity could be handled by the authing of the stack?)" (question 7). Extend kept-page queries and extension capture to RDFa and microdata. Keep the HTML identity profile restriction. Outcome: applies Stack 2.

  Reading, not ruled: an authenticated participant can vouch for particular claims. Authentication of the person saving a page alone does not identify the author of every statement on it.

  Links: area The stack · draws on stack.2, engine-split D142 · plans standards-scale S8 · summary Preserve and query page markup while keeping HTML identity profiles limited to JSON-LD.

- **D9. Advance the RDFS pack to 0.2.0 (Mark, 2026-12-29):** "8A" (question 10). Bring the engine's two RDF 1.2 triple-term conclusions into the pack. Authorize the corresponding RDFS digest and pin change only. Preserve existing pinned selections, the OWL pin and the serialization of hashed rule text. Outcome: applies Stack 3.

  Links: area The stack · draws on stack.3, engine-split D142 · plans standards-scale S7 · summary Advance RDFS alone to 0.2.0 for RDF 1.2 triple terms and preserve earlier pinned selections.

- **D10. Choose the meaning of positive SHACL recursion (Mark, 2026-12-29):** "9A" (question 12). Keep the least fixed point by default and offer the greatest fixed point. Record the choice with validation. ShEx keeps its own semantics. Outcome: applies Stack 3.

  Links: area The stack · draws on stack.3, engine-split D143 · plans standards-scale S6 · summary Offer both positive SHACL recursion interpretations with the least as default.

- **D11. Scale canonicalization work with the blank nodes (Mark, 2026-12-29):** "10A" (question 14). Add four calls and four permutations per distinct blank node to the defaults of 4,000 calls and 100,000 permutations. Honor explicit caller limits. Keep refusing the W3C poison case. Outcome: refines declared-lens D8 and D11.

  Links: area The stack · draws on engine-split D143 · amends declared-lens D8, declared-lens D11 · plans standards-scale L14 · summary Scale the default canonicalization work limits by four of each per blank node.

- **D12. Keep Mere's JSON-LD processor (Mark, 2026-12-29):** "11A" (question 2). Retain mere-jsonld for the document operations and the independent streaming reader for ingestion. Keep comparing the two. Outcome: applies engine-split D144.

  Links: area The stack · draws on engine-split D144 · plans standards-scale S5 · summary Retain the owned JSON-LD processor alongside the streaming reader.

- **D13. Hide separately from deleting (Mark, 2026-12-29):** "12C" (question 4). DELETE retracts only the caller's assertions and reports statements others still assert. A separate reversible operation hides a statement from a personal view. It leaves the assertions intact. Outcome: applies Stack 3.

  Links: area The stack · draws on stack.3, engine-split D142 · plans standards-scale S4 · summary Keep SPARQL DELETE per asserter and add a separate reversible personal hide.

- **D14. Save personal hides on this device (Mark, 2026-12-29):** "A. Save it for this person and graph on this device, across restarts." Views of that graph on this device share the preference. It does not accompany the graph or enter personal sync. Outcome: refines D13.

  Links: area The stack · draws on stack.3 · amends standards-scale D13 · plans standards-scale S4 · summary Keep personal statement filters for one person and graph on the device across restarts.

- **D15. Expose the exact triple term (Mark, 2026-12-29):** "A. Return the type against the exact term through a separate conclusion API; keep ordinary RDF output legal." Return the exact term and support without adding a blank-node witness. Outcome: refines D9.

  Links: area The stack · draws on stack.3 · amends standards-scale D9 · plans standards-scale S7 · summary Return the triple term's proposition type separately from the ordinary RDF graph.

- **D16. Separate generalized JSON-LD output (Mark, 2026-12-29):** "1a". Offer blank predicates by explicit request through a separate API. Ordinary graphs remain RDF. Outcome: applies Stack 3.

  Links: area The stack · draws on stack.3, engine-split D144 · plans standards-scale S5 · summary Give generalized JSON-LD output a separate type without changing ordinary RDF.

- **D17. Run all SHACL inference rules in the shared evaluator (Mark, 2026-12-29):** "2a (but scope 2c's feasibility?)". Add the required execution order to the shared mechanism. Keep lowering where equivalent. Assess a second engine without selecting it. Outcome: applies Stack 3 and refines engine-split D143.

  Links: area The stack · draws on stack.3, engine-split D143 · plans standards-scale S6 · summary Implement all 48 SHACL inference cases in the shared evaluator.

- **D18. Check OWL conclusions on demand (Mark, 2026-12-29):** "3a (compare b and d, too)". Answer additional conclusions with support separately from the materialized closure. Keep the OWL pin and serialization of hashed rule text. Outcome: applies Stack 3.

  Links: area The stack · draws on stack.3, engine-split D142 · plans standards-scale S7 · summary Check additional OWL conclusions without extending the stored rules or changing earlier answers.

- **D19. Account for every test in the score (Mark, 2026-12-29):** "4a". Separate failures, unsupported cases, cases outside the profile and tests not run. Preserve existing pass and total counts when only reporting changes. Outcome: applies Stack 3.

  Links: area The stack · draws on stack.3 · plans standards-scale R1 · summary Report what happened to the tests outside the pass count.

- **D20. Extend the shared reader before the writer (Mark, 2026-12-29):** "A. Include Eidetic and authorize a compatible paredros release after checks, then update the site before Mere writes the new fields. (Recommended)" Outcome: refines D19.

  Links: area The stack · draws on stack.3 · amends standards-scale D19 · plans standards-scale R1 · summary Support both forms of a results row in the shared reader and registry before using the new form in Mere.

- **D21. Identify EL, QL and RL (Mark, 2026-12-29):** "1A". Recognize all three profiles and explain violations. Keep full EL, QL and DL reasoning out. Outcome: refines engine-split D142; applies Stack 3.

  Links: area The stack · draws on stack.3 · amends engine-split D142 · plans standards-scale S7 · summary Identify all three OWL profiles independently of reasoning.

- **D22. Report both readings of the profile tests (Mark, 2026-12-29):** "2A". The specification governs classification. Publish agreement with the unmodified fixture as well as the specification-based measurement. Explain every difference. Outcome: refines D19.

  Links: area The stack · draws on stack.3 · amends standards-scale D19 · plans standards-scale R1 · summary Keep fixture agreement separate from specification correctness.

- **D23. Check both OWL interpretations where applicable (Mark, 2026-12-29):** "3A". Support bounded Direct Semantics for the nine observations and check the five eligible ones independently under RDF-Based Semantics. Compare the two when both apply. Outcome: refines D18.

  Links: area The stack · draws on stack.3, engine-split D142 · amends standards-scale D18 · plans standards-scale S7 · summary Distinguish the two meanings of an OWL conclusion without changing the stored rule pack.

- **D24. Interrupt work inside a large query result (Mark, 2026-12-29):** "4A". Work in bounded pieces through construction, transfer and conversion in Oxigraph and Mere. Preserve complete answers and caller-selected limits. Outcome: applies Stack 8.

  Links: area The stack · draws on stack.8 · plans standards-scale L6 · summary Keep cancellation responsive inside large cells without a new size cut-off.

- **D25. Own the OWL reader (Mark, 2026-12-30):** "5A". Reuse Mere's RDF reader, implement OWL Functional Syntax and share one structural representation. Compare independently with Horned OWL rather than linking it into the engine. Outcome: applies Stack 3 and D21.

  Links: area The stack · draws on stack.3, standards-scale D21, standards-scale D23 · plans standards-scale S7 · summary Read both OWL syntaxes in Mere and use Horned OWL for independent comparison.

- **D26. Pause for missing OWL imports (Mark, 2026-12-30):** "6A". Name the missing addresses. The host can supply cached documents. A host sends each request after a grant. Resume against the documents supplied, detect cycles and retain provenance. Outcome: applies Stack 8 and D3.

  Links: area The stack · draws on stack.8, standards-scale D3, standards-scale D25 · plans standards-scale S7 · summary Resolve OWL imports through a resumable host boundary with source attribution.

- **D27. Keep one OWL roadmap entry (Mark, 2026-12-30):** "7A". Extend Mere and `merelyllc.com` to show the rule pack, supplementary conclusions, both semantic checks and both profile measurements separately. Reuse the shared reader where possible. Outcome: refines D22.

  Links: area The stack · draws on stack.3, standards-scale D20, standards-scale D23 · amends standards-scale D22 · plans standards-scale R1 · summary Present distinct OWL results together without combining their denominators.

- **D28. Offer incremental cells (Mark, 2026-12-30):** "8A". Offer an optional interface for reading a large literal in pieces with an explicit end or cancellation event. Preserve complete typed terms for ordinary callers. Outcome: refines D24.

  Links: area The stack · draws on stack.8 · amends standards-scale D24 · plans standards-scale L6 · summary Deliver large cells incrementally by request and preserve ordinary whole-term rows.

- **D29. Keep the source graphs (Mark, 2026-12-30):** "9A". Keep one named graph per source document. Merge explicitly for reasoning. Derived statements do not become assertions of a source document. Outcome: refines D26.

  Links: area The stack · draws on stack.3 · amends standards-scale D26 · plans standards-scale S7 · summary Identify each OWL assertion by document and reason over an explicit merge.

- **D30. Stop at an import conflict (Mark, 2026-12-30):** "10A". Distinct versions of one ontology or an explicit incompatibility stop the read. Report both identities and paths. Retain the caller's choice with the result. Outcome: refines D26.

  Links: area The stack · draws on stack.8 · amends standards-scale D26 · plans standards-scale S7 · summary Resolve competing ontology versions explicitly.

- **D31. Send only confirmed cells (Mark, 2026-12-30):** "11A". Finalize the group and apply HAVING and late expression errors before offering the first piece of text. Outcome: refines D28.

  Links: area The stack · draws on stack.8 · amends standards-scale D28 · plans standards-scale L6 · summary Do not expose speculative text as a result.

- **D32. Negotiate continuations with a peer (Mark, 2026-12-30):** "12A". Include Graphshell and Turnstone integration. Preserve QueryV2 and the page budget. Negotiate a versioned continuation for oversized cells with the same result identity and grant checks throughout. Outcome: refines D7 and D28.

  Links: area The stack · draws on stack.8, standards-scale D28 · amends standards-scale D7 · plans standards-scale L6 · summary Deliver oversized query rows to a peer that accepts continuations.

- **D33. Check graph transfers at the source (Mark, 2026-12-30):** "I'll take the recommendations" (1A). For `COPY`, `MOVE` and `ADD` between different graphs, a missing named source is an error. With `SILENT` the operation succeeds without changing either graph. An existing empty graph transfers normally. A self-transfer does nothing. Outcome: refines S4 and applies engine-split D162.

  Links: area The stack · draws on engine-split D162 · plans standards-scale S4 · summary Distinguish missing graphs from empty graphs before transferring statements.

- **D34. Enable duration arithmetic throughout Mere (Mark, 2026-12-30):** "I'll take the recommendations" (2A). Use the same multiplication, division and error semantics throughout Mere, including derived answers and replay. This is a calendar extension. Preserve the text hashed for rules. Outcome: applies engine-split D162.

  Links: area The stack · draws on engine-split D162 · plans standards-scale S12 · summary Use upstream duration arithmetic consistently without changing rule identities.

- **D35. Report both coordinates (Mark, 2026-12-30):** "I'll take the recommendations" (3A). Preserve Unicode code point columns for readers. Give tools exact UTF-8 byte columns and offsets. Correct the line count and support upstream's diagnostic format. Outcome: applies engine-split D162.

  Links: area The stack · draws on engine-split D162 · plans standards-scale S12 · summary Locate parser errors in characters and bytes.

- **D36. Account for every optimizer difference (Mark, 2026-12-30):** "I'll take the recommendations" (4A). Require the responsible optimization, executable answer comparisons and comparative performance evidence for each difference. Different plans may stand on that evidence. Unexplained differences fail qualification. Outcome: refines S12 and applies engine-split D162.

  Links: area The stack · draws on engine-split D162 · plans standards-scale S12 · summary Explain and test different plans rather than require identical plans.

- **D37. Prefer upstream fixes (Mark, 2026-12-30):** "stay close to them, as close as we can" so "we can still participate in the development they're doing and benefit from it". Check upstream before writing local code. Take compatible fixes and tests directly, adapt what depends on the next release, and identify the remaining local differences and why they are needed. Keep separate changes traceable to their sources so they can retire when upstream covers them. The 0.5 base and the rule text commitment stand. Outcome: applies engine-split D155, D159 and D162.

  Links: area The stack · draws on engine-split D155, engine-split D159, engine-split D162 · plans standards-scale S12 · summary Prefer compatible upstream fixes and keep local differences identifiable and removable.

- **D38. Adopt Rudof development and verify patch retirement (Mark, 2026-12-30):** "1A" (migration). Use [9c76d2b5](https://github.com/rudof-project/rudof/tree/9c76d2b5af77605995e0f5aba24ce3f430f446f7), beyond 0.3.56. Retire equivalent local patches after verification. Preserve fork history and the earlier pinned commits. Outcome: refines engine-split D150; applies D37.

  Links: area The stack · draws on standards-scale D37 · amends engine-split D150 · plans standards-scale S12 · summary Move Rudof to the selected development revision and verify replacements before retiring patches.

- **D39. Establish a separate Oxigraph 0.6 line (Mark, 2026-12-30):** "2A" (migration). Start `mark-ik/0.6` from [b3b209d7](https://github.com/oxigraph/oxigraph/tree/b3b209d73d7d600cc34ec31e77933054c92fb540). Transplant necessary differences only. Keep `mark-ik/0.5` intact. This replaces the 0.5 base for new work in D37, not the serialization or grant requirements. Outcome: refines D37 and engine-split D155.

  Links: area The stack · draws on engine-split D155, standards-scale D34 · amends standards-scale D37 · plans standards-scale S12 · summary Base the new fork line on upstream Oxigraph 0.6 development and preserve 0.5.

- **D40. Advance the shared Rust minimum (Mark, 2026-12-30):** "3A" (migration). Select Rust 1.99 for the active first-party family, independently of the working stable compiler. Qualify affected repositories together. Preserve the historical declarations of published versions. Outcome: refines the family composition brief's shared minimum.

  Links: area The stack · draws on standards-scale D39 · plans standards-scale S12 · summary Qualify the active family together at a minimum Rust version of 1.99.

- **D41. Switch consumers once (Mark, 2026-12-30):** "4A" (migration). Qualify the two updated forks together. Consumers may switch before an official Oxigraph release, but not to an intermediate Rudof refresh on 0.5. Require local gates, ordered supplier publication, fresh resolution and full retest. Outcome: applies D33 to D40 and engine-split D144.

  Links: area The stack · draws on standards-scale D38, standards-scale D39, standards-scale D40, engine-split D144 · plans standards-scale S12 · summary Qualify both forks together and move consumers once, even before the 0.6 release.

- **D42. Reconstruct Rudof from upstream behavior (Mark, 2026-12-30):** "5A" (migration). Start with the selected upstream implementation. Restore a family difference only where a comparison shows what would otherwise be lost. Preserve published history. Outcome: refines D38.

  Links: area The stack · draws on standards-scale D37 · amends standards-scale D38 · plans standards-scale S12 · summary Reconstruct Rudof from upstream and restore only demonstrated gaps.

- **D43. Name the development supplier directly (Mark, 2026-12-30):** "6A" (migration). Direct consumers of Oxigraph crates take them from `mark-ik/0.6` by Git. Retain root patches where transitive dependencies need them. Verify one copy of each crate. Outcome: refines engine-split D159 for the new line and applies engine-split D144.

  Links: area The stack · draws on engine-split D144, standards-scale D39 · amends engine-split D159 · plans standards-scale S12 · summary Use direct Git dependencies on the 0.6 line and retain necessary transitive patches.

- **D44. Bind terms through Rudof's interface (Mark, 2026-12-30):** "7A" (migration). Implement the upstream pre-bound SELECT and ASK interface over Mere's index. Retain lightweight feature separation, cancellation and the grant boundary. Outcome: refines engine-split D151 and applies D42.

  Links: area The stack · draws on standards-scale D42 · amends engine-split D151 · plans standards-scale S6 · summary Use Rudof's binding interface with Mere's own evaluator.

- **D45. Mere owns the rule identity serializer (Mark, 2026-12-30):** "8A" (migration). Preserve the exact representation used for rule identity in Mere and leave the general upstream formatter alone. Verify byte-for-byte compatibility without repinning packs. Outcome: refines D34 and applies D39.

  Links: area The stack · draws on standards-scale D39 · amends standards-scale D34 · plans standards-scale S12 · summary Preserve rule bytes in Mere independently of upstream query display.

- **D46. Verify upstream proposals independently (Mark, 2026-12-30):** "Aaaa" (migration 9A). Take a proposed fix before merge when the defect and correction are independently reproduced. Preserve provenance and regression cases. Reconcile it with the eventual upstream implementation. Outcome: refines D37.

  Links: area The stack · draws on standards-scale D39 · amends standards-scale D37 · plans standards-scale S12 · summary Carry verified upstream proposals separately and reconcile them when upstream settles them.

- **D47. Truncate excess decimal precision (Mark, 2026-12-30):** "Aaaa" (migration 10A). Truncate decimal multiplication toward zero at 18 fractional digits, consistent with division. Sub-step products become zero. True overflow remains an error. Outcome: applies D46.

  Links: area The stack · draws on standards-scale D46 · plans standards-scale S12 · summary Distinguish discarded fractional digits from decimal overflow.

- **D48. Require explicit text conversion (Mark, 2026-12-30):** "Aaaa" (migration 11A). Keep strict `GROUP_CONCAT`. Do not implicitly convert IRIs or numbers. Callers can request their lexical forms with `STR`. Outcome: applies D37.

  Links: area The stack · draws on standards-scale D37 · plans standards-scale S12 · summary Keep text conversion explicit for GROUP_CONCAT.

- **D49. Accept solution modifiers on ASK (Mark, 2026-12-30):** "Aaaa" (migration 12A). Restore the standard ASK grammar in the fork for SPARQL 1.1 and 1.2. Keep parser and result regressions rather than rewriting queries in Mere. Outcome: refines D39.

  Links: area The stack · draws on stack.3 · amends standards-scale D39 · plans standards-scale S12 · summary Accept and evaluate ASK solution modifiers across both editions.

- **D50. Keep solution identity out of query variables (Mark, 2026-12-30):** "13A" (migration). Use evaluator metadata for labelled `BNODE` scope. Distinct counts compare the actual bindings. Measure the overhead in time and memory. Outcome: refines D39.

  Links: area The stack · draws on standards-scale D36 · amends standards-scale D39 · plans standards-scale S12 · summary Scope labelled blank nodes to a solution without changing the variables counted.

- **D51. Compare blank nodes across the entire result (Mark, 2026-12-30):** "14A" (migration). Correct the fork's checker to enforce a consistent one-to-one correspondence across rows. Keep Mere's independent comparison. Outcome: refines D36.

  Links: area The stack · draws on standards-scale D50 · amends standards-scale D36 · plans standards-scale S12 · summary Check blank node identity across the whole result in both independent checkers.

- **D52. Preserve demonstrated correctness fixes throughout the fork (Mark, 2026-12-30):** "15A" (migration). Carry verified corrections and regression tests even outside the features Mere currently uses, including the N3 subject fix. This does not extend to unrelated features. Outcome: refines D39 and applies D37.

  Links: area The stack · draws on standards-scale D37 · amends standards-scale D39 · plans standards-scale S12 · summary Retain demonstrated correctness fixes across the fork including N3.

- **D53. Use upstream canonicalization for comparison (Mark, 2026-12-30):** "16A" (migration). Keep `mere-rdfc` in production with incremental output and separate work limits. Use `oxrdfcanon` as an independent comparator, not a second production engine. Outcome: applies D11 and refines L14.

  Links: area The stack · draws on standards-scale D11, standards-scale D39 · plans standards-scale L14 · summary Compare canonical results with upstream while retaining Mere's production implementation.

- **D54. Extend a single upstream query planner (Mark, 2026-12-30):** "17A" (migration). Supply index statistics, restore value-based joins and exact counting, and cover other measured gaps in the upstream optimizer. Do not maintain a second planner. Outcome: refines D36 and applies D37.

  Links: area The stack · draws on standards-scale D37 · amends standards-scale D36 · plans standards-scale S12 · summary Extend one upstream planner for indexed value joins and exact counts.

- **D55. Return syntax ranges through the ordinary API (Mark, 2026-12-30):** "18A" (migration). Expose structured errors with the offending range, character and byte columns and offsets. Update callers together. Outcome: refines D35.

  Links: area The stack · draws on standards-scale D41 · amends standards-scale D35 · plans standards-scale S12 · summary Make exact syntax locations available directly without parsing messages.

- **D56. Reject SERVICE across a shapes document (Mark, 2026-12-30):** "19A" (migration). Any embedded SERVICE clause, even in an unused query, makes preparation fail before validation starts. Apply this to the lightweight build as well. Outcome: refines D44.

  Links: area The stack · draws on stack.8 · amends standards-scale D44 · plans standards-scale S6 · summary Reject embedded service clauses before a shapes document can run.

- **D57. Keep edition-aware validation in Rudof (Mark, 2026-12-30):** "20A" (migration). Restore the SHACL edition switch inside Rudof for all consumers. Keep 1.2 the default and 1.0 explicitly selectable. Outcome: refines D42 and applies S6.

  Links: area The stack · draws on standards-scale D44 · amends standards-scale D42 · plans standards-scale S6 · summary Give all consumers the same SHACL edition behavior in Rudof.

- **D58. Transplant the streaming expansion implementation (Mark, 2026-12-30):** "21A" (migration). Retain the surrounding upstream parser, port our expansion and incorporate newer upstream corrections individually. Preserve the independent document processor. Outcome: refines D39 and applies D12.

  Links: area The stack · draws on standards-scale D12, standards-scale D37 · amends standards-scale D39 · plans standards-scale S16 · summary Carry the streaming expansion inside the selected parser and compare upstream corrections individually.

- **D59. Separate flat query length from nesting (Mark, 2026-12-30):** "22A" (migration). Allow longer flat SPARQL queries through bounded iterative processing. Keep configurable nesting and resource limits. Outcome: refines D39 and applies L6.

  Links: area The stack · draws on standards-scale D45 · amends standards-scale D39 · plans standards-scale L6 · summary Bound actual nesting and resources separately from the length of flat SPARQL patterns.

- **D60. Keep calculated whole decimals consistent (Mark, 2026-12-30):** "23A" (migration). Use the spelling `0` rather than `0.0` for a calculated decimal zero, retaining the decimal datatype. Preserve explicitly supplied spellings. Record the duration fixture discrepancy rather than hiding it in numeric comparison. Outcome: refines D34 and applies D47.

  Links: area The stack · draws on standards-scale D47 · amends standards-scale D34 · plans standards-scale S12 · summary Preserve written decimal terms and use the existing whole-number spelling for calculated decimals.

- **D61. Give custom functions their evaluation context (Mark, 2026-12-30):** "24A" (migration). Extend Oxigraph's callback API to support controlled access to the active graph through Mere's index. Keep ordinary callbacks compatible, and preserve cancellation and grants. Outcome: refines D44 and applies D56.

  Links: area The stack · draws on standards-scale D56 · amends standards-scale D44 · plans standards-scale S6 · summary Pass the active graph to context-aware functions without broadening their authority.

- **D62. Represent missing arguments directly (Mark, 2026-12-30):** "25A" (migration). In the new callback API an absent argument is distinct from every RDF term. Never reserve a legal IRI for absence. Outcome: refines D61.

  Links: area The stack · amends standards-scale D61 · plans standards-scale S6 · summary Keep optional arguments distinct from all RDF terms.

- **D63. Make validation work limits configurable (Mark, 2026-12-30):** "26A" (migration). Retain upstream defaults for depth, nested calls and expression steps. Offer a budget for the whole validation. Report exhaustion explicitly as incomplete validation. Outcome: refines D61 and applies L9.

  Links: area The stack · amends standards-scale D61 · plans standards-scale L9 · summary Expose the existing limits and an overall budget with explicit exhaustion.

- **D64. Use one time per validation (Mark, 2026-12-30):** "27A" (migration). Share one captured time across constraints, nested functions, workers and the asserted versus inferred comparison. Outcome: applies D61.

  Links: area The stack · draws on standards-scale D61 · plans standards-scale S6 · summary Observe one clock reading throughout a validation.

- **D65. Keep the original report (Mark, 2026-12-30):** "28A" (migration). Preserve the original report with its pinned inputs, execution settings, time and engine revision. Distinguish viewing that report from running the validation again. This covers Turnstone's kept SHACL and ShEx validations. Outcome: refines D4 and applies D64.

  Links: area The stack · draws on standards-scale D64 · amends standards-scale D4 · plans standards-scale S6, standards-scale S11 · summary Keep the report and its execution context separate from any later check.

- **D66. Record each explicit check (Mark, 2026-12-30):** "29A" (migration). Keep a separate entry for every explicit completed run and share identical stored data. Viewing a report does not create a run. Outcome: refines D65 and applies Stack 6.

  Links: area The stack · draws on stack.6 · amends standards-scale D65 · plans standards-scale S6, standards-scale S11 · summary Distinguish executions even when their data is shared.

- **D67. Identify history without an original report (Mark, 2026-12-30):** "30A" (migration). Label old entries "Saved inputs only". Offer an explicit recheck that creates a newly dated report. Outcome: applies D65 and D66.

  Links: area The stack · draws on standards-scale D65, standards-scale D66 · plans standards-scale S6, standards-scale S11 · summary Never present a later check as the missing original.

- **D68. Preserve the original explanation (Mark, 2026-12-30):** "31A" (migration). Keep structured findings, source references, inference rules and supporting premises. Source documents remain under existing custody and access controls. Mark asked "how much storage can be saved?" by reconstructing instead. Compare space and retrieval cost before changing this choice. Outcome: refines D65.

  Links: area The stack · amends standards-scale D65 · plans standards-scale S6, standards-scale S11 · summary Preserve which facts and rule explained a finding at the time.

- **D69. Keep a completed report visible when storage fills (Mark, 2026-12-30):** "32A" (migration). Use separately sealed, paged storage with configurable limits. Preserve existing history, show the new report as unsaved and allow retry after freeing space without revalidation. Outcome: applies D66 and Stack 8.

  Links: area The stack · draws on standards-scale D66, stack.8 · plans standards-scale S6, standards-scale S11 · summary Distinguish an unsaved result from an unfinished check.

- **D70. Keep the original rule and references to its premises (Mark, 2026-12-31):** "33A" (migration). Reassemble the explanation from the exact facts without rerunning inference. Store otherwise unavailable facts directly. Outcome: refines D68.

  Links: area The stack · amends standards-scale D68 · plans standards-scale S6, standards-scale S11 · summary Reassemble the chosen explanation from its original premises.

- **D71. Refer to facts that remain available (Mark, 2026-12-31):** "34A" (migration). Use references in findings wherever the continued availability of the original facts is guaranteed. Store independently generated values directly. Outcome: refines D65 and applies Stack 6.

  Links: area The stack · draws on stack.6 · amends standards-scale D65 · plans standards-scale S6, standards-scale S11 · summary Share durable facts without losing the exact result.

- **D72. Compress validation pages (Mark, 2026-12-31):** "35A" (migration). Default to 1,024 findings per compressed page with configurable byte limits. Outcome: refines D69 and applies Stack 8.

  Links: area The stack · draws on stack.8 · amends standards-scale D69 · plans standards-scale S6, standards-scale S11 · summary Bound the bytes needed to retrieve an explanation.

- **D73. Share unchanged parts of successive reports (Mark, 2026-12-31):** "36A" (migration). Choose page boundaries by content and store unchanged portions once. Keep every run independently identifiable. Outcome: refines D66 and applies D72.

  Links: area The stack · draws on standards-scale D72 · amends standards-scale D66 · plans standards-scale S6, standards-scale S11 · summary Reuse unchanged report data across edits.

- **D74. Limit each flat sequence separately (Mark, 2026-12-31):** "Go ahead" (migration 37A, following the 4,096 recommendation). Default to 4,096 operations in one flat SPARQL sequence. Make the limit configurable separately from nesting and recursive algebra depth. Verify the boundary and the first refusal on native and Wasm. Outcome: refines D59 and applies Stack 8.

  Links: area The stack · draws on stack.8 · amends standards-scale D59 · plans standards-scale S12, standards-scale L6 · summary Bound each flat sequence independently of recursive depth.

- **D75. Apply the Rust minimum to the active family (Mark, 2026-12-31):** "A. Include all 27 plus Soothsayer. Exclude RTC, vendor code and historical releases." (migration 38A). Include owned declarations, required source adaptations and checks. Leave active work intact. The family composition brief names the cohort. Outcome: refines D40.

  Links: area The stack · draws on standards-scale D40 · plans standards-scale S12 · summary Include the 27 family roots and Soothsayer in the Rust 1.99 qualification.

- **D76. Apply ShEx EXTRA to incoming links (Mark, 2026-12-31):** "39A" (migration). Use Rudof's rule for both directions of the named predicate. Only unmatched links with the same assertion mark may be left out. Count all matching links and keep the refusals of recursion through EXTRA. Outcome: refines S11 and applies D37 and D42.

  Links: area The stack · draws on standards-scale D37, standards-scale D42 · plans standards-scale S11, standards-scale S12 · summary Permit unmatched incoming links under EXTRA while counting every match.

- **D77. Move the entire cohort to the latest stable Rust (Mark, 2026-12-31):** “C. Move all 28 repositories to Rust 1.100 and repeat minimum-version qualification.” Then “or the latest one, if cool” and “might be a 1.100.1 or something” (migration 40C). [Rust 1.101.0](https://blog.rust-lang.org/2026/12/24/Rust-1.101.0/) is the stable release at this decision. Use 1.101 as the minimum for D75, including Inker’s experimental Python engine. Qualify all 28 at this minimum. This is a selection, not a permanent policy to advance the minimum at each release. Outcome: refines D40 and D75.

  Links: area The stack · amends standards-scale D40, standards-scale D75 · plans standards-scale S12 · summary Set the shared minimum to Rust 1.101 across the 28 owned repositories and repeat qualification.

- **D78. Keep resident authority checks in the application (Mark, 2026-12-31):** “Run the two portable checks in both packages and keep all four in the application. Test both configurations.” (migration 41A). Cleromancy’s divination-mere D8 owns the boundary: the portable package checks verdicts and snapshot fidelity, while only the application installs the signed guest and compares the two validators. Outcome: applies D75.

  Links: area The stack · draws on standards-scale D75 · plans standards-scale S12 · summary Check the portable cases in both Cleromancy targets and the resident cases in the application.

- **D79. Share the filesystem separately from the host (Mark, 2026-12-31):** “Share the real filesystem module alone. Keep the standalone seed/reopen commands and test the native storage tree in the application.” (migration 42A). Woodshed’s preservation-input-admission D2 owns the boundary: validate the relationship in a separate directory through the real file backend, not a second resident. Outcome: applies D75.

  Links: area The stack · draws on standards-scale D75 · plans standards-scale S12 · summary Keep Woodshed’s independent filesystem check separate from native admission.

- **D80. Check basic language ranges (Mark, 2027-01-01):** “Preserve the fork’s refusal of malformed ranges. Check the basic range grammar rather than demanding a full language tag, so valid partial ranges work.” (migration 43A). In either SHACL edition require strings and [RFC 4647 §2.1](https://www.rfc-editor.org/rfc/rfc4647.html#section-2.1) in sh:languageIn. Preserve the wildcard and partial ranges. Outcome: refines D42.

  Links: area The stack · draws on standards-scale D42 · plans standards-scale S12 · summary Refuse malformed ranges and accept valid partial ranges in SHACL language lists.

- **D81. Keep a detail for each failing list position (Mark, 2027-01-01):** “44A” (migration). Preserve upstream's per-member details for sh:memberShape, even if the same value fails at several positions. Keep the order and multiplicity in saved reports. This does not change the separate uniqueness constraint. Outcome: refines D68 and applies D42.

  Links: area The stack · draws on standards-scale D42 · amends standards-scale D68 · plans standards-scale S12 · summary Keep every failing list position in the original explanation.

- **D82. Make recursive explanations repeatable (Mark, 2027-01-01):** “45A” (migration). Use deterministic traversal where the order of visiting nodes can change a recursive explanation. Compare full and accelerated results, including nested detail, under repeated checks. Retest memory, cancellation and performance. Reopening still uses the saved report. Outcome: refines D68 and applies D10, D63 and Stack 8.

  Links: area The stack · draws on standards-scale D10, standards-scale D63 · amends standards-scale D68 · plans standards-scale S12 · summary Require repeatable recursive explanations on fresh validation.

- **D83. Use PATH only as a predicate (Mark, 2027-01-01):** “Time to proceed.” (migration, following the 47A recommendation). In both SHACL editions, check the original query before substituting a property path. Reverse the endpoints for incoming matches: `?value $PATH $this`, not `$this ^$PATH ?value`. Detect SERVICE independently of that check, even in a malformed template. Outcome: refines D42 and applies D56 and D57.

  Links: area The stack · draws on standards-scale D56, standards-scale D57 · amends standards-scale D42 · plans standards-scale S12 · summary Check PATH as the predicate of a triple pattern before substitution.

## Questions for Mark

Asked together, with the evidence above.

1. Which suites and data may be downloaded. Answered, 2026-12-23: the six suites and the first 250 MB of dblp
   ("Those three are fine").
2. Answered 2026-12-29, D12: keep mere-jsonld and the streaming reader.
3. Answered 2026-12-29, D2: a persistent, rebuildable disk index.
4. Answered 2026-12-29, D13: per-asserter DELETE with a separate personal hide.
5. Answered 2026-12-29, D7: one N-Triples term per bound cell on a versioned query page.
6. How the index stores statements. Answered, 2026-12-24: the packed rows of L3 stay (quad index D11).
7. Answered 2026-12-29, D8: kept-page queries and extension capture, with HTML identity profiles unchanged.
8. Answered 2026-12-29, D5: read P-384 keys and verify proofs, with signing unchanged.
9. Answered 2026-12-29, D6: download, verify and bundle all three Data Integrity security contexts.
10. Answered 2026-12-29, D9: RDFS 0.2.0 with the two RDF 1.2 additions, preserving earlier selections.
11. Answered 2026-12-29, D3: both `mere query` and Turnstone's saved queries.
12. Answered 2026-12-29, D10: offer both positive SHACL recursion interpretations.
13. Answered 2026-12-29, D4: both Turnstone's kept validations and `mere validate`.
14. Answered 2026-12-29, D11: four more calls and permutations per blank node.

The migration round is distinct from the earlier standards comparison.
D46 to D49 settle proposed fixes, decimal multiplication, explicit
conversion for `GROUP_CONCAT` and the grammar of `ASK`.
D50 to D53 settle solution identity, result comparison, correctness
outside Mere's feature set and the role of upstream canonicalization.
The selected base already includes the RocksDB prefix correction.
D54 to D57 settle planner ownership, error ranges, the scope of SERVICE
refusal in shapes and ownership of the SHACL edition switch.
D58 to D61 settle the streaming expansion port, flat query length,
calculated decimal spelling and active graph access in functions.
D62 to D65 settle missing arguments, validation work limits, the clock
and preserving the original report. D66 to D69 settle repeated checks,
input-only history, preservation of explanations and full storage.
D70 to D73 settle references to original facts, compressed pages and
sharing across edits. D74 sets the configurable flat sequence limit.
D75 names the family cohort. D76 settles the inverse ShEx constraint.
D77 selects Rust 1.101 for that cohort and D78 separates guest and
portable checks. D79 separates the filesystem check from native custody.
D80 selects basic language ranges for both SHACL editions.
D81 keeps every failing list position. D82 requires deterministic
recursive explanations. D83 settles the predicate restriction in
migration question 47. Questions 46, 48 and 49 concern local checks.
Joint qualification remains open.

## Progress

- 2026-12-22: baseline taken; SHACL 1.2 scored for the first time; plan written.
- 2026-12-23: S4 done: SPARQL Update over the index, applied to a session for one asserter.
- 2026-12-23: S5's crate `mere-jsonld` with expand, compact, flatten and fromRdf, in the engine and its harness.
- 2026-12-23: S1 and S2 done. The 24 failures of the baseline pass, the fork is pushed, and no engine row for RDF,
  SPARQL or JSON-LD has a failing test.
- 2026-12-23: S6 done: SHACL 1.2 Core from 113 to 162 of 162, SHACL 1.2 SPARQL from 80 to 98 of 98.
- 2026-12-23: S8's engine part done: 1,222 of 1,222 RDFa tests and 84 of 84 microdata tests.
- 2026-12-23: S3 done: typed answers, their writers, and the first part of L6 with them.
- 2026-12-23: JSON-LD in HTML scored at the engine for the first time: 50 of 50.
- 2026-12-23: L2, L3 and L4 built. 5 million statements load in 5.4 s where they took 17.6, on a laptop with two
  cores, and take 191 MB where they took 713.
- 2026-12-23: L1 and L5 done. Joins are planned from the index's own counts.
- 2026-12-23: S8's hosts done: Graphshell `bd6ea7d2`, Turnstone `e2a34a14`.
- 2026-12-23: L6 done: a cancelled sort of 10 million statements stops after 0.3 ms where it took 17.7 s, a query can
  have a limit on memory, and counts come from the index.
- 2026-12-23: L8 done: Graphshell's index follows the map from edit to edit, 0.1 ms where it took 1.9 s.
- 2026-12-24: L8 in Graphshell is `22cae30c` and `3228c544`. R1: the counts of 24 standards come from one script.
- 2026-12-24: S9 done but for P-384: what Dramatis signs verifies in Mere. W3C's page tests pass over Genet's tree.
- 2026-12-24: S5 done: framing passes all 90 of its tests for JSON-LD 1.1.
- 2026-12-24: S7 done: all 77 tests of RDF's semantics, 1.1 and 1.2.
- 2026-12-24: S10 done: a query can ask the servers that a person allows, and all 7 federated-query tests pass.
- 2026-12-24: the shapes of packs are checked by the syntax rules of SHACL 1.2.
- 2026-12-25: L9 done: 1 million statements are checked in 0.75 s where it took 14.3 s, with limits and a way to stop.
- 2026-12-25: S11 done: data is checked against ShEx schemas, and all 1,917 tests of ShEx's suite pass. R1 done.
- 2026-12-25: S12 done: 23 corrections of Oxigraph's authors are in the fork, and their newest tests pass over it.
- 2026-12-26: L10 done: filters that name a value or compare two are look-ups and joins, and take milliseconds where
  they took a minute or didn't end.
- 2026-12-26: L11 done: Turtle and TriG are read on all cores, dblp in 2.02 s instead of 2.77 s
  on a laptop with two of them.
- 2026-12-26: L12 done: RDF/XML is read on all cores too, dblp in 2.70 s instead of 7.56 s on a laptop with
  four of them.
- 2026-12-26: L16 done: contexts are processed once for all pages, and the JSON-LD of a page takes 0.2 ms instead of
  13 ms.
- 2026-12-26: S13, S14 and S15 done: 484 tests of SPARQL 1.0, 284 of SHACL's node expressions and 18 of what a server
  says about JSON-LD run for the first time, and all pass.
- 2026-12-26: L13 done: RDFS over dblp takes 1.9 s with its conclusions in the dataset instead of 73 s, and OWL 4.9 s
  instead of 68 s, with the same facts and proofs.
- 2026-12-26: L14 and L15 done: the canonical form of dblp takes 1.2 s instead of 8.1 s and a quarter of the memory, and
  all cores write a dataset. Both give the same texts as before.
- 2026-12-26: L17 done: JSON-LD is read on all cores too, dblp in 4.8 s instead of 8.1 s and with a quarter of the
  memory.
- 2026-12-28: S16 and L18 done. The published reader puts graphs where expansion calls for them,
  passes the fresh Mere gate, and loads the nine timed inputs in 18–27% less time.
- 2026-12-29: Mark answered "1A, 2C, 3C, 4A" in handoff order (questions 3, 11, 13 and 8).
  D2 to D5 record the decisions.
- 2026-12-29: D6 to D9 record the answers to questions 9, 5, 7 and 10.
- 2026-12-29: "9A, 10A, 11A, 12C" settle questions 12, 14, 2 and 4 (D10 to D13).
  These finish the decisions, not the implementation gates.
- 2026-12-29: [Engine checks](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-29-engine)
  cover the index, both ECDSA curves, offline contexts, SHACL recursion, canonicalization limits,
  the two RDFS versions and a reversible personal filter. The host gates are separate. A host sends
  each request after a grant. Sending local values needs a grant naming the variables.
- 2026-12-29: D14 and D15 settle the two implementation questions. A personal hide follows this
  person and graph across restarts on the same device. Triple-term types are available separately
  from ordinary quads.
- 2026-12-29: Graphshell `9960454b` and Turnstone `a79b5e4` carry the D3, D4, D7
  and D8 host changes. D16 to D20 settle the four remaining results questions and
  the shared reader dependency. The comparative checks are evidence for the design,
  not passes for the unimplemented cases.
- 2026-12-29: R1 [outcome checks](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-29-test-outcomes).
  The reporting change left all pass counts and denominators in place.
- 2026-12-29: D16 to D18 landed for S5, S6 and S7. See the
  [engine checks](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-29-generalized-output-rule-order-and-conclusions).
  The OWL proof results are separate from the pack row.
- 2026-12-29: "1A, 2A, 3A, 4A" (D21 to D24) reopen S7, R1 and L6.
  These are targets, not new measured results.
- 2026-12-30: "5A, 6A, 7A, 8A" (D25 to D28) settle the reader, imports,
  roadmap presentation and incremental cells. The existing scores still apply.
- 2026-12-30: "9A, 10A, 11A, 12A" (D29 to D32) settle the source graphs, version conflicts, confirmed cells and peer continuations.
- 2026-12-30: S7, R1 and L6 extended. The OWL reader and profile checks,
  source graphs, conflict choices and bounded proofs are in `engine/src/owl/`.
  The site reads the separate measurements. The fork and `query/cells.rs`
  support interruptible results and confirmed text. Graphshell's CLI plan
  covers the negotiated peer reader. See the
  [checks](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-30-owl-profile-recognition-and-bounded-semantic-checks).
- 2026-12-30: D21 to D32 landed. The live roadmap links all six OWL
  measurements to Mere. The Turnstone web reader and the Graphshell host
  exchanged complete oversized rows through an invitation. See the
  [publication checks](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-30-peer-delivery-and-the-published-roadmap).
- 2026-12-30: S12 reopened. D33 to D37 set the qualification criteria.
  The [comparison and upstream review](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-30-oxigraph-comparison-and-upstream-review)
  distinguish the raw failures from the remaining evidence needed.
- 2026-12-30: D38 to D41 select the two upstream bases, shared compiler
  floor and joint cutover. The published sources are unchanged. See the
  [base and consumer checks](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-30-joint-migration-bases).
- 2026-12-30: D42 to D45 settle patch retirement, direct dependencies,
  binding and serialization. The [selected engine](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-30-selected-oxigraph-engine)
  was tested independently of the pending consumer integration.
- 2026-12-30: D46 to D49. The [local fork comparison](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-30-oxigraph-proposal-checks)
  covers the six proposals, strict text inputs and ASK. Joint qualification
  and the consumer switch remain open.
- 2026-12-30: Pandect's `authoring::Statements` checks exact statements,
  graph membership and session admission before a journaled apply or storage
  transaction. Canvas hosts can use `authoring::checked_edits` before their
  own publication. Four owner tests cover refusal without partial writes,
  stale and reopened sessions, undo, redo, and independent graph grants.
  Component execution is checked in Graphshell.
- 2026-12-30: D50 to D53. The [migration controls](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-30-solution-identity-and-migration-controls)
  cover N3, canonical output and the next compatibility questions. The
  evaluator and whole-result checker changes still need implementation.
- 2026-12-30: D54 to D57 recorded. The [reader and query probes](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-30-reader-and-query-probes)
  compare the held and selected implementations. Joint implementation
  and qualification remain open.
- 2026-12-30: D58 to D61 recorded. The [callback controls](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-30-shape-function-callback-controls)
  distinguish optional arguments, ordinary errors and execution-dependent
  results. These are probes, not integrated validation results.
- 2026-12-30: D62 to D65 recorded. Compared the kept report path with
  [measured CLI output](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-30-kept-validation-history).
  Callback, validation and history changes remain open.
- 2026-12-30: D66 to D69 recorded. Compared compressed findings, copied
  explanations, exact references and verified recomputation in the
  [storage probes](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-30-validation-storage-comparison).
  Production history changes and qualification remain open.
- 2026-12-31: D70 to D73 recorded following the
  [storage comparison](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-30-validation-storage-comparison).
  The storage choices are targets, not a change to the published format.
- 2026-12-31: S12 local candidate. Solution identity and comparison,
  streaming expansion, written versus computed decimals and the evaluator
  side of contextual functions passed [fork checks](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-31-solution-scope-reader-and-function-context).
  Consumer integration and joint qualification remain open. Pins held.
- 2026-12-31: S12 local candidate. RDF/XML ID state, reader coordinates
  and flat query execution passed [targeted checks](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-31-reader-positions-and-recursive-algebra).
  D55 and D59 remain in progress. The supplier branches and consumer pins
  remain unchanged upstream.
- 2026-12-31: S12 local candidate. Rudof on Oxigraph 0.6 passed
  [initial query and shape checks](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-31-query-binding-and-service-scope).
  The indexed Mere adapter, prior-patch comparisons, SHACL editions and
  the combined gates remain open. Published suppliers and consumer pins held.
- 2026-12-31: S12 local candidate. The evaluator passed
  [read-error and cancellation controls](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-31-errors-in-skipped-rows).
  Timed cancellation on the Mere index remains open. The wider Rudof
  build stopped in its generator. Consumer pins held.
- 2026-12-31: D74 records the choice of 4,096 operations as the default
  for one flat sequence. The nesting and algebra-depth settings stay separate.
- 2026-12-31: The two local candidates passed the
  [flat sequence and library checks](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-31-flat-sequences-and-the-rudof-library).
  This clears the generator build failure. Joint consumer checks remain open.
- 2026-12-31: S12 local supplier checks. Both
  [SHACL editions](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-31-shacl-editions-and-query-scope)
  passed their manifests. D56 and D57 still need Mere document preparation
  and indexed checks. Published pins held.
- 2026-12-31: S12 local Rudof candidate.
  [Recursion and value loops](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-31-recursion-and-value-loops)
  passed the supplier checks. The Mere index, timed cancellation and
  full paired qualification are outstanding.
- 2026-12-31: S12 local Rudof candidate. The
  [shared validation run](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-31-shared-validation-run)
  passed the supplier controls. D63 and D64 remain open in the indexed
  caller and the asserted versus inferred comparison.
- 2026-12-31: S12 local candidates. The supplier
  [external function and query guards](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-31-local-query-guards)
  passed in Rudof. Mere still needs to use them before preparation and
  in its indexed query adapter.
- 2026-12-31: S12 local Oxigraph candidate. The
  [long token and large binding checks](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-31-long-tokens-and-large-bindings)
  passed. Recheck L6 with the migrated planner, memory limits and index.
- 2026-12-31: S12 local Oxigraph candidate. Checked
  [operator limits and value lookups](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-31-operator-limits-and-value-lookups)
  on native and Wasm. The timed L6 data and the full comparison of
  equality plans remain open.
- 2026-12-31: S12 local suppliers. Checked
  [exact counts against scans](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-31-exact-counts-against-scans)
  and rechecked Rudof. Mere's index must still supply statistics and
  exact counts to 0.6. Neither supplier has switched for consumers.
- 2026-12-31: S12 local integration. Checked
  [rule identity, SERVICE and source coordinates](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-31-rule-identity-service-and-source-coordinates).
  Indexed reads now distinguish planning estimates from exact counts.
  The full value-lookup and family gates remain open.
- 2026-12-31: S12 [engine W3C and Rudof value comparisons](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-31-engine-w3c-and-rudof-value-comparisons).
  CSV order restored in the candidate. Work continues on the indexed
  validation adapters and both languages' regression suites.
- 2026-12-31: S12 [indexed validation and matcher comparison](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-31-indexed-validation-and-matcher-comparison).
  Both SHACL editions checked through the indexed store. The retained
  ShEx cases now exercise the selected base. Full qualification remains
  open.
- 2026-12-31: S12 [indexed reports and list termination](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-31-indexed-reports-and-list-termination).
  Restored the data targets, nested findings and list checks. Both
  SHACL editions passed locally. ShEx still prevents the combined
  library build. D41 publication remains pending.
- 2026-12-31: S12 [ShEx recursion and triple terms](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-31-shex-recursion-and-triple-terms).
  Retained the parser and validator controls alongside the selected
  RDF 1.2 implementation. A generated case exposed a recursion error.
  All Mere manifest rows passed. The separate value comparison and
  the supplier's relative ShExJ checks require another run.
- 2026-12-31: S12 [ShEx document addresses](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-31-shex-document-addresses).
  The selected and held ShEx fixtures passed in both validation
  syntaxes. Mere rejected all forbidden structures. The value
  comparison also passed. Joint qualification remains open.
- 2026-12-31: S12 [Value probes and named graphs](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-31-value-probes-and-named-graphs).
  Batched index lookups survived filter movement. A named graph
  estimate restored the plan for the supplied graph fixture. The
  comparison of generated values on additional data remains open.
- 2026-12-31: S12 [Optimizer controls and scorecard](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-31-optimizer-controls-and-scorecard).
  Preserved repeated IDs across joins. The 37 raw optimizer
  discrepancies were all column order, with IDs in the fork ledger.
  The local 28-specification scorecard and five further observations
  held. Large inputs, downstream checks and fresh resolution remain.
- 2026-12-31: S12 [Projection scope and replay slots](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-31-projection-scope-and-replay-slots).
  A local control reproduced the subquery failure without SERVICE.
  Restored its projection boundary and the reference reader's
  anonymous bindings. Full retesting remains open.
- 2026-12-31: S12 [JSON-LD migration timings](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-31-json-ld-migration-timings).
  Measured all nine load inputs on Y-PC. The generated comparison
  and the final supplier resolution still need full runs.
- 2026-12-31: S12 [Inverse ShEx constraints](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-31-inverse-shex-constraints).
  The Pandect reopen and update tests passed with owned terms. A
  generated comparison exposed different treatment of an incoming
  triple by the quick check and the new supplier.
- 2026-12-31: S12 [Subquery recheck and inverse control](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-31-subquery-recheck-and-inverse-control).
  Both query modes and the scorecard held. The raw optimizer
  discrepancies matched the ledger and the release comparison.
  The deterministic inverse example reproduces the workspace failure.
  Neither supplier has been published.
- 2026-12-31: S12 [Inverse EXTRA agreement](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-31-inverse-extra-agreement).
  D76 is applied to the quick check and independent definition.
  The workspace and scorecard passed locally. Joint qualification
  with consumers remains open.
- 2026-12-31: S12 [Family minimum declarations](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-31-family-minimum-declarations).
  The owned declarations now cover the family and the independent roots.
  Supplier and consumer builds and the fresh-resolution gates remain open.
- 2026-12-31: S12 [Original validation reports](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-31-original-validation-reports).
  D64 to D73 have focused local coverage, including native readback.
  Wider consumer and supplier qualification remains open.
- 2026-12-31: S12 [Cross checks on the paired libraries](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-31-cross-checks-on-the-paired-libraries).
  L17 comparisons and direct integration checks passed locally after
  corrections. The wider gates and the published-source repeats remain open.
- 2026-12-31: S12 [Paired validation and comparison reruns](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-31-paired-validation-and-comparison-reruns).
  The current reader sweep and Turnstone native library rerun passed.
  The raw optimizer IDs match the separate audit. The large-data,
  family and fresh-resolution checks remain open.
- 2026-12-31: S12 [Minimum compiler and loader rerun](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-31-minimum-compiler-and-loader-rerun).
  The local Mere minimum-compiler and scorecard checks held.
  The browser build and the host grant controls passed. The Y-PC
  loader rerun matched the counts. Family qualification remains open.
- 2026-12-31: S12 [Join and solution controls](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-31-join-and-solution-controls).
  The four-engine controls compared skew, exact counting, equivalent
  numbers and computed joins. The scope control reproduced upstream's
  cross-row sharing and verified the correction.
- 2026-12-31: S12 [Superseded compiler checks](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-31-superseded-compiler-checks).
  The RustPython dependency and Cleromancy test boundary exposed
  two choices. D77 and D78 settle them. Repeat the gates at 1.101.
- 2026-12-31: S12 [Family minimum and authority tests](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-31-family-minimum-and-authority-tests).
  D77 declarations cover all 491 owned packages. D78 passed both
  configurations at the new minimum. Supplier and remaining consumer
  qualification continues before the publication and fresh-source checks.
- 2026-12-31: S12 [Additional regression controls](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2026-12-31-additional-regression-controls).
  D79 separates Woodshed’s filesystem check. Added Rudof controls
  for report fidelity and shared allocations. Repeat both gates.
- 2027-01-01: S12 [Retained checks](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2027-01-01-retained-checks).
  Restored Rudof report sharing and tested the native and Wasm query
  boundaries. The held SHACL comparison exposed further differences.
  D80 settles the language grammar. Supplier qualification remains open.
- 2027-01-01: S12 [Paired minimum](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2027-01-01-paired-minimum).
  Woodshed's two configurations and Inker's Python engine passed.
  Mere's workspace passed. Repeat the W3C check on a stable pair.
- 2027-01-01: S12 [Shape and query controls](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2027-01-01-shape-and-query-controls).
  The raw manifests passed with the rule and reifier repairs.
  Running the retained queries through the new function interface
  separated missing behavior from calls the old helper did not register.
- 2027-01-01: S12 [Report detail and comparison](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2027-01-01-report-detail-and-comparison).
  The minimum compiler reproduced the W3C scorecard and the optimizer
  audit. Both Rudof feature configurations passed the query repairs.
  Retaining nested messages exposed a recursive discrepancy in Mere.
  The saved-report path and repeat checks remain open.
- 2027-01-01: S12 [Completed reader and family runs](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2027-01-01-completed-reader-and-family-runs).
  D81 and D82 settle list details and recursive explanations. The
  reader comparison held. Two independent build roots need retesting.
- 2027-01-01: S12 [Recursive traversal](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2027-01-01-recursive-traversal).
  The overlapping-target example held in both recursion modes. The
  graphics demo built on its supported platform. Genet remains open.
- 2027-01-01: S12 [Comparison without exclusions](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2027-01-01-comparison-without-exclusions).
  Full and accelerated findings matched without the circular exceptions.
  More retained cases exposed class and rule differences. The targeted
  tests passed after repairs. The joint run remains open.
- 2027-01-01: S12 [Saved detail and pre-binding](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2027-01-01-saved-detail-and-pre-binding).
  Reopened reports retained three identical failures and their tagged
  messages. The host preserved asserted findings. The held SPARQL
  comparison found two more missing restrictions. Continue joint tests.
- 2027-01-01: S12 [Nested checks and traversal cost](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2027-01-01-nested-checks-and-traversal-cost).
  The native report and ten guest builds passed. Two feature runs
  reject an upstream path example before its service check. The
  local pair is still under test.
- 2027-01-01: S12 [Rust 1.101 paired gate](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2027-01-01-rust-1101-paired-gate).
  The 28 counts and five supplementary rows held. Native, browser
  and standalone checks passed in Mere. Two keyboard cases on
  refreshed Turnstone main failed. Supplier publication is still open.
- 2027-01-01: S12 [Guest sources and large results](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2027-01-01-guest-sources-and-large-results).
  Found and corrected an uninterruptible copy. The 10-million-quad
  run met the query checks. Two authority guests now ran with the
  local pair. Other publication gates remain open.
- 2027-01-01: S12 [Checks after the transfer fix](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2027-01-01-checks-after-the-transfer-fix).
  Local Mere and affected consumer builds passed with the current
  Eidetic API. Genet, the Rudof query restriction and Turnstone's
  three keyboard tests still stand between the pair and publication.
- 2027-01-01: S12 [Predicate checks in both SHACL editions](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2027-01-01-predicate-checks-in-both-shacl-editions).
  Rudof now checks the predicate position of PATH before substitution.
  Mere tested incoming matches and the refusal of a service in a malformed
  query. The local pair and consumers remain under qualification.
- 2027-01-01: S12 [Local checks after correcting PATH](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2027-01-01-local-checks-after-correcting-path).
  The local pair held the scorecard and the rule and pack identities.
  Turnstone's full keyboard suite passed. Genet reached the Unix
  display adapter with the installed GStreamer runtime.
- 2027-01-01: S12 [Family minimum and fork comparison](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2027-01-01-family-minimum-and-fork-comparison).
  Genet now imports the native display type for each Unix GL backend.
  Each family build root has passed at the new minimum. The Rudof
  comparison recovered the Windows manifest and stack protections
  and removed duplicate versions from Mere. Repeat the affected
  checks before integration and the full checks on fresh resolution.
- 2027-01-01: S12 [Repeat local gates with the shared dependencies](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2027-01-01-repeat-local-gates-with-the-shared-dependencies).
  Both SHACL editions and the engine still agree after the dependency
  changes. The signed application guests used the new RDF crates.
  The raw ShEx reader and the independent expansion comparison retain
  the differences described in the receipts.
- 2027-01-01: S12 [Consumer and load checks for the local pair](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2027-01-01-consumer-and-load-checks-for-the-local-pair).
  The family now includes Woodshed's independent export guest.
  All the original JSON-LD load counts held. See the [measurements](../technical_architecture/2026-11-09_indexed_dataset_brief.md#2027-01-01-the-oxigraph-06-development-reader-s12-and-l18).
  The load and query stop checks held at ten million inputs.
- 2027-01-01: [Mere against the published suppliers](../../archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md#2027-01-01-mere-against-the-published-suppliers).
  S12 retained the 28 primary W3C counts. All 171 plan comparisons
  are explained. L6 passed on all 18 long queries. The S16 and L17
  sweeps matched their controls and the L18 load comparison repeated
  with the published resolution. These checks apply to the recorded
  resolution; see the joint migration for remaining consumer checks.
