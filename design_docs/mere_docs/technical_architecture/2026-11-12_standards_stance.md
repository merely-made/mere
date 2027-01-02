# Linked-data standards: the engine's stance per standard

**Status:** ruled, 2026-11-12, engine split D142 (Mark: "Accept with those four changes (Recommended)"); the SHACL, ShEx, credential and pack-rule rows refined by D143 the same day. Standards-scale D16 to D18 and D21 to D83 (through 2027-01-01) refine the targets below.
**Migration (2027-01-01):** [S12](../implementation_strategy/2026-12-22_standards_scale_plan.md#joint-rudof-and-oxigraph-migration-d38-to-d41)
uses Rudof 81cd57eff and the Oxigraph 0.6 development line, tested together at 7c342cdc.
D42 to D45 retain only verified differences, use direct Git dependencies,
bind SHACL queries over Mere's index and preserve rule text in Mere.
D46 to D49 admit independently verified upstream proposals, truncate
decimal products toward zero at 18 fractional digits, retain explicit
conversion for GROUP_CONCAT and accept ASK solution modifiers in both
editions. D50 to D53 separate solution identity from bindings, require
whole-result comparison, retain demonstrated fork corrections and use
upstream canonicalization as a check on Mere's own implementation.
D54 to D57 extend one upstream planner, expose structured syntax ranges,
reject SERVICE throughout a shapes document before validation and keep
SHACL edition selection in Rudof. D58 to D61 carry the streaming JSON-LD
expansion, bound nesting independently of flat query length, retain
calculated decimal spelling and support active-graph callbacks.
D62 to D65 distinguish missing arguments from RDF terms, expose validation
limits and incomplete outcomes, share one time throughout a validation and
keep original reports with their inputs and execution settings.
D66 to D69 distinguish explicit runs from viewing, identify older inputs
without a report, preserve original explanations under existing custody
and allow a completed but unsaved report to be saved again without rerunning.
D70 to D73 keep the original rule and references to durable facts,
store other values directly and share unchanged compressed pages across
runs. The default is 1,024 findings with configurable byte limits.
D74 sets the configurable limit on one flat SPARQL sequence to 4,096
operations by default. Nesting and recursive depth remain independent.
D75 and D77 apply the Rust 1.101 minimum to the active family named in the
[composition brief](../../2026-08-12_family_composition_thesis_brief.md).
D76 applies ShEx `EXTRA` to unmatched links in both directions without
relaxing the count of matches or permitting recursion through `EXTRA`.
D78 keeps resident-dependent comparisons in the application while
both Cleromancy packages exercise the portable verdicts and snapshots.
D79 keeps the Woodshed filesystem check separate from the resident.
D80 requires basic language ranges. D81 preserves a detail per failing
list position. D82 makes recursive explanations repeatable.
D83 checks the predicate-only use of `$PATH` before substitution.
The current ledger still measures the published builds.

**Checkpoint application (2026-12-13):** [D16](../implementation_strategy/2026-12-12_document_checkpoints_plan.md)
uses canonical CBOR internally for an attributed RDF dataset. This does not
adopt CBOR-LD or replace RDF canonicalization for proofs. Preserve RDF 1.2
terms and named graphs under the [dataset comparison rule](https://www.w3.org/TR/rdf12-concepts/).
Use [TriG](https://www.w3.org/TR/rdf12-trig/) or [N-Quads](https://www.w3.org/TR/rdf12-n-quads/)
where the selected writer and reader preserve the dataset. A graph-only
syntax is not a full export of a scoped dataset. Verify the graph inventory
separately where a quad stream cannot express empty graphs.

The draft and its round are in `Code/testing/engine-split/standards_stance_draft.md`. Each row takes
one of four stances:

- **engine:** the `mere` crate implements it as a stage.
- **pack:** a vocabulary or rule set loaded through P6's pack loader.
- **host:** server or protocol work, outside the engine.
- **out:** not supported. The row records that this was decided, not left as a gap.

The engine's charter frames every row: dereference, parse, model, interpret, present through a host,
serve nothing. So consuming a protocol is acquisition, and serving one is a host's job. Security
work uses maintained libraries and published standards only, with no cryptographic code of our own.
Every "engine" row becomes a ledger row when its stage lands. Under D141 (F3), P5 creates only
stages that already have code, so these stances shape P6 onward and the format entry points, not
P5's seam.

| Area | Standard | Stance | Phase | Reason |
|---|---|---|---|---|
| Model | RDF 1.1 Concepts, XSD datatypes, IRIs | engine | P5 | The model itself. |
| Model | RDF 1.2 (triple terms) | engine | as Oxigraph ships it | Follows upstream; no fork (D141). |
| Syntax | Turtle, TriG, N-Triples, N-Quads | engine | P5 | Oxigraph's parsers; the ledger scores them. D35 calls for character and byte positions. |
| Syntax | JSON-LD 1.1 (toRdf, fromRdf, expand, compact) | engine | P5 | Ledger rows exist. D16 adds separate opt-in generalized output for blank predicates; ordinary RDF is unchanged. |
| Syntax | JSON-LD 1.1 Framing | engine | P6 | It is how a host asks for a shaped tree ("present through a host"). |
| Syntax | RDF/XML | engine, parse only | P5 | Much legacy data is RDF/XML; serializing it gains nothing. |
| Syntax | OWL 2 Functional Syntax and structural reading of RDF | engine | standards-scale S7 | D25, D26, D29 and D30: one graph per source, explicit import conflict choices, first-party reading, Horned OWL for comparison. Pause for missing imports. The host supplies documents and owns grants. |
| Syntax | RDFa 1.1, HTML microdata, embedded JSON-LD | engine (acquire, extract) | P6 | Much linked data lives in pages. The host supplies the parse tree and the engine extracts from it. |
| Syntax | Notation3 | out | — | N3 is a rule language, and pack rules are the one rule mechanism. |
| Syntax | CBOR-LD, HDT | out | — | No consumer. The data-formats rule covers binary inside the stack. |
| Query | SPARQL 1.1 Query and result formats | engine | P5 | Ledger rows exist. Standards-scale L6: D24, D28, D31 and D32 cover interruptible large results, confirmed incremental cells and negotiated peer continuations. |
| Query | SPARQL 1.2 | engine | as spareval ships it | Follows upstream. [Standards-scale S12](../implementation_strategy/2026-12-22_standards_scale_plan.md#s12-what-oxigraphs-authors-have-corrected-since) covers upstream review and plan comparisons. Duration scaling (D34) is an extension. |
| Query | SPARQL 1.1 Update | engine | P6 | The edit path for a person's graph. Needs an asserter for INSERT DATA (D65). D33 requires a missing source to fail or leave both graphs unchanged with `SILENT`. |
| Query | Federated Query (SERVICE) | engine (acquire), per-endpoint grant | P6 | A federated query sends bindings from a person's graph to the endpoint, so each remote endpoint needs its own grant, refused by default. A host fetch policy is not enough. |
| Query | SPARQL Protocol and Graph Store Protocol, client side | engine (acquire), per-endpoint grant | P6 | Reading a remote store is dereferencing. The same per-endpoint grant applies, refused by default. |
| Query | SPARQL Protocol, Graph Store Protocol and Service Description, server side | host | — | The engine serves nothing. |
| Query | Entailment regimes | out as such | — | The derived layer materializes RDFS and OWL RL, so queries see entailments without a regime machine. |
| Reasoning | RDFS | engine | P6 | — |
| Reasoning | OWL 2 RL | engine | P6 | Rule-based in the derived layer. D18: `owl2rl::conclusions::check` returns supported conclusions separately from the unchanged RL rules. |
| Validation | OWL 2 EL, QL and RL profile identification | engine | standards-scale S7 | D21 and D22: report structural violations and distinguish fixture labels from specification judgments. |
| Reasoning | Bounded OWL 2 Direct and RDF-Based Semantics checks | engine | standards-scale S7 | D23: compare both interpretations where applicable for the nine observations outside the RL harness. |
| Reasoning | Full OWL 2 EL, QL and DL reasoners | out | — | Identifying a profile does not require its reasoner. |
| Reasoning | RIF, SWRL | out | — | Pack rules are the one rule mechanism. |
| Validation | SHACL Core | engine | P6 | rudof's `shacl` in a crate beside `mere`, on a carried patch (D143). Rows: SHACL 1.2 core and sparql, SHACL 1.0 as a second row. |
| Validation | SHACL-SPARQL (constraints) | engine | P6 | Cheap, since SPARQL is present, and real shapes use it. |
| Validation | SHACL Advanced Features, SPARQL rules (`sh:SPARQLRule`), SHACL 1.2 inference rules | engine, shared evaluator | P6 | Pack rules are SPARQL 1.2 RL (lessons D26, a draft; D143). D17: `rules::shacl::compile` uses RL where equivalent and schedules the rest in the same evaluator. Rows: `sparql12-rl` and `shacl12-inference-rules`. |
| Validation | SHACL Advanced Features, functions and triple rules | out unless they lower into pack rules as cheaply | — | Overlaps pack rules. |
| Validation | ShEx | engine | P6 | rudof brings the readers, the compiler and an engine (D143). The way to them turned out small: `mere-shex` is a crate beside `mere-shacl`, and what both share is in `mere-shapes`. Rows: `shex` (2026-12-25, standards and scale plan S11). |
| Proofs | RDF Dataset Canonicalization (RDFC-1.0) | engine | P6 | — |
| Proofs | VC Data Model 2.0, Data Integrity (eddsa-rdfc-2022, ecdsa-rdfc-2019), JCS | engine, verify only | P6 | A thin verifier of our own following the spec's algorithms over maintained crypto, with no crypto math of ours (D143). Issuing belongs to custody. |
| Proofs | VC secured with JOSE or COSE (VC-JOSE-COSE), SD-JWT | engine, verify only, later lanes | after P6's close | Under D143's thin-verifier ruling, over maintained JOSE and COSE crates, each behind its rows. |
| Identity | WebID, DID Core, DID resolution (did:key, did:web) | engine | P6 | Already in P6, against custody. |
| Identity | did:webvh | engine (resolve and verify), gated by lessons D19 | P6, once `didwebvh-rs` reaches 1.0 or a second maintainer | ADOPT as an anchor beside did:plc (lessons D5). Our resolver refuses rollbacks, and witnesses and watchers are optional and raise the trust grade (D17). Minting, portable on save, is custody's (D18). |
| Access | Content negotiation and Link headers | engine (acquire) | P5 | Dereferencing needs an Accept policy and Link-header discovery. |
| Access | LDP, Solid Protocol, Solid-OIDC, WAC, ACP | host (server side); engine acquire reads pods | — | Hosts serve pods, and the engine reads them like any dereference. The access-control vocabularies are packs. |
| Access | Linked Data Notifications, ActivityPub | host | — | Delivery protocols. ActivityStreams is a pack. |
| Access | Linked Data Fragments (TPF) | out | — | No consumer. |
| Vocabulary | RDF, RDFS, OWL, XSD terms | engine, built in | P5/P6 | The engine's own vocabulary. |
| Vocabulary | SKOS, PROV-O, DCAT, Dublin Core Terms, schema.org, FOAF, ActivityStreams 2, ODRL, ORG, OWL-Time, SOSA/SSN, VoID, Web Annotation, GeoSPARQL terms | pack | P6 onward | Each lands when a consumer loads it. |
| Vocabulary | GeoSPARQL query functions | out until a consumer | — | A query-function extension with no consumer. |
| Mapping | R2RML, RML, CSV on the Web | out | — | Import tooling, not engine stages. |
