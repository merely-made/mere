# Engine split plan: Mere as the semantic-web engine, Graphshell as the host, Inker and Conatus as suppliers

**Status:** 2026-12-22. D1 to D277 are ruled. P1 (Inker) and P2 (Seiche) are done: `merely-made/inker`
holds eleven crates and `merely-made/seiche` the seven spatial crates, each taken as a `branch = "main"`
git dependency. **P3 (Graphshell: the host) is done, 2026-11-12:** the toolkit and the `mere-resident`
assembly are Graphshell's `host/`, the reference app is Turnstone's `ports/graphshell`, and Mere's workspace
held five crates at P3 (`mere-kernel`, `catchment`, `pandect`, `mere-facts` and, from P5 L2, `mere`; `mere-rdf` retired at P5 L5; `mere-rdfc` made six at P6, `54ccc5a99`) that name nothing from
graphshell.git; its done-conditions are checked one by one under P3 ("Done-conditions, 2026-11-12"), with
the evidence in `Code/testing/engine-split/slice6_p3_doneconditions.md` and the U6 reports beside it.
P0's crate lines are closed (D179): every crate has its line in `Code/testing/engine-split/p0_lines/report.md`, the one open squish ruled, the `block-host` and `authority-host` fold into `app-host` ruled (D52, D115) and unbuilt. **P4 (Pandect on the authority boundary) is done,
2026-11-12:** its four done-conditions are checked under P4 ("Done-conditions, 2026-11-12"). **P5 (the engine crate) is done, 2026-11-12:** L2 (the `mere`
crate, additive) and L3 (the model seam: the assertion model and `ResourceGraph` in `mere`, the kernel
composed over it) and L4 (format entry points that take a base IRI and return a dataset; the ledger's `engine`
layer) and L5 (the dataset and the formats without `query`; Graphshell repointed to `mere`; the `mere-rdf` shim
deleted), L6a (the headless inspector) and L6b (content negotiation and Link headers, D142's P5 row) landed
2026-11-12, and its four done-conditions are checked under P5 ("Done-conditions, 2026-11-12"). **P6 is done, 2026-12-22:** its four done-conditions, read as D143 reads them, are checked under P6 ("Done-conditions, 2026-12-22"). D142's other standards stay open there and do not hold it. The rule evaluator is our own (D277) and is held to the library's speed by the [rule evaluator plan](2026-12-22_rule_evaluator_plan.md). **P7 is closed (2026-11-30).** Turnstone `841b160e` verified a real browsing trail in a fresh store. Graphshell loaded its workspace pack through Mere and reopened an independently authored arrangement with all 41 RDF quads intact. The P7 acceptance record below covers both paths. **P8 is closed (2026-11-29):** current consumer manifests, dated contract rulings, three probes, envelope/schema/vectors and the D146 kernel move meet the done-condition; see P8 below. Turnstone now selects historical revisions for kept-source findings. Selecting a historical revision for an entire workspace scene remains open. Of the consolidations C, `wavicle` folded into Woodshed on 2026-11-18 (Progress), and its old repository is no longer on GitHub, so C has nothing left to do. A shared milestone across Turnstone, Mere and Graphshell (a page's claims to a SHACL finding, D184 to D186) is written under P8, with acceptance lines added to P6, P7 and P8 on 2026-11-19; the Mere reader and kept-source journal path are implemented. Both native passes are verified. The direct call reopened offline at cursor 1. The local Graphshell projection validated a selected shapes pack and refused stale evidence after an independent edit. Its native tests cover offline reopening at the live head and at a selected historical cursor. Open forks are in Open questions.

**For:** making Mere what its name and design record describe, the engine for a person's
linked-data graph, in the posture Genet takes toward the web platform: dereference, parse,
model, interpret, present through a host, serve nothing. Everything about how a person holds,
arranges and moves through that graph leaves for the host. Mark, 2026-11-07: "me personally,
i think splitting is ok. pandect was becoming another grab bag like djinn anyway. we should
keep an eye out for crates that have drifted from a clear intention, too.
redefining/refactoring them is possible, but i agree that planning now beats not having a
plan later." The end state was converged with two independent layouts the same day; where
they disagreed, the forks went to Mark (Decisions).

**Not here:** the vocabulary-pack model (the [linked-data platform lessons brief](../research/2026-11-06_linked_data_platform_lessons_brief.md),
D1 to D32, and the declared-lens plan it owes); the family dependency cycles
([cycle breaks plan](2026-11-06_cycle_breaks_plan.md), whose D8 and D9 this plan refines);
the resident's own split (resident split plan (`graphshell/design_docs/graphshell_docs/implementation_strategy/2026-11-05_resident_split_plan.md`)); domain
adoption and the domain contract ([adoption plan](2026-11-05_domain_adoption_plan.md),
[contract](../technical_architecture/2026-11-06_domain_contract.md)); Djinn's slimming
(Armillary); the stance rewrite, which becomes the engine's charter and is written when the
engine crate exists.

Receipts go to `archive_docs/receipts/2026-11-07_engine_split_plan_receipts.md` (DOC_POLICY §8).

## Constraints

- **Cycle-breaks rules bind every move.** Family rows use the canonical URL with
  `branch = "main"`; cut first, not lockstep; moved code keeps its tests; no manifest churn
  outside a phase; docs move with the owner of the subject; dev-only edges count as cycles
  (cycle-breaks D6).
- **Layering, bottom up:** Eidetic (Stickleback, Muniment, the domain interface, the pack
  header), then Mere (engine, reservoir service, Pandect's graph-domain lifecycle), then
  Conatus and Inker (suppliers beside Mere; Inker depends on Genet and may depend on Mere's
  dataset surface, never on the host), then Graphshell (host contract and hosting), then the
  applications. Nothing lower names anything higher. The source homes map's layout test
  applies: Turnstone and Knot resolve one source per shared package, and the count of
  repositories repinned for a change to reach Turnstone is recorded per phase.
- **Repository count is a cost** (D2). This plan adds Inker and Seiche and reuses the revived
  Graphshell. D7 meant to pay for them with three folds, but only wavicle still folds: D32
  keeps errand and iconography D1 keeps emblem. So the family nets 26 repositories from 25.
- **One intention per crate, and one crate per intention** (D1, D10). Each crate touched
  states what still fits its original job; the rest gets an explicit disposition: merge into
  the neighbour whose job it serves, move, split at an adapter, or retire. Merging is the
  default where a crate's job is one module of a neighbour's and the merge frees a name. A
  crate that has started making decisions that belong to another owner is split, not
  relocated. A distinct purpose that needs a name takes a freed family name before a new
  word is spent.
- **Ownership and cutover are planned together.** Each split records who accepts the write,
  what survives reopen, who consumes the contract, and which package or wire identities carry
  existing users across. Moved packages keep their names during cutover; a workspace crate
  that leaves Mere may drop the `mere-` prefix (source homes map, identity preservation). The
  new `mere` package surface is the one deliberate break.
- **Measure before the join moves.** The 2026-06-18 benchmark's lesson stands: hold the
  dataset once per revision, hand the host an indexed projection, and measure load, mutation,
  projection refresh and frame cost separately. UUIDv5 is a durable binding, never a
  per-frame join. An interned arena is a candidate if the baseline misses budget, not a
  commitment.
- **Standards follow the suites.** Engine capabilities ship behind a conformance ledger row:
  spec revision or pack version, supported profile, fixture suite, result. No capability is
  claimed without its row.

## The end state

| Home | Holds | Intention |
|---|---|---|
| `merely-made/mere` | the `mere` engine crate; the reservoir service; `pandect` as the graph-domain revision lifecycle | dereference, parse, model, interpret; the person's profile of it |
| `merely-made/graphshell` | the host layer as a library (D23): the contract root below (cycle-breaks D9's leaves plus tinct) and the hosting above (workspace kernel, Cambium family, projections, chrome, resident assembly); no application | how a person holds, arranges and moves through graphs |
| `merely-made/turnstone` | the reference host duties (D23): the Graphshell reference application, its loopback acceptance view and the MCP server, beside Pelt | the product that exercises the host layer end to end |
| `merely-made/inker` | engine selection, readers, document canvas, smolweb, lexing, clipping | what a page says and how it reads |
| `merely-made/seiche` (D6) | bodies, voxels, fields, force integration, lit tenant | the reusable spatial runtime |
| unchanged | Genet (web engine), Eidetic (store substrate, domain interface, pack header), Armillary (Djinn), Dramatis (custody), Distillery (works), Gemot, Murm | as today |

### The engine's stages

Mapped against Genet's pipeline. Each stage is a module of the `mere` crate or a crate beside
it; each ships behind ledger rows.

| Stage | Genet | Mere | From today |
|---|---|---|---|
| Acquire and preserve | fetch | resolve an IRI behind a narrow loader interface; negotiate and parse a representation; retain source and dataset with retrieval provenance | `linked-data` ingest; loader interface new; I/O stays with the host (`mere-fetch`) and reader (`mere-pageload`) |
| Model | DOM | RDF 1.2 dataset: named graphs, reifiers, revisioned reads; assertion handles, scope, evidence, withdrawal, the asserter-only rules of the link model | `graph-kernel` resource half, `edge_data.rs`, journal, validators |
| Query | selectors | SPARQL 1.2 query and update over the dataset; typed results | `linked-data/query` and its `QueryableDataset` adapter |
| Formats | parsers | Turtle family, RDF/XML, JSON-LD 1.1 with contexts; serialization | `linked-data` codecs, `oxttl`, `oxrdfxml`, `oxjsonld`, `json-ld` |
| Load a semantic profile | stylesheets | a versioned user-agent pack plus admitted vocabulary, shape and rule packs; record what was selected | `predicate_registry.rs`, `predicate_declarations.rs`, `vocab.rs`; pack loader new (lessons D6 to D16, D31, D32) |
| Interpret and diagnose | style resolution, validator | RDFS, OWL 2 RL and pack rules into a separate derived layer; SHACL against a declared view, returned as diagnostics that domain policy may act on | lessons D24 to D29; new |
| Resolve identity and verify proofs | origins, credentials | WebID and supported DID methods; proof verification and canonicalization where a profile calls for it; custody owns keys and grants | lessons D17 to D19, D23; Dramatis; new |
| Script surface | WebIDL | a dataset WIT interface over query and mutation | new; `mere:script`, wire and codegen stay with the host (D2) |
| Profile | history, bookmarks | the reservoir service; Pandect's graph-domain lifecycle | `pandect` split (P4) |

Not in the engine: layout, paint, physics, the surface graph, sessions and view state,
fetch I/O, cookies. A browser engine renders through a host and serves nothing; so does this.

### Crate dispositions

Every non-probe crate in Mere today (62), by receiving home. "Split" names the seam.

**Stay in Mere, the engine.** `graph-kernel` retired at P8 lane 4: its resource half is the
engine's `model` (P5 L3, D243; the stored legacy shapes, property merge and clock, D273), its
surface half Graphshell's `incipit-graph` (D211). `linked-data` (folds into the engine crate),
the dataset WIT interface (new), the pack loader (new), and `mere-test-surface` (unpublished,
dev-only: the shared test graph, D272, D274).

**Stay in Mere, beside the engine.** `pandect` (graph-domain revision lifecycle only: admission,
fold, branch, merge, replay; its reservoir half becomes the reservoir service crate, its
sessions, manifests, view sidecars, worker declarations, settings and furnace paths are traced
to their owners in P4: D43 to D47, D77 to D79, D86, D87 and D134 to D136, with `facet_store` and
the saved-scene wire types staying as graph state; generic over the engine's `SessionGraph`, D241,
D244, D264, its surface readers `incipit-session`'s, D256, deleted from pandect at lane 4), the reservoir service (new crate from `pandect::reservoir`:
persona and domain catalog, access, store lifetimes, sealing, and generic replication when the
domain adoption plan's M4 builds it, D133), `mere-facts` (the persona's facts domain; its admission policy stays with
the domain owner, as the contract says). The reservoir service crate is `catchment` (D9). `mere-framing` and `state-witness`
moved to Eidetic under D12 and are no longer Mere's.

**Graphshell: the host.** The surface half of `graph-kernel` as `incipit-graph` (D211) and
pandect's surface readers as `incipit-session` (D256), both grown out of `incipit` (D8: surfaces, trails, arrangements, bindings to
resource references by UUIDv5; the graph and session ids stay reachable behind a minimal
default feature so Cleromancy and Fleece keep depending on ids alone),
the `mere` facade's navigation, trail and roster logic (its visual and workbench APIs to the
view and composition crates; no new facade), `mere-cartography` (not `pictograph`, which goes to the emblem repository under iconography D1), `mere-forme`
(merged into `incipit` as `incipit::forme`, P0 done),
`mere-curation` (merged into `incipit`, P0 done), `platen`, `uxtree`, the Cambium family (`meristem`, `cambium`,
`cambium-rootstock`, `cambium-winit`, `cambium-a11y`, `cambium-desktop`, `cambium-web`,
`workbench`, `hest`, `backstep` (kept and grown under D27 into the editor's ephemeral state: snapshot undo, the
host clipboard contract, chrome's linear back/forward; P0 lane `p0/backstep`, merged `b761e5f06`, D27), `mandrake`, `sprigging`, `tinct`, `persona-picker` (merged into `cambium`, P0 done),
`mere-view`, `mere-overmap`), `tabard`, `mere-chrome` (dissolved under D31, P0 done: `routing` into `ux-events`,
`nav::History` is backstep's, the rest retired; `mere-chrome` freed), `mere-registry` (examined feature by
feature in P0; a registry may carry several owners' contracts but makes none of their
decisions; P0 done: trimmed to `diagnostics` and `observations` under its own name, the five
dead registries deleted, the mod loader moved into `document-host`), `mere-surface-api`, `settings-wit`, `ux-events`, `mere-fetch` (the host's fetch
service, keeping cookies and the engine-flip state; RDF resolution policy is the engine's),
`graphshell-host`, `djinn-testkit`, `mere:script` with `script-wire` and `script-witgen`,
`app-host`, `document-host`, `scenograph`, `scenomise`, and the ports `mere-resident` (the
concrete assembly), `pelt`, `tabard`, `dramatis`, `gazette-ledger`, `moot`, `distillery`.
Under D23 the reference host application (`ports/graphshell`) and `graphshell-mcp` go to
Turnstone instead, so the Graphshell repository holds no application. The contract leaves cycle-breaks D9 already assigns
(`chirograph`, `graphshell-client`, `graphshell-endpoint`'s default surface, `sceno`,
`scenotime`, the WIT world) are the same repository's bottom layer. Several crates named above are
already in that repository (2026-11-08): `chirograph`, `graphshell-client`, `graphshell-endpoint`, `hest`,
`sceno`, `scenotime`, `script-wire`, `script-witgen`, `tinct` (D19), and, from cycle-breaks D17 and P7,
`sceno-backdrops` and `vector-sheet`; the hosting list above names what still moves there from Mere.

**Inker.** `inker`, `document-canvas`, `graft-engine`, `scrying-engine`, `weld-engine`,
`nematic`, `illume`, `mere-lanes` (taking reader styles and owning its reading-anchor type; the host
adapts Tabard at the edge), `mere-pageload`, `mere-fleece` (generic traversal, clipping and
capture; its `crawl-graph` intake adapter goes to the host), `script-rhai` (eleven crates; `knot-editor-host` retired under D17, its lexers in `illume` and its editor in Knot's
`knot-document`). Inker emits a
document, a predicate-bearing link or a JSON-LD block with its base address; the engine
consumes RDF; the host decides what to keep.

**Seiche** (the spatial repository, D6). `conatus`, `modulus`, `nisus`, `tenant`, `numen`, `seiche`
and `seiche-model` (`quint-shaders` no longer exists; it folded into `conatus::resident`). Isocosm's Eponym
and Mesocosm already consume the family without the graph.

**Elsewhere.** `mere-alembic` to Distillery (it says it is Distillery's component);
`mere-comms` is in Murm (cycle-breaks D4, landed); `chirograph` is in Graphshell (D9, landed). The empty
directories `crates/crawl` and `crates/import` are gone. Forks in `Code/crates`: `boa`, `bole`,
`vano` follow Genet's scripting adapters; `xilem` follows Cambium; `nexus`, `kiss3d`,
`vello` follow Conatus and the canvas; none enter the engine. New under `Code/crates`: the
W3C `rdf-tests`, SPARQL, `json-ld-api`, `data-shapes` and RDFC-1.0 suites, vendored the way
`wpt` is, as the engine's test fixtures.

## Phases

Order follows D4: Inker and Seiche may move at once, the hosting may move, and the
engine-to-workspace contract is settled after. P0 runs first because every later phase
cites it. The consolidations (C) ride the phase that creates or reorients their receiver.

### P0. Drift audit and the conformance ledger

For each crate above: one line stating what still fits its original job, and a disposition
for the rest, merging by default (D10). `mere-registry` feature by feature; `mere-fetch`,
Djinn's assembly and `pandect` as the named seams. Candidate squishes from today's
measurement, to confirm or refuse line by line: `mere-forme`'s arrangement authority and
`mere-curation` into `incipit` (workspace truth; frees two names); `mere-cartography`'s
contracts into `pictograph`, their only implementer (frees one); `backstep` and
`persona-picker` into the Cambium crate they serve (frees two); `mere-registry`'s eight
registries to their owners (frees one); the `mere` facade dissolved as planned. Each line
records the name it frees and whether a distinct purpose in this plan can take it. Open the conformance ledger as a table under
`mere_docs/testing/`, with the columns from Constraints, seeded with the RDF 1.2, SPARQL 1.1
and JSON-LD 1.1 suites against today's `linked-data` adapter, so the first rows record the
starting point.
**Audit of 2026-11-07** (58 crates plus 8 the plan had not placed; the table is in the receipt
file, spot-checked). Confirmed as written: `mere-curation` into `incipit`; `persona-picker`
into `cambium`; `mere-registry` freed by retiring its five never-enabled registries (`input`,
`knowledge`, `layout`, `lens`, `protocol`, 3,876 lines with no consumer in six repositories)
and moving the three live ones (`mod-loader` to `document-host`, `observations` and
`diagnostics` to the resident). Corrected: `backstep` cannot merge into `cambium` (cycle:
`scenograph` and `scenomise` depend on it and `cambium` on them); `meristem` is the candidate.
Reopened as forks: `mere-forme` (into `incipit` or `platen`) and `mere-cartography`, which
holds six layout strategies, not only contracts, while `pictograph` is 93% graph canvas
(63.8k of 68.2k lines) and 7% node faces. Not placed before, now to place: `mere-edit`,
`graphshell-door`, `block-host`, `graphshell-blocks`, `graphshell-mere`, `tabard-workshop`,
`tabard-desktop`, `graphshell-client-tests`. Further squishes the audit ranks, each a fork:
`mere-framing` into `state-witness`; `gazette-ledger` into the `graphshell` port;
`mere-alembic` with `mere-athanor`; `document-host` and `block-host` into `app-host`;
`settings-wit` into `mere-surface-api`; `tinct` into `tabard`; `uxtree` into `platen`;
`mere-overmap` into `mere-view`; `djinn-testkit` to Armillary; `mere-moot` to Gemot;
`ux-events` retired (no dependents). The Inker crate lines come from the P1 lane.
- Done when: every crate in Crate dispositions has its line; the ledger exists with its first
  rows and their results; the suites are vendored under `Code/crates` with their revisions
  recorded.
- Needs: nothing.

**Inker crates** (P1 lane, 2026-11-07; lines of Rust under `src`, consumers across Mere,
Turnstone and Knot manifests). Proposals for Mark to confirm or refuse; F1 to F4 are P1's forks.

- `inker` (9.8k; 9 Mere crates, Turnstone, Knot): fits, selecting engines and carrying the
  document model, surface-engine contract, cue, sniff, flip and the pure `statements` walk the
  engine ingests. Stays whole; frees nothing.
- `document-canvas` (6.5k; lanes, platen, tabard-workshop): fits, laying out
  `inker::EngineDocument`. Stays: folding it into `inker` would put parley and netrender under
  every engine-controller consumer (fetch, platen, uxtree, linked-data). Frees nothing.
- `graft-engine` (1.0k), `scrying-engine` (1.5k), `weld-engine` (1.9k) (Turnstone optional;
  pelt-desktop takes scrying): each is one `inker::SurfaceEngine` adapter over one foreign
  producer, a module's worth. Merge into `inker` as feature-gated `surface` modules, keeping
  `inker`'s default graph wgpu-free; frees three names, none claimed on crates.io (all
  `publish = false`). No distinct purpose in this plan needs them.
- `nematic` (10.5k; lanes, uxtree, document-canvas dev, Turnstone, Knot): fits, lowering
  smolweb formats to inker documents over `errand` (its only direct smolweb crate). Stays;
  frees nothing.
- `illume` (2.0k; cambium optional, graphshell, Knot): fits, the portable lexer. Took
  `knot-editor-host`'s Markdown reuse-lexer and `full_pack` with their two tests, behind the
  new `markdown` feature (D17).
- `knot-editor-host` (0.3k; graphshell port, Turnstone, Knot's `knot-document`): retiring
  (D17). The lexers are in Illume and re-exported here; `KnotEditor` and `KnotReadout` go to
  Knot's `knot-document`; when the consumers have moved, the crate retires and frees
  `knot-editor-host` (published 0.1.1).
- `mere-lanes` (8.4k; graphshell, pelt, tabard-workshop, Turnstone): fits, the reader and
  smolweb lanes over the document canvas. Owns its `ReadingPreferences`, `ReadingAnchor` and
  reader styles (D16) and the smolweb palette over Graphshell's `tinct` (D19); no Tabard
  dependency remains. Its `remote` fetcher
  (netfetcher and errand, 0.4k) overlaps `mere-fetch`'s transport and is traced in P3. Stays;
  frees nothing.
- `mere-pageload` (0.8k; mere-fetch re-exports it, pelt-core, Turnstone, now Fleece's crawl):
  fits, the sans-IO page load and fetch vocabulary. Stays: folding it into `inker` would make
  `mere-fetch`'s optional `inker` edge mandatory. Frees nothing.
- `mere-fleece` (7.0k; lanes, moot, pelt, graphshell, the facade, Turnstone): fits, bounded
  traversal, retained traversal, clipping, capture and the Eidetic bridge. P1 cut its
  `crawl-graph` intake (below). `structured-data` (0.6k, no consumer in any manifest) projects
  JSON-LD blocks into graph contributions through `mere-rdf`, which is the engine's job by this
  plan's own sentence (F3). Stays; frees nothing.
- `script-rhai` (1.2k; graphshell, Knot): fits, the Rhai `BlockEvaluator` and `ValueEngine`.
  Its `command` module collects `hest::Invocation`s from a host-offered `CommandSet` over
  `hest` from Graphshell's contract root, which Inker may name (D19 settles F4). Stays whole;
  frees nothing.

**Spatial crates (P2 lane, 2026-11-07).** Lines are `src` lines; dependents are manifests in
Mere, Isocosm, Cleromancy, Knot, Murm and mer3ly.
- `conatus` (5,959): fits. Host-neutral 3D bodies, collision, queries and fixed step over a
  private Rapier 3D (`body`, `clock`, `command`, `engine`, `schedule`, `world`); Eponym,
  Mesocosm and Isometer consume it. The `resident` module (CubeCL n-body lane) has one
  consumer, seiche's `gpu` feature; it is a module, so it stays and frees nothing.
- `nisus` (635, serde only): fits, and its job is one module of conatus's (voxel chunk and
  edit values; conatus takes it under `bodies`). Merge candidate into conatus behind a
  voxel feature with `bodies` off, freeing `nisus`. Mesocosm takes it today precisely to stay
  free of a physics backend, so whether a conatus feature honours that is a fork (P2's).
- `modulus` (2,239, bytemuck only): fits whole. Sparse-brick ABI and its WGSL traversal;
  Eponym and Isometer consume it, nothing in Mere does. Tenant is the nearest neighbour,
  but merging would put tenant's kiss3d fork under Isometer's lens. Stays; frees nothing.
- `numen` (4,042): fits. Field truth and evaluation; consumed by seiche, `pictograph` and
  `graph-kernel` (its field store). Folding into seiche would put Rapier under the kernel.
  Stays; frees nothing. Its edge from `graph-kernel` becomes Mere naming Seiche (P2's forks).
- `seiche` (28,781): fits. Kernel-free holds against its manifest: normal dependencies are
  rapier2d, petgraph (for `NodeIndex` only), numen, euclid, tracing, and optional armillary,
  conatus, wgpu, Burn and serde; no kernel. Its one Mere edge is the dev-dependency on
  `state-witness`, for the `binding_replay` examples. Its `lib.rs` doc still describes the
  tick mirroring into "the graph" and petgraph "inside kernel"; that wording is fixed with
  the move. Stays whole.
- `tenant` (1,275): fits. Lit body renderer over the mark-ik kiss3d fork (pinned by rev);
  Eponym's client and Mesocosm's genet host consume it. Rendering rather than physics, but
  inside D5's set. Stays; frees nothing.
- `quint-shaders`: no longer exists. Folded into `conatus::resident` and deleted by
  `eae87153` (2026-08-31); nothing moves.
- Names a merge would free: `nisus` only, if the fork goes that way.

### P1. Inker

Cut Fleece's `crawl-graph` intake to a host-side adapter; move reader styles and the
reading-anchor type into `mere-lanes`; split `knot-editor-host`'s Cambium integration. Then
move the Inker crates to `merely-made/inker` with their tests, and repin Mere, Turnstone and
Knot to the canonical source. Mere receives Inker as a supplier.
- Done when: Inker builds and tests with no path or git dependency on Mere's host or
  workspace crates; Turnstone and Knot resolve Inker from one source; the reader and smolweb
  headed receipts that exist today pass from the new home; the moved packages keep their
  names.
- Needs: P0's lines for the Inker crates.
- State (2026-11-07): **Mere's half is cut.** Mere deleted its twelve copies and the three
  design areas and takes the crates from `inker.git` (`branch = "main"`, locked at
  `3109942`; `436c841` above it adds only Inker's DOC_POLICY and DOC_README). Every moved
  file matched Inker's copy except `document-canvas`'s text test, which reads Inker's own
  Roboto (F5, settled there). Knot's pinned revision still names five of them through
  `mere.git`, so Mere's `mere.git` patch table redirects those five to `inker.git`;
  Inker names the Cambium family through `mere.git`, so the Graphshell web workspace now
  restates eight Cambium-family path redirects. Turnstone and Knot repin is open.
  *Update 2026-11-08: done.* Knot `a58ba28` and Turnstone take every Inker crate from `inker.git`; Mere's
  `mere.git` patch table holds no Inker or Seiche redirect row; Inker (`174ae7b`) no longer names Cambium (it
  dropped the unused workspace row when `knot-editor-host` retired), so its one remaining Mere edge is the
  optional `mere-fleece -> linked-data` row (F3). `knot-editor-host` has no consumer in any manifest.
  *Layout test, back-filled 2026-11-12 from the locks (receipts file):* a change in Inker reaches
  Turnstone by repinning 1 repository, Turnstone (the owner is not counted). Turnstone's lock at its P1
  repin `841c8117` and at the redirect cleanup `6c4d278b` holds `inker.git` once (`branch = "main"`,
  `436c841`), and Mere's and Knot's rows for Inker resolve to that source, at `841c8117` through
  Turnstone's five redirect rows. Before P1 the same change cost the same 1, Turnstone's relock of
  `mere.git`. One source per shared package: 3 names in Turnstone come from two sources involving a family
  repository (`servo-media-{player,streams,traits}`, Genet's copy beside Servo's), as before P1, and none
  in Knot `a58ba28`; both locks also hold `netrender-vello{,-encoding}` at two revisions of the vello fork.

**Lane state, 2026-11-07 (worktree branch `worktree-agent-a61f20e98db5486a2`; receipts in the
plan's receipt file).** Landed in the worktree: Fleece's `crawl` takes `Fetched` from
`mere-pageload` (the type `mere-fetch` re-exports) instead of depending on `mere-fetch`; the
graph binding became the generic `crawl::session::CrawlSession<D, T>`, retiring the
`crawl-graph` feature and its `incipit` and `mere-rdf` edges (no consumer enabled it); the
single-hop lowering moved with its test to `mere-fetch`'s new `fleece-crawl` feature; the
Scenograph rule-runner test moved from `script-rhai` to `scenograph` as a consumer test, so
the dev edge back to the host is gone. Under D16 `mere-lanes` owns `ReadingPreferences`,
`ReadingAnchor` and reader styles (`ReaderRole`, `ReaderFontStyle`, `ReaderStyles`, with
family lists the host resolves); `tabard-workshop` converts Tabard's typography at its edge.
Under D17 the Markdown reuse-lexer and `full_pack` moved with their tests to Illume's new
`markdown` feature; `knot-editor-host` re-exports them and is marked for retirement. A
standalone workspace of the twelve crates (copied to the system temp directory, Genet and
smolweb, `merely-made/errand`, from their canonical URLs) checks and tests green (769 tests).
On main after D15 (`4b99ce9f2`) Mere checks green; the Graphshell port converts at its five
D16 boundary sites in `retained_content.rs` (Mark's option (a)), its persisted anchors staying
Tabard's. Two Inker edges into Mere remain, plus one file edge; `mere-lanes -> tinct`
and `script-rhai -> hest` reach Graphshell's contract root, which D19 allows:

- F6, settled by D19 (Mark's smallest option): the smolweb palette (`SmolwebTheme`,
  `SmolwebPalette`, `ModeProfile`) moved into `mere-lanes` (`src/smolweb/palette.rs`, with its
  four tests) over `tinct` from graphshell.git; the lanes no longer depend on Tabard, which
  keeps its own smolweb module for the hosts. Mere's graphshell.git rows moved together to
  `d80316db` (ten packages), since the lanes' `tinct` exists only from there and Cargo cannot
  hold one branch at two revisions offline.

Host follow-up under D16 (not edited here). Each host keeps persisting Tabard's types and
converts at the lanes' boundary:

- Turnstone: 22 uses of `tabard::ReadingAnchor` or `tabard::ReadingPreferences` in 11 files;
  the boundary calls are `src/shell/content_pool.rs` lines 221 and 229
  (`restore_reading_anchor`), 260 and 267 (`reading_preferences()` compared with the host's),
  282 and 289 (`set_reading_preferences`); `src/shell/effects/shell_effect_control_content.rs`
  264 and 268 (`restore_reading_anchor`); `src/shell/reader_observe.rs` 135 and 139
  (`reading_anchor()`) and 188 (`reading_preferences()`); and the test
  `src/shell/content_pool/tests/hidden_finite_livery_work_schedules_ticks_until_settled_cases.rs`
  211 and 215. The persisted anchor stays Tabard's: `src/scope_navigation.rs:26`
  (`Scope.reading`), its deserializer `src/scope_navigation/impl_de_deserialize_de_for_scope.rs`
  13 and 19 (including the legacy shape), `src/reading_view.rs` (the `anchors` map, line 40)
  and `src/action/effect.rs:17` (`RestoreReadingAnchor`).
- Graphshell port (converted, option (a)): the compiler named five sites, all in `ports/graphshell/src/retained_content.rs`
  (299, 305, 306, 313, 315: `reading_anchor`, `restore_reading_anchor`, `reading_preferences`
  over the reader and smolweb sessions); 22 uses of the Tabard types in 6 files stay as they
  are. The persisted anchors are `ports/graphshell/src/forme_workspace.rs` 27
  (`reading_anchors`) and 31 (`scope_navigation`).
- Turnstone's 12 palette sites (`ModeProfile`, `SmolwebTheme`) name the lanes' own types and
  need no edit. Its one meeting point is `src/shell/shell_publish_engine_inventory.rs` 374 to
  384, where `tabard_mode().profile()` (Tinct's `ModeProfile` through Tabard) is assigned to
  the lanes' `color_mode`: the same type once Tabard and Turnstone take `tinct` from
  graphshell.git (D19's repoint), a two-field conversion (`dark`, `high_contrast`) until then.
- Neither host uses `document_style_with_typography`; `tabard-workshop`'s one site is converted
  (`ports/tabard/workshop/src/reader.rs`, `reader_styles`).

Follow-up under D17 (not edited here): Knot's `crates/knot-document/src/editor.rs` takes
`KnotEditor`, `EditOutcome` and `KnotReadout` from `crates/inker/knot-editor-host/src/model.rs` *(historical citation)* <!-- doc-audit: historical-path --> and `crates/inker/knot-editor-host/src/editor.rs` *(historical citation)* <!-- doc-audit: historical-path -->
(with `model.rs`'s three tests) and depends on `cambium` and `illume` (feature `markdown`)
instead of `knot-editor-host` (root `Cargo.toml` line 106, `crates/knot-document/Cargo.toml`
line 38); Turnstone's `src/knot_authoring.rs:43` and Mere's `ports/graphshell/src/block_editing.rs:14`
then import `KnotEditor` from `knot-document`, and their manifests drop `knot-editor-host`
(Turnstone `Cargo.toml` line 268). Then `knot-editor-host` retires and leaves Inker.

- F2 (ruled D17, Knot's `knot-document`), `knot-editor-host -> cambium`: stays until Knot
  takes the editor (above).
- F3 (ruled D34: retire), `mere-fleece -> mere-rdf` (optional, `structured-data`, no consumer in any manifest).
  It projects JSON-LD blocks into graph contributions, the engine's job. Options: the engine,
  taking plain block text and base address; the host; retirement. Recommended: the engine.
  Finding: `mere-rdf` depends on `mere-kernel` and on `inker`, so Inker cannot depend on the
  engine without a cycle until P5 separates it.
- F4, settled by D19: `script-rhai -> hest` (graphshell.git, a serde-only leaf). Its `command` module turns a
  Rhai batch into `hest::Invocation`s against a host-offered `CommandSet`; Mere's graphshell
  port and Knot's endpoint tests consume it. `hest` is in Graphshell's contract root, which
  Inker may name; nothing changes.
- F5 (settled in Inker 2026-11-07: Inker carries the font with its Apache-2.0 notice), a file edge: `document-canvas`'s text test includes Cambium's
  `examples/genet_web_smoke/assets/Roboto-Regular.ttf` (168 KB, no licence file beside it,
  ten users in Mere). The standalone proof placed a copy at that path in the scratch
  workspace. Options: Inker carries its own copy with the licence, or the family gets one
  test-asset home.

The `fleece-crawl` home in `mere-fetch` is a reversible choice (it lowers `fetch::crawler`);
Mere's graph instantiation of the session, `CrawlSession<GraphId, GraphContribution>`, is
written by the first host that needs it. The branch is rebased onto main after D15 and committed there with the clippy hook run.

### P2. Seiche

Move the runtime crates to `merely-made/seiche`. `numen` and `seiche` keep their declared
dynamics rules and determinism bits (rapier `enhanced-determinism`, the state witness). The
projection crates that consume the workspace kernel stay with the host.
- Done when: Seiche builds and tests alone; Isocosm's Eponym and Mesocosm and Mere's canvas
  resolve it from one source; the dynamics grammar's recorded receipts that involve seiche
  are rerun from the new home with the same figures.
- Needs: P0's lines for the spatial crates.
- State (2026-11-07, worktree only; receipts file): the six crates (`quint-shaders` is gone,
  see P0) check and test green as a standalone workspace on Mere's lock; the seiche binding
  replay rerun from it equals the 2026-10-20 recorded traces witness for witness; Mere's
  canvas checks; Isocosm's Eponym and Mesocosm check against the standalone crates with one
  source each. Not done: the repository, the move, the repins.
- State (2026-11-07, Mere's cut on a worktree branch): Seiche main `a6b8641` holds the seven
  crates (`seiche-model` included) with history and D25's two documents; Mere deleted
  `crates/conatus/` *(historical citation)* <!-- doc-audit: historical-path -->, takes `seiche` and `numen` from `seiche.git` (`pictograph` and
  `graph-kernel` inherit), and redirects both in its `mere.git` patch table until the outside
  consumers repin (Open, After P2's cut). Not done: those repins, and Isocosm resolving
  Eponym and Mesocosm from `seiche.git`.
- Edges the move keeps: `armillary` (family git, optional `actor`), the kiss3d fork by rev,
  and Mere's `cubek-matmul` patch, which the standalone graph lacks (Burn features only).
- Forks, open: (1) `state-witness`, seiche's one edge into Mere, dev-only, for the replay
  examples, and pulling `mere-framing`; while `graph-kernel` and `pictograph` depend on
  `numen` and `seiche`, a Seiche dev edge back into Mere is a mere/seiche cycle under
  cycle-breaks D6. Isocosm's Cosmograph and Isometer also take `state-witness` from
  `mere.git`. Options seen: Seiche depends on it from `mere.git`; it (and `mere-framing`)
  moves to Seiche and Mere consumes it from there; the replay examples move to the host as
  consumer tests. (2) `nisus` into conatus (P0). (3) `graph-kernel`'s `numen` edge: whether
  field truth stays with the engine half (Mere names Seiche) or goes with the workspace
  half to Graphshell.
- The repository will need: the restated root (members, resolver 2, MPL-2.0, the workspace
  lints, `nisus` and `wgpu` rows, the physics dev opt-level table, `rust-toolchain.toml` at
  1.99.1), a lock seeded from Mere's, fork (1) settled, and repins in Mere (`pictograph`,
  `graph-kernel`), Isocosm (Eponym, Mesocosm, Isometer, parry-ground), Cleromancy, Knot,
  Murm's signalman-desktop and mer3ly (which pins `www.github.com/.../mere.git` by rev).
- Layout test (back-filled 2026-11-12 from the locks, receipts file): a change in Seiche reaches Turnstone
  by repinning 1 repository, Turnstone (the owner is not counted). Turnstone first locked `seiche.git` at
  `f3a455d3` (its relock of Mere to `52047e58`, 2026-11-08) and holds it once there and at `c24b5e0d` and
  `b12348d9`, where its redirect rows went (`branch = "main"`, `f0e18dd`); Mere's and Knot's rows resolve
  to that source. One source per shared package: the same 3 Turnstone names as at P1, none in Knot
  `189487c1`.

### P3. Graphshell: the host

Reorient the revived repository around the host contract and the hosting (D2): the D9
leaves at the bottom as their own workspace root, the hosting above. Move the Cambium family,
the projections, chrome, registries, the fetch service, `mere:script` and the ports. The
workspace kernel is `incipit` (D8); keep `mere-kernel` resolvable during cutover. Fold the `mere` facade's
navigation, trail and roster logic into the workspace kernel and its view APIs into the view
crates.
- Done when: Graphshell builds the reference host and `mere-resident` assembly with Mere as a
  git dependency and no Mere crate depending back; Turnstone and Pelt run from it with
  today's headed receipts; the layout test's repin count is recorded; the bottom root still
  names no app-level crate.
- Needs: P1 (Inker as a supplier), P2 (Seiche as a supplier), cycle-breaks P6; the checker
  change of D35; past the first slice, the dissolution of the app's linked modules (D67, which replaced D41).
- State (2026-11-12): **done**, after slices 1 to 4 and U6 (Progress, 2026-11-12). Evidence:
  `Code/testing/engine-split/slice6_p3_doneconditions.md`, `slice6_u6_headed.md`,
  `slice6_u6_door_fedora.md` and `slice6_u6_harness_repair.md`.

**Done-conditions, 2026-11-12 (U6).** Each condition as written above, what it names in today's
layout and the ruling that put it there, then the verdict.

- "Graphshell builds the reference host and `mere-resident` assembly with Mere as a git dependency
  and no Mere crate depending back." The reference host application is Turnstone's
  `ports/graphshell` (D23, D120); what Graphshell builds is its `host/` workspace (D37), the toolkit
  and `mere-resident` together (D102, D104); Mere's side is the five crates U4 left (D102), with
  the kernel's `hest` edge removed (D105). **Met.** `host/Cargo.toml` names mere.git five times,
  `branch = "main"`; `cargo check --locked --workspace --all-targets` in `host/` passed at Graphshell
  `aed944eb` (39 members, `mere-resident` among them), and `ed2dc6e6` above it moves test modules
  only. No Mere manifest or lock names graphshell.git (`08810f5d6`), and no mere.git package in the
  host, Turnstone or Knot lock reaches a Graphshell package (the check's closure walk, with a
  positive control).
- "Turnstone and Pelt run from it with today's headed receipts." Turnstone takes the toolkit from
  graphshell.git, one source for 47 packages (D66, U5); Pelt's binary is Turnstone's `ports/pelt`,
  and Graphshell holds the `pelt-core` and `pelt-desktop` libraries (D36). The headed check is U6's
  one pass (D113), with the door surface on Fedora (D126) through the repaired co-op harness (D129,
  D130). **Met.** Windows, Turnstone `2672b635`: 6 of 9 Turnstone and app surfaces pass and Pelt
  runs 9 of 10 receipts; the 3 failing surfaces and Pelt's `reader` fail the same way on a same-day
  pre-split build (Turnstone `ea971f17`, Mere `325b0083b`), and no defect is attributable to the
  split; the five pre-split defects are Findings in Turnstone's plans (D126, D127). Fedora: the
  resident and the native viewer over the door give an `ok` baseline whose positive control fails
  as expected, and `verify.py` passes at Turnstone `534e774c` with Graphshell `aed944eb`. The
  single-machine baseline is what gates U6 (D130); the two-machine co-op phases did not run.
- "the layout test's repin count is recorded." The test is the source homes map's "A test that
  compares layouts" ([source homes map](../technical_architecture/2026-10-28_source_homes_map.md)),
  adopted in Constraints, per phase. A repository counts when its pin or lock must move; the owning
  repository is not counted, since the change is made there rather than repinned (the first reader's reading of the test's own
  words under the fork protocol, listed to Mark 2026-11-12; not a ruling). **Met by this record**, from the locks at Graphshell `ed2dc6e6`, Mere `08810f5d6`,
  Turnstone `c9efade0` and Knot `ef69aef` (receipts file): a change in a Graphshell toolkit crate
  reaches Turnstone by repinning **1** repository, Turnstone. Its lock holds graphshell.git once
  (`branch = "main"`, 47 packages), and every family row in its graph that names Graphshell
  (Distillery, Knot, Woodshed, Dramatis, Inker) resolves to that source. Mere's five crates, emblem's
  `pictograph` and Distillery's `athanor` cost the same 1, as the toolkit did in Mere before the split
  (`ea971f17`). P1 and P2 are back-filled in their sections: 1 each. Note: the one case where
  Graphshell, which owns the toolkit and the resident, also holds a lock that must move is the
  resident the door harness builds from `host/Cargo.lock`, beside the viewer from Turnstone's lock
  (D130). That path costs 2. The host lock still pins mere.git `325b0083b` (the five crates are
  unchanged since) and moves at the next scoped `cargo update -p` there (D131). The test's other
  half: Turnstone resolves one source per shared package but 5 names (`regress`,
  `servo-media-{player,streams,traits}`, `servo-xpath`: Genet's copy beside crates.io's), the same 5
  as pre-split `ea971f17`; Knot's 15 names from both crates.io and family git are the same 15 as
  before slice 2 (`38ea372`), the toolkit's now from graphshell.git where they came from mere.git.
- "the bottom root still names no app-level crate." The bottom root is Graphshell's contract
  workspace at the repository root, beside `host/` (D37) and its own node for the cycle checker
  (D35); the app-level crates are the host workspace's and Turnstone's (D23, D37, D120). **Met.**
  The root's 11 members (`chirograph`, `graphshell-client`, `graphshell-endpoint`, `hest`, `sceno`,
  `sceno-backdrops`, `scenotime`, `script-wire`, `script-witgen`, `tinct`, `vector-sheet`) are path
  members with no git row, its lock (164 packages) holds nothing from git, and it names `host` only
  in `exclude`.

U6's own conditions: the family cycle checker passes (`--remote`, 2026-11-12: exit 0 over 35 repositories and 94 lock roots at Graphshell `ed2dc6e6`, Mere `08810f5d6` and
Turnstone `c9efade0`, warning of a resolved cycle inside 12 locks, as the check's run did);
no Mere crate depends on graphshell.git (above); and this is the one-by-one record.

**Drift line for P3 (2026-11-08, from the D29 lane; Mark: "Record it as a P3 drift line; keep the
contract").** `mere-chrome`'s frame model (`FrameHostInput`, `FrameViewModel`, now `FrameStep` with
hest `Invocation`s out and `Outcome`s in, and `chrome::effects`) has no consumer: nothing in Mere,
Graphshell or Turnstone constructs the view model or consumes the host input, and `GraphshellRuntime`
exists only in doc comments. Superseded the same day by D30: the frame model retires and chrome is
audited for dissolution; D29's shape is the rule for rootstock's embedding and any future runtime step.

**Slice 2: dissolve the app's linked modules (D67 to D73, D81 to D83).** The reference app
(`ports/graphshell`) cannot leave for Turnstone while anything below Turnstone links it. Four
places do: `mere-resident` (13 modules, about 23k lines, 36 non-test use lines), Cleromancy
(`personal_sync`), Woodshed (a dev row for one conformance test) and Knot (the optional
`block-editor` feature). The resident serves these modules and never calls the app, so each
module moves to its owner below both sides. No route is added. Steps, in dependency order:

- **S1, leaves with no dependents among the others.** `declaration` to `graphshell-door`;
  `kept_text` to Eidetic (D71); the goal surface's provider, facts and door to
  `graphshell-host` (D91); the whole of `coop` to `graphshell-host` (D88), after `declaration`; `carriage` and
  `receipts` to the resident's `sync/` (D81), with the `receipt_ingest` bin (D92).
  - Done when: the resident and the app compile without those `graphshell::` paths, and the
    moved tests pass with unchanged counts.
- **S2, the sync domain.** `access` and `personal_sync` to pandect (D69), which gains
  stickleback and p2panda.
  - Done when: Cleromancy's `graphshell` row is gone. The package still reaches it through
    `mere-resident` until S6, which carries the no-package condition.
  - Needs: P4's pandect stages landed, since both edit pandect.
- **S3, the endpoint closure.** `mere_host`, `handlers`, `session_item` and `resident_host`
  become graphshell-host's `mere-host` feature (D68). The app's product and capture methods on
  `MereHost` become extension traits (D93), and the workshop methods stay in the app (D94).
  - Done when: the resident's route provider and the app's roughly 60 users build against it.
- **S4, transfer.** The data types, `transfer_offer` and the codicil decode move down with the
  sync domain (D70); the resident's tests stop calling `product`.
- **S5, the outside consumers.** Woodshed's conformance test runs over `block-host` (D72);
  `BlockEditor` moves to cambium without its widget accessors, and Knot implements it there
  (D73); the resident's MCP test moves to Turnstone with `graphshell-mcp` (D82).
- **S6, close.** The resident's four rows naming the app or `graphshell-mcp` are deleted, and
  consumers are re-addressed (D66).
  - Done when: `cargo tree -i graphshell` is empty for mere-resident, Cleromancy, Woodshed and
    Knot, and the family cycle checker passes with the app placed in Turnstone.

Another session is active in `ports/mere-resident`; each step rebases before it lands and
touches the resident last.

**Slice 2 landed (2026-11-10).** `mere-resident` names the reference app nowhere (Mere
`cc5d2161d`), and `cargo tree -i graphshell` finds no package in the resident, Cleromancy
(`704ac93`), Woodshed (`de16948e`), Knot (`13a729b`) or Turnstone (`ce581fd5`). The family
cycle checker exits 0 over 35 repositories and 92 lock roots. Where each module went:
`declaration` to `graphshell-door`; `carriage`, `receipts` and `receipt_ingest` to the
resident's `sync/` (D81, D92); `kept_text` to Eidetic; `access`, `personal_sync`,
`transfer_offer`, the transfer records and the codicil decode to pandect (D69, D70); `coop`,
the goal surface's provider, facts and door, and the mere endpoint closure to `graphshell-host`
features (D88, D91, D68); `BlockEditor` to cambium (D73, D90); the block adapter contract to
`block-adapter` (D95 to D97); the resident's MCP tests to Turnstone (D82). The app keeps
`ProductHost`, `CaptureHost` and `WorkshopHost` as extension traits over `MereHost` (D93, D94).
Left open: `graphshell-host`'s `mere-host` feature names the `mere` facade once, for
`mere::coupling_edit`, which slice 3 moves with the facade (D58); `mere-host` costs 462 crates
because `MereHost` uses pictograph's canvas; Cleromancy's `inference_sync` and `situation_sync`
tests call a now-private `Graph::facets_mut()` and did not compile before this slice either;
no moved code was checked headed, and only the moved tests were run.

**Slice 3: dissolve the `mere` facade (D58, D98 to D101).** Measured 2026-11-10 on `b7f05765a`:
`crates/mere` is 3,522 lines in eight modules plus six re-exports. Family code names
`mere::kernel` 447 times, `mere::canvas` 393, `mere::navigation` 18, `mere::platen` 15,
`mere::forme` 11, and the rest four times or fewer; `mere::linked_data` and `mere::workbench`
are named nowhere. Steps, in dependency order:

- **T1, the modules.** `navigation`, `trail` and `roster` to incipit (D58); `gloss` and
  `glossary` to mere-view's `gloss` feature (D98); `coupling_edit` to graphshell-host's
  `mere-host` (D99); `clip` to a graphshell-host `clip` feature (D100); `routing` to Turnstone
  (D101), which lands before Mere deletes it.
  - Done when: the facade holds re-exports only, and the moved tests pass with unchanged counts.
- **T2, the re-exports inside Mere.** Every Mere crate names `kernel`, `pictograph::canvas`,
  `incipit::forme`, `platen` and the rest directly, and takes over the pictograph features the
  facade forwarded (`physics-engine`, `image-decode`, `canvas-gpu`, `canvas-meaning-gpu`).
  - Done when: no crate in Mere depends on the `mere` package.
- **T3, the outside consumers.** Turnstone, Cleromancy, Isocosm, Murm's comms and any other
  family manifest naming the package repoint the same way and drop the row.
- **T4, close.** `crates/mere` is deleted and consumers are re-addressed (D66).
  - Done when: `cargo tree -i mere` finds no package in any family lock root, and the family
    cycle checker passes. The name is then free for P5's engine crate.

**Slice 3 landed (2026-11-10).** `crates/mere` is deleted (Mere `ec7ba066e`). No family manifest
names the package, and `cargo tree -i mere` finds none in Mere, its web root, Turnstone
(`fd57dd3f`), Cleromancy's three roots (`2d02f65`) or Knot (`e0b3374`); no other family lock
carried one. The cycle checker exits 0 over 35 repositories and 92 lock roots. Isocosm and
Murm never named the facade. Repoints: 438 in Mere, 369 in Turnstone, 100 in Cleromancy.
Feature sets were compared before and after and are identical in Mere; outside it, Turnstone
drops the unused `linked-data` default, Cleromancy's `core` and `authority-guest` drop the
unused `incipit/arrangement`, and `graphshell-blocks` keeps genet-parley's `complex-scripts`
through a direct row. Not verified: anything headed, Turnstone's non-default feature builds,
and full test suites beyond the app's lib tests and the moved tests.

**Slice 4: the toolkit and the app leave (D102 to D107).** Steps, in dependency order:

- **U1, the canvas fold (D103, D38).** In Mere, `pictograph`'s `canvas` and `signals` move into
  `mere-cartography`; `pictograph` keeps the faces. Every user repoints.
  - Done when: `pictograph` has no `canvas` or `signals` feature, the test attributes (820
    measured across both crates on `0c4f551d6`, not D38's 777) are
    accounted for, and the feature sets of the app, the web crate and the resident are unchanged.
- **U2, the kernel's hest edge (D105).** `kernel::actions` moves to `hest` in Graphshell's
  contract root; the kernel drops the row.
  - Done when: `mere-kernel` names nothing from `graphshell.git`.
- **U3, Graphshell's docs (D107).** `design_docs/` and the canonical `DOC_POLICY.md` core in
  Graphshell; the list of host-layer documents is ruled, then moved.
- **U4, the cutover (D102, D104, D106).** With history: the app, `graphshell-blocks`,
  `graphshell-mcp`, `graphshell-mere` and `graphshell-dramatis-pane` to Turnstone; `athanor` to
  the Distillery repository (D114); the other 32
  toolkit crates, `graphshell-door` and `block-adapter` to Graphshell's `host/`; the faces-only
  `pictograph` to the emblem repository. Mere keeps `mere-kernel`, `mere-rdf`, `catchment`,
  `pandect` and `mere-facts`.
  - Done when: Graphshell builds the host and the `mere-resident` assembly with Mere as a git
    dependency; Turnstone builds the app; Mere's workspace holds the five crates and builds.
  - Landed 2026-11-11, pending consumers (U5): the receivers' branches and Mere's deletion
    (Progress, 2026-11-11). Turnstone receives the app in its U5 step (D121).
- **U5, the consumers.** In strict order with Turnstone last (D121); Inker needed no change (D124).
  The 151 rows in Cleromancy, Isocosm, Knot, mer3ly, Murm, Woodshed and
  Turnstone are re-addressed to `graphshell.git` (D66) and their 20 lock roots relocked.
  - Landed 2026-11-11 (Progress, 2026-11-11): six consumers relocked, then Turnstone with the app.
- **U6, close.** Mere's residue goes: patch rows, line-ceiling exceptions (133 of the 151 at
  the cutover base `325b0083b` name leaving paths, recounted 2026-11-12; all 133 left in U4,
  `299d19b63` keeping 18), scripts and hooks that name moved crates.
  - Done when: the family cycle checker passes, no Mere crate depends on `graphshell.git`, and
    P3's done-conditions are checked one by one and recorded.
  - Landed 2026-11-12 (Progress, 2026-11-12); the check is recorded under P3 ("Done-conditions,
    2026-11-12").

Held, not part of this slice: D52 (the three small hosts merge) and D64.

### P4. Pandect on the authority boundary

Split `pandect` three ways. The graph-domain revision lifecycle stays as `pandect`: how a
graph-domain operation becomes a durable, reopenable revision (admission, fold, branch,
merge, replay), over today's per-session journal, with the engine supplying assertion
semantics; contract C2's single causal log, with Stickleback supplying the log and the domain
interface, is built under the domain adoption plan, not here (D133). `pandect::reservoir` becomes
`catchment`, the reservoir service crate in Mere (D3, D9): persona and domain catalog, access,
store lifetimes, sealing, and generic replication when the adoption plan's M4 builds it; the
graph domain's sync stays pandect's `personal_sync` (D69, D133). Sessions, manifests, view
sidecars, worker declarations, settings and furnace paths are traced to their owners (D43 to
D47, D77 to D79, D86, D87, D134), most to the host; an authored arrangement stays in the view log
while Graphshell defines and edits it, and its attention half (camera, focus, mirrored tiles) is
device-local (contract C7, D133).
- Done when: a graph edit reopens at the same revision; a non-graph domain (Woodshed's
  `mere/music`, or the Knot store) opens through the same reservoir with no graph or host
  crate in its dependency path; a Graphshell view is rebuilt from the dataset revision it
  cites; each traced sidecar has an owner recorded in P0's lines.
- Needs: P0; the domain contract's C1 to C8 as written.
- Reading, 2026-11-12 (D133): the second condition is proved by Knot's sync grammar, fold and
  store carved into a pure crate and tested through catchment, with `cargo tree -i catchment`
  naming only that crate; Eidetic's generic `chartulary` and `petgraph` on catchment's own path
  are not "a graph crate" for it (the first reader's reading). The third condition's "dataset
  revision" is the journal cursor until P5, proved by one Graphshell `host/` test; P8 revisits it
  with the dataset. The first condition stands on today's journal.
- Done-conditions, 2026-11-12 (the sentences above stand as written; each is mapped to its evidence):
  - "a graph edit reopens at the same revision": met on today's per-session journal (D133).
    pandect's `operation_revision_binds_content_and_survives_reopen` and
    `archive_survives_owner_exit_and_a_fresh_process_forks_the_thaw` pass, in the 252 pandect tests
    run with every feature at Mere `3f7224520`.
  - "a non-graph domain ... opens through the same reservoir with no graph or host crate in its
    dependency path": met by Knot's `knot-sync` (Knot `55edde8`, D133, D140). It opens a Knot store
    through catchment, writes, reopens and reads back. `cargo tree -p knot-sync -F reservoir -e
    normal -i catchment` names only `knot-sync`, and its own tree names no `pandect`,
    `mere-kernel`, `incipit`, `graphshell-host`, `scenograph` or `cambium`.
  - "a Graphshell view is rebuilt from the dataset revision it cites": met for the journal cursor
    by `mere_host::cursor_tests::a_view_is_rebuilt_from_its_cursor_after_later_edits_and_a_reopen`
    (Graphshell `657e9ed8`, D138). It compares state, not the projected scene; P8 revisits it with
    the dataset. C7's split, which D133 also put in P4, landed at Graphshell `16be4789`, and
    Turnstone took it at `77c05dfc`.
  - "each traced sidecar has an owner recorded in P0's lines": met. pandect's line under Crate
    dispositions names the rulings (D43 to D47, D77 to D79, D86, D87, D134 to D136). The moves
    landed in D121's order: Dramatis `b54da0a`, Graphshell `ca14acaf`, Mere `f4aef3e68`, then
    Turnstone `9bb21d0b`.

### P5. The engine crate

Fold `linked-data` and the resource half of `graph-kernel` into one `mere` crate with the
module layout of The engine's stages. The assertion rules come across whole: separate
assertions per asserter, withdrawal retained until compaction, no revival by a stale assert,
reason keys. The old graph-to-RDF projection and the `GraphContribution` import profile go
with the host's legacy snapshot adapter. Oxigraph's component crates stay upstream behind
the engine's dataset and loader interfaces; a fork joins only where upstream cannot take a
change. Measure per Constraints before the resource/surface join becomes a crate boundary.
- Done when: the `mere` crate builds headless on native and wasm with no host, canvas or
  Pandect dependency; the ledger's RDF, SPARQL and JSON-LD rows pass for the declared
  profile at the same or better rate than P0 recorded; load, mutation, projection refresh and
  frame cost are measured against the P0 baseline and recorded; the example headless resource
  inspector runs.
- Needs: P4 (so the profile is outside the crate), P3 (so the surface half has a home).
- Reading, 2026-11-12 (D141): under D59 the kernel stays whole in Mere until P8, so "fold the
  resource half" is an in-repo seam: the new `mere` crate takes linked-data, the assertion model
  and the resource graph, and `mere-kernel` stays in Mere as the surface graph composed over
  `mere`, re-exporting the moved names its consumers use until it moves at P8. P0 recorded no
  performance baseline, so the baseline is taken at the commit before the fold; "frame cost" is
  the engine's share of a frame measured headlessly, and the frame budget stays with P8's contract.
- The dataset behind the query stage is designed and ruled in the [indexed dataset brief](../technical_architecture/2026-11-09_indexed_dataset_brief.md) (D1 to D5, 2026-11-09): the generic id-level index in chartulary, the `spareval` seam here, dense ids rebuilt per revision, six orderings, one index for live and history. Its §1 measured the borrowed adapter, which is what this phase replaces.
- Done-conditions, 2026-11-12 (the sentences above stand as written, read through D141; each is mapped to its evidence):
  - "the `mere` crate builds headless on native and wasm with no host, canvas or Pandect dependency":
    met. `cargo tree -p mere -e normal`, with and without `query`, names no accesskit, graphshell,
    pandect, catchment, canvas, cambium or kernel crate; its only family packages are chartulary and
    muniment (L3, rechecked by the first reader at `34b2c111e`). `cargo check -p mere --target
    wasm32-unknown-unknown` passes with and without `query` (L3 to L6a). The kernel depends on `mere`,
    not the reverse.
  - "the ledger's RDF, SPARQL and JSON-LD rows pass for the declared profile at the same or better rate
    than P0 recorded": met. The declared profile is the ledger's engine layer (D141 F8, L4). Against P0's
    adapter rows it is the same or better on every row: TriG syntax 199/214 becomes 214/214; Turtle,
    N-Triples and RDF/XML, which P0 could not score, pass at the parser layer's rate; SPARQL query
    evaluation matches P0's parser and indexed rows (230/244 and 64/65). JSON-LD toRdf is 432/10/25 on
    dataset isomorphism, where P0's adapter row was 441/1/25 on accept or reject. The nine extra fails
    are dataset mismatches that accept or reject cannot see; on P0's measure the engine accepts the
    same 441 and rejects `tli12`, so it scores 441/1, the same. Every engine fail is a parser-layer
    fail on the same test (the upstream control), so the engine adds none.
  - "load, mutation, projection refresh and frame cost are measured against the P0 baseline and
    recorded": met, with the baseline D141 substituted (P0 recorded none). Measured pre-fold at
    `0f641d525` and `cf674aded` and post-fold at `50fec1537`, five runs each on the same quiet machine,
    and recorded in the indexed dataset brief §1 ("P5 baseline, quiet rerun" and "P5 post-fold").
    Every row is within 1.5% across the fold. The frame budget stays with P8 (D4, D141).
  - "the example headless resource inspector runs": met. `cargo run -p mere --example inspect
    --features query -- crates/graph/engine/examples/fixtures/history.trig` prints the resources,
    two asserters (one with 2 held, one with 1 held and 1 withdrawn), four named
    graphs and two reason keys (L6a, `6bc6b1d4a`; rerun by the first reader with the same output).
  - The body's other sentences: the assertion rules came across whole (`EdgePayload` and its rules
    moved into `mere::model`, and the kernel's write path is not loosened, L3); the old projection and
    `GraphContribution` import live in `kernel::rdf`, which leaves with the kernel at P8 (L3, F5);
    Oxigraph's crates stay upstream, with no fork (F10); the join was measured before the boundary
    (L3's `join_scale`, no change beyond noise).
  - Outside the done-conditions: D142 also placed content negotiation and Link headers in P5's
    acquire stage. L6b built them (Mere `0211a831d`), and P5 closed with it.

### P6. Interpretation and identity stages

**Additional consumer (2026-12-13, open):** [document checkpoints D16](2026-12-12_document_checkpoints_plan.md)
uses the existing engine RDF model, statement vocabulary and dataset formats.
Keep canonical CBOR behind that model. Verify equivalent scoped query results,
SHACL findings and statement-level withdrawal after decoding and after fresh
RDF import. Include parallel asserters, named graph inventory, shared blank
nodes and nested triple terms. P7 trail acceptance is relevant precedent, not
a result for this new consumer. D190's Resource digest and RDFC proofs keep
their existing definitions.

The pack loader and user-agent pack; RDFS and OWL 2 RL plus pack rules into the derived
layer; SHACL diagnostics; WebID and DID resolution against custody; canonicalization and
proof verification. Each lands behind its ledger rows. The thin slice that proves the
interpretation model: load a resource, select a pinned pack, derive one fact, report one
shape violation, reopen the same revision with the same results.
- Done when: the thin slice passes as a test; SHACL and RDFC-1.0 rows exist with results;
  identity and proof verification have their own rows and gates; the lessons brief's D24 to
  D29 and D17 to D23 each name the module that carries them.
- Needs: P5; the [declared-lens plan](2026-11-12_declared_lens_plan.md) for the pack format (written and its forks ruled 2026-11-12; its L1 to L5 build what the pack loader and the thin slice's pack step need).
- Scope, 2026-11-12 (D142): the standards ruled "engine" for P6 in the
  [standards stance](../technical_architecture/2026-11-12_standards_stance.md) land here, each
  behind its own ledger rows: JSON-LD Framing, RDFa and HTML extraction, SPARQL Update,
  federation and remote-store reads under a per-endpoint grant, SHACL-SPARQL, SHACL SPARQL rules
  lowered into pack rules, VC Data Integrity verification, VC-JOSE-COSE and SD-JWT if a maintained
  library covers them, and did:webvh once lessons D19 is met.
- Reading, 2026-11-12 (D143): the four done-conditions are read as the slice, SHACL and RDFC-1.0
  rows, Data Integrity verification and DID resolution with rows, and the lessons modules named.
  D142's other engine rows (framing, RDFa extraction, Update, granted federation, VC-JOSE-COSE,
  SD-JWT) land as P6 lanes behind their rows but do not hold P6's close, and neither does did:webvh,
  which waits on lessons D19. The thin slice is not an engine-only test: "reopen the same revision"
  is the journal cursor, passed in by the caller, so the slice runs through the kernel's reopen (or a
  recorded quad stream carrying a cursor), and the engine mints no revision id (D141 F13). SHACL is
  rudof in a crate beside `mere`, over a carried patch; proofs are verified by a thin verifier of
  our own over maintained crypto; where derived facts live is measured before it is built (F-M4). Order: the dataset reader without `query` and JSON-LD processing mode; RDFC-1.0;
  a differential-dataflow wasm probe; SHACL; the derived layer; the pack loader (after the
  declared-lens plan, written as a doc lane beside the first stages); the thin slice; identity and
  proofs; D142's extras.
- Acceptance added, 2026-11-19 (a review's points, folded in at Mark's word): SHACL's rows are joined
  by one test of D183's selector. A required property is missing from one named graph and present in
  a second; validating the first graph alone reports the violation, and validating the union, named
  explicitly, does not. The JSON-LD HTML manifest (`json-ld-api` `tests/html-manifest.jsonld`, 50
  tests) has its own [consumer row](../testing/2026-11-09_conformance_ledger.md#rows).
  Turnstone scored it on 2026-12-01 through Fleece's script extraction, the document base and Mere.
  The row records the comparison available for each operation. D143's P6 close conditions still apply.
- The direct `mere-shacl` reader names the dataset view and graph on every call. It returns the RDF
  report and a typed summary whose focus node and path let the host look up evidence. Focused tests
  cover graph isolation, the history view, and a SPARQL constraint reading the same scope. The
  2017 W3C manifests now have [ledger results](../testing/2026-11-09_conformance_ledger.md).
  Core passed 98/98. SPARQL passed all 22 expected verdicts and all 15 applicable report comparisons
  with Rudof `a845b19e`. SHACL 1.2 remains unscored.
- 2026-12-14 (applies D150 and D151): the four workspace references move together to
  `mark-ik/rudof` at `de6cbe12`. The query table uses the builder and ANSI settings
  without the derive macros that brought `proc-macro-error2` into Turnstone. The same
  Core and SPARQL manifests retain their verdicts, required failures and report graphs.
  The November ledger above describes its original revision.
- Derived-facts storage ruled 2026-11-29 (D275). Mark chose one quad index with independent
  asserted and derived markers after the [100k-node benchmark](../../../support/receipts/p6-derived-storage-20261129.md).
  The combined read yields each quad once. Asserted-only reads and exports exclude derived-only
  rows. Mere `7cba32092` exercised overlap, independent proof withdrawal, rejected stale
  evaluations, a two-hop SPARQL query and asserted journal export/reopen. A reopened pin
  requires fresh materialization for its cursor and rule digest. [Storage and reopen tests](../../../support/receipts/p6-derived-facts-production-20261130.md)
- 2026-12-26, D275 as it is stored now ([standards and scale plan](2026-12-22_standards_scale_plan.md) L13): a
  derived quad that nobody holds is a row of its own state in the index (`quadstore` 0.3.0), and asserted reads pass
  over such rows by the block. A quad that is held and derived has the held row alone. The evaluator's proof says
  that it is derived too, so when the last holder withdraws it, the derived row takes its place. Until then a second
  table said which rows were asserted, and each asserted read looked every row up in it.
- Pack-rule evaluation, 2026-12-01. A local lens can select SPARQL 1.2 RL rule sets and shapes in
  one resolution. The evaluator records the supporting assertions and rule for each derived quad.
  The pinned draft suite passed all [292 admission cases](../../../support/receipts/sparql-rl-admission-20261201.md)
  and [75 expected result graphs](../../../support/receipts/p6-sparql-rl-evaluation-20261201.md).
  Automatic scheduling remains open. The OWL 2 RL pack and SHACL-rule lowering landed on 2026-12-22
  ([declared-lens L4](2026-11-12_declared_lens_plan.md#l4-rules-and-shapes-in-packs)), both scored
  against W3C cases in the [ledger](../testing/2026-11-09_conformance_ledger.md#rows).
- P6 thin slice, 2026-12-01. Pandect loaded a Turtle resource, journaled its assertion and applied a retained
  local rule-and-shape pack. Reopening the historical cursor reproduced the pack selection, the rule's
  supported conclusion and the canonical missing-title report. Fresh evaluation at the later cursor
  saw the added title and conformed. [Run and controls](../../../support/receipts/p6-rule-reopen-20261201.md)
- D276 extends the same reopen guarantee to the clock and generated IDs. Pandect's
  `materialize_pin_rules` retains their inputs under the journal revision. Two concurrent callers
  and a fresh directory handle returned the same values. [Replay receipt](../../../support/receipts/p6-rule-replay-20261201.md)
- The first-party RDFS pack runs through `mere::profile` and `mere::rules`.
  A lens selects the pack with `entail.rdfs`. Seven positive and five negative
  graph-entailment cases passed from the RDF 1.1 Semantics manifest. [Pack, controls and profile limits](../../../support/receipts/p6-rdfs-pack-20261201.md)
- `mere::identity::did` resolves supported public keys and checks controller documents supplied by
  the host. `mere::identity::webid` checks D23's reciprocal declaration against the held RDF in
  the host-selected graph. Fetching and authenticating a did:web response belong to the host.
  D17 and D18 concern did:webvh, which still has D19's dependency gate. [Identity cases](../../../support/receipts/p6-identity-resolution-20261201.md)
- `mere::identity::proof` verifies a single `eddsa-rdfc-2022` assertion against the expected controller.
  Both published Appendix B vectors verified offline after the JSON-LD parser retained successive
  type-scoped contexts. ECDSA-RDFC and the JCS suites remain open. [Known answers and refusals](../../../support/receipts/p6-eddsa-data-integrity-20261201.md)
- Done-conditions, 2026-12-22:
  - the thin slice passes as a test: `crates/system/pandect/tests/p6_interpret_reopen.rs`;
  - SHACL and RDFC-1.0 rows exist with results: SHACL 1.0 Core and SPARQL, SHACL 1.2 Inference Rules,
    RDFC-1.0. SHACL 1.2 Core and SPARQL are not run;
  - Data Integrity verification and DID resolution have their rows, and their tests are the gates;
  - the lessons modules are named below. D25's promotion and D28's flag had none before today:
    `IndexedDataset::promotion` builds the assertion a person would make from a derived fact, and
    `withdrawn_basis` lists the premises that no longer hold. No host calls either yet.
- Lessons rulings and the modules that carry them, 2026-12-22 (paths under `crates/graph/engine/src`
  unless named):

  | Ruling | Module |
  | --- | --- |
  | D17, D18, D19 (did:webvh) | none, by D19: no code until didwebvh-rs reaches 1.0 or gains a second maintainer |
  | D20 (signing), D22 (digests) | `eidetic::pack`, judged at load by `profile/load.rs` |
  | D21 (axes, optional handler) | `profile/intern.rs`, with handler ids checked in `profile/pack.rs` |
  | D23 (WebID to DID) | `identity/webid.rs` |
  | D24 (RDFS and OWL 2 RL) | `profile/rdfs.rs`, `profile/owl2rl.rs` |
  | D25 (local layer, promotion) | `dataset/derived.rs`, `dataset/promotion.rs` |
  | D26 (rule language, derivation axis) | `rules.rs`, `profile/intern.rs` |
  | D27 (Lua feeds facts) | Didgeridoo's determinism; no script feeds the engine yet |
  | D28 (withdrawn basis) | `dataset/promotion.rs`: `withdrawn_basis` |
  | D29 (rule engine) | `rules/evaluate.rs`, our own evaluator, under D277 |

### P7. The experience vocabulary as the first external pack

Traversal, arrangement and containment-as-layout become Graphshell's pack over the engine:
the engine carries the terms, their stratum and the axes it observes, and has no behavior
for them; the host owns the behavior. A layout grouping exports as RDF while its editing
rules stay in the workspace.
- Done when: the pack loads through the common loader; a trail and an arrangement round-trip
  through the engine's export and reopen unchanged; no engine code names a workspace term.
- Needs: P5, P6's loader.
- Acceptance added, 2026-11-19: the round-trip is shown on a trail a person made in Turnstone, not on
  a constructed one. The same address is visited twice through two distinct surfaces, the workspace
  is exported as an RDF dataset and reopened in a fresh store, and both events come back with their
  endpoints, triggers, timestamps and frame membership. D195 to D198 answer D182's four forks (event
  identity, multiplicity, graph scope, provenance); D200 ends a session after an idle gap, and D199
  reworks Graphshell's `graphshell-rdf-trail` to them. The format rows do not show this: D182's probe
  lost the click with every one of them passing. Turnstone's half is in
  `turnstone/design_docs/2026-10-28_graphshell_host_plan.md` (L2).
- Native trail acceptance evidence, 2026-11-30: Turnstone `main` published `841b160eab4da004b8257742ebfc53cd48489eed`;
  the headed binaries were rebuilt from `d4b279f51566f57fb498bdfe35b3afa570954d53` with Graphshell supplier
  `a95a71546e8f95906fb130417938695a1f5d98ea`. Six focused controls, 19 neighboring tests and the fresh-store
  environment-bound verifier passed. The full headed Windows repeat passed all three scenarios, then walked both
  reopened surfaces Back and Forward. The product CLI exported and reopened the same authored graph, with both
  frame-member claims written using existing workspace predicates. Its 20,588-byte dataset and result/captures are
  recorded in `Code/testing/turnstone/browsing_trail_l2/merged-native/README.md`; the overall lane receipt is
  `Code/testing/turnstone/browsing_trail_l2/receipt.md`. This accepts P7's real-trail condition.
- Graphshell's external-pack and arrangement checks passed on 2026-11-30. The host loaded its compiled workspace
  pack over the core pack through Mere's common loader. The workspace pack supplies traversal and arrangement.
  Semantic containment stays in core under declared-lens D13. An audit of Mere's engine at the host's resolved
  revision `b8aff436e` found workspace-specific terms only in tests.
- A host edit journaled six directed frame-member, tile-group and split-pair relations across six nodes. Fresh
  TriG import preserved all 41 RDF quads, including provenance for containment and tile grouping on the same
  pair, plus a citation in a named graph. Withdrawing one frame membership left the other five layout relations.
  Ordinary export preserved the held dataset. Export with history also preserved the withdrawn claim. These
  checks and Turnstone's native acceptance above complete P7. The [Graphshell change](https://github.com/merely-made/graphshell/commit/5b9ae8cda59747c99d89f941b0462184eb1cc578)
  contains the exporter fix and regression tests. The lock hashes, commands and before/after outputs are in
  `Code/testing/engine-split/p7_graphshell/README.md`.

### C. Consolidations (D7)

One repository folds into its consumer (not yet, 2026-11-09), as a workspace member of the receiver
with history preserved as the 2026-10-19 promotion did. `merely-made/errand` (the smolweb protocol family, misfin
included) stays its own repository under D32 and D33. `emblem` (IconVG) no longer folds: iconography D1 (2026-11-09) keeps it as its own
repository and moves `pictograph` (faces only, after D13 and D38) into it, because faces gained consumers below Graphshell. `wavicle` (WavPack) into
Woodshed, its only consumer, on Woodshed's own schedule. The four `wgpu-*` repositories
stay (D7, D21), with Inker recorded as the owner of scrying and welding. Inside each wgpu
repository the audit's folds apply: the `grafting-servo` rename finished,
the scry and weld demo crates folded, the three `keyutils.rs` copies deduplicated.
- Done when: each folded repository is archived with a pointer to its new home; its crates
  publish from the receiver under their existing names; every consumer resolves them from
  one source; the family's repository count is recorded.
- Done-conditions, 2026-12-22: `wavicle` is the only repository C still folded. GitHub answers 404 for
  it under `merely-made` and `mark-ik`, so there is no repository to archive or to carry a pointer; who
  removed it, and when, is not recorded. Its code and imported history are `crates/wavicle` in Woodshed
  (`e0b5a680`), and 0.2.0 is published from there under the same name. Woodshed's own crates take it by
  path. `merely-made` holds 34 repositories, none archived.
- Needs: nothing in this plan for wavicle. Errand stays under D32; emblem left this section under iconography D1.

### P8. Cutover and the engine-to-workspace contract

Turnstone and Knot take current Mere workspace crates from `mere.git` and moved graph/session
crates from Graphshell, Inker or Seiche at their owners' current revisions; neither product keeps a
reading pin to the old Mere home of a moved crate (D145). Then settle the engine-to-workspace
contract Mark deferred (D4): how a host binds a view to an exact dataset revision and what crosses
at frame rate.
- Done when: neither product pins `mere.git` for anything outside the Mere workspace under D145;
  the contract is a dated design document with its own rulings; the three probes from the second layout (a
  headless assertion edit and reopen, a host view bound to that revision, an arrangement edit
  leaving every Resource-stratum quad unchanged, D147) pass as tests; then the kernel's surface half
  moves to Graphshell (D146).
- Needs: P1 to P5.
- Readings and rulings, 2026-11-13 to 2026-11-15: "the engine" is Mere's workspace, so products may take its crates
  from mere.git (D145); the contract's revision is session and journal cursor locally and the journal-prefix digest
  wherever it crosses (D148), and the engine sends a host a snapshot keyframe then touched-source deltas (D149).
  The groundwork for pinned views, edits at 100k and publication landed under D161 to D178 (Progress).
- Current source review, 2026-11-29: Turnstone and Knot's published manifests name Mere workspace crates and take the
  moved graph/session crates from Graphshell; their ignored or absent lockfiles are not published pins (D139, D145).
  The dated contract is in `design_docs/mere_docs/technical_architecture/2026-11-16_engine_workspace_contract.md`.
  D207 to D224 settle and implement the projection envelope, CDDL schema, keyframe/diff vectors and checks. Graphshell
  contains the pinned-scene, stale-intent and full Resource-quad arrangement probes in its production host crate's
  tests. Lane 4 moved the kernel's graph and session surfaces to `incipit-graph` and `incipit-session`; Mere deleted
  `graph-kernel` and pandect's kernel copies. Current published-main probes pass: Mere 6024707fb (2/2 reopen tests),
  Graphshell 8cfdeef9 (3 pinned-view, 1 stale-intent, 1 full Resource-quad test, and 5 envelope/schema/vector tests).
  Lock copies, exact test names and source SHAs are in `Code/testing/engine-split/p8_closeout/report.md`.
- Host side, 2026-11-19 onward: Graphshell's half of the binding has a plan of its own,
  `graphshell/design_docs/graphshell_docs/implementation_strategy/2026-11-19_engine_binding_plan.md`. It cites the
  contract and carries the host's done-conditions: a scene stamped with the engine's identity, an intent from a
  superseded view refused, and a missed delta recovered by resume or a fresh keyframe (D181). The current host source
  implements the `PinnedView` binding and stale-intent check, with E1 to E4 and P8 tests beside `MereHost`; the
  envelope schema and vectors are checked in. D206 removes retained-delta serving until placement keeps edits local,
  so a gap receives a fresh keyframe. A product can bind a whole scene through `show_pinned`. Turnstone's kept-source revision
  picker uses the narrower `pinned_shacl` projection described in the shared milestone below.
- P8 closed, 2026-11-29: the published consumer manifests, dated contract, three probes, envelope/schema/vectors, and
  D146 kernel move meet this phase's done-condition. User selection of a historical workspace scene through `show_pinned` remains open.

#### Link-cloud consumer

[B2's native Turnstone slice](2026-11-04_application_experience_plan.md#native-turnstone)
uses P5's existing parser and a temporary host projection. It can be used and
refined during the split. The following are receiving requirements for adopting
the shared contract after cutover. P8's revision rules and three probes still
govern the cutover.

| Engine seam | What the host needs |
|---|---|
| Interpret a bounded source | Accept the acquisition descriptor (effective IRI, resolution base, capture identity and acquisition kind) and Fleece's structured blocks with their evidence references. Reuse P5's format parsers and `ContextCache`. Return directed statements with resource IDs or IRIs and their block references. Report per-block diagnostics and coverage for limits, unknown contexts and unsupported inputs. The host can supply a loader under its existing policy for a separate authorized read. |
| Read a neighborhood | Given a Resource ID or exact IRI, a revision and an admitted source scope, return a bounded first hop in both directions with stable resource and evidence handles, predicates, provenance kind, counts and a limit or continuation indication. Use indexed resource and dataset reads. The host derives the drawn pair and fetches individual evidence rows on demand. |
| Inspect one link | Read the evidence for the selected assertions at the same revision and scope. Return separate directed rows with their attributed source, immutable capture/edition reference and occurrence or structured-block locator. A local observation, traversal and a derived claim stay distinguishable. The host resolves a locator against an admitted capture when showing or opening the source. |
| Retain or forget one source | Use existing assertion and journal operations so retries are idempotent. Admit observations and evidence references with the source as a unit. Withdrawal or removal affects that source's support and preserves independent support from other sources. Replay and reopen recover the same evidence references and assertion identities. |

The host owns the `PinnedView` and supplies the scope of admitted sources.
Inspect and navigate from the same session and journal cursor, with the
journal-prefix digest for a cross-process view under D148. Apply D149's
keyframe and touched-source deltas when the view needs to cross a process
boundary. Tag transient observations with their capture identity and admission
generation. They can supplement a pinned read in memory until the source changes
and need no journal write to appear in the canvas.

The engine takes structured evidence and supplies resource reads. Genet Fleece
owns canonical text and extraction from the DOM. The host supplies directed
anchor observations with occurrence references. Graphshell owns the Surface
projection, geometry and shared inspector. Turnstone owns document selection,
network and retention policy, and the Open address action. Use the P5 resource
model and P8 transport contract so the product can drop its local RDF quad
walk and provisional resource IDs. The observed-link slice needs P5 and the
applicable P8 read interface. P6 inference, validation and identity can enrich
later views. P7 traversal and arrangement come from the host's pack.

This consumer is ready when native B2 can use the same engine result through
both a direct call and a pinned host projection. Replacing a live capture drops
its obsolete transient rows. A revoked scope refuses a stale inspection. A
link with two supporting sources remains visible after one is withdrawn and
disappears from the live view when the last is withdrawn. A retained capture
reopens offline with its exact occurrence. These are consumer acceptance
checks alongside the standards ledger and P8 cutover probes.

#### Shared milestone: a page's claims to a SHACL finding

One page carried through the three repositories, as the first test that needs all of them (Mark,
2026-11-19: "with the page-to-SHACL flow as the first shared milestone"). Turnstone opens a page that
carries embedded JSON-LD. Fleece supplies the blocks and Mere interprets them through the link-cloud
seam above. The person keeps the source. Mere validates the kept source against a shapes graph. The
host shows the finding and takes the person back to the claim and its place in the page. The
milestone adds no stage: it joins B2's native slice
([application experience plan](2026-11-04_application_experience_plan.md#native-turnstone)), P6's
SHACL lane and P8's binding.

Mere now interprets each supplied block independently, using the page base and offline contexts.
Pandect journals one Resource record per kept capture. Its evidence retains block order and the
original RDF graph names. Validation indexes that capture's statements in one named graph and
reads evidence from the same journal cursor. The capture's custody remains the caller's authority.

| Step | Carried by | Status |
|---|---|---|
| Blocks to claims, with their page source | B2 native steps 1 to 3; the link-cloud table | The native fixture passed. Turnstone scored all 50 HTML manifest entries, including 13 exact ToRDF outputs, 22 RDF-equivalence comparisons and 15 expected errors. [Consumer row](../testing/2026-11-09_conformance_ledger.md#rows) |
| Keep the source | B2 step 3; the existing capture and retention paths | Kept claims and their evidence reopened offline in the native fixture. |
| Validate | `mere-shacl` (D180, D183), over kept sources only (D184) | Both native passes verified the same finding with caller-supplied shapes (D186) and a pack admitted through the [declared-lens shapes loader](2026-11-12_declared_lens_plan.md#l4-rules-and-shapes-in-packs). |
| From the finding back to the claim | the link-cloud "inspect one link" read | The native finding opened its exact captured JSON-LD block in a read-only source pane. |
| The revision the person saw | P8's contract; Graphshell's engine binding plan | Direct validation reopened at cursor 1. The pinned report held its finding at cursor 1 after a separate journal edit. The stale evidence action was refused and the saved selection reopened offline at cursor 2. |

- Done when, first pass (D185, D186): Turnstone, calling Mere directly, opens a fixture page with two
  valid JSON-LD script blocks and relative IRIs, and the claims shown match the expected dataset. A
  malformed block and an unavailable remote context are each reported as a per-block diagnostic, and
  neither hides the other block's claims. The person keeps the source. Validating that source's graph
  against the test's own shapes graph reports one violation with its focus node and path. Choosing
  the finding opens the claim's evidence and its block in the captured source. The kept source reopens
  offline at the same journal cursor with the same report.
- First pass passed on native Windows, 2026-11-19. [Turnstone `793216ee`](https://github.com/merely-made/turnstone/commit/793216eed334add953090a973617349381d663b9)
  has the tested tree `e94bbbd083c8571962b0d3d6a881f946c1461d98`. It called Mere directly with the
  fixture's synthetic custody broker. The neighborhood showed both valid resources and separate
  malformed-block and uncached-context diagnostics. Keeping the source enabled validation against the chosen Turtle
  file. The one finding named the river record and its `score` property. **Open finding evidence**
  showed the exact hidden JSON-LD script at DOM position 21 in the read-only **Source block** pane.
- After restarting Turnstone offline with the HTTP server stopped and the original Turtle file
  unavailable, **Reopen validation for this capture** returned cursor `1`, both diagnostics, and the
  same finding and source block. Receipt `Code/testing/turnstone/receipts/l1-page-shacl/native-round-trip.txt`.
- Done when, second pass: the same page and finding through a pinned host projection bound to the
  engine's revision. An edit to the live graph leaves the pinned view's finding unchanged, and an
  action from the superseded view is refused. The same shapes load from an admitted pack. Retaining
  the canonical pack bytes and the selection record lets the host reproduce the pack selection offline.
- Second pass passed on native Windows, 2026-11-20, through the local Graphshell validation
  projection. [Turnstone `f20cecef`](https://github.com/merely-made/turnstone/commit/f20cecef9c96e201d250d8cbc1e1d07cea1b1573)
  has the tested tree `c4ee06f1ff80d619cf2ac5bed0b1c53c3991cca7`. Keeping the capture and selecting
  the canonical `.pack` produced the river record's `score` finding at cursor `1`. A separate
  process appended an independent kept-source entry to the same journal, advancing it to cursor
  `2` with a different digest. The visible report retained its finding at cursor `1`.
  **Open finding evidence** refused the superseded revision.
- After restarting offline with the fixture server stopped and the `.pack` moved aside, Turnstone
  reopened the saved selection at cursor `2` with the same finding. The source pane showed the
  read-only `river` block at DOM position `21`. The fixture's synthetic custody broker remained
  available across restart. Receipt
  `Code/testing/turnstone/receipts/l1-pinned-page-shacl/co-op/native-round-trip.txt`.
- The earlier online refresh control also recovered the finding at cursor `2` and opened its exact
  source block after the stale action was refused. Receipt
  `Code/testing/turnstone/receipts/l1-pinned-page-shacl/native-round-trip.txt`.
- A session-only page shows its claims and offers no validation (D184).
- The second pass uses the local revision binding and the shapes portion of declared-lens L4. A host
  can compare a pin's revision identity with the live session's identity without rebuilding either
  graph. P8's three probes subsequently closed on 2026-11-29. The P6 directory test above exercises
  local pack rules and shapes together.
- On 2026-12-01, the native Turnstone inspector selected a saved report at cursor 1 after a
  second process advanced the same journal to cursor 2. Opening evidence from the stale live
  report was refused. With the origin stopped, a fresh process reopened the saved cursor 1
  selection and displayed the original read-only `river` source block. Returning to live
  selected cursor 2. [Turnstone native receipt](https://github.com/merely-made/turnstone/blob/575558bbb0d3993ba15aa87cc7538d57a8075808/design_docs/2026-10-28_graphshell_host_plan.md#l1-a-pages-claims-to-a-shacl-finding)
- By repository: Mere has the SHACL call and the finding-to-evidence read. Genet has Fleece's blocks,
  which exist. Graphshell has the inspector's finding row and the binding. Turnstone has the page,
  the keep choice and the way back into the reader. Each repository's plan cites this section by path
  and copies none of it.

## Decisions

- **D1. The split (Mark, 2026-11-07):** "I agree with the overall split", and "me personally,
  i think splitting is ok. pandect was becoming another grab bag like djinn anyway. we should
  keep an eye out for crates that have drifted from a clear intention, too.
  redefining/refactoring them is possible, but i agree that planning now beats not having a
  plan later." Mere becomes the engine and the profile; the host, reading and spatial stacks
  leave; every touched crate states one intention. Outcome: refines Stack 3, whose "Mere
  consumes producers" and "graph-owning producers compile in lockstep with it" name the host
  runtime, which is now Graphshell; the statement's seams and formats are unchanged.

  Links: area The stack · amends mere:stack.3 · draws on linked-data-platform-lessons D2, linked-data-platform-lessons D31 · plans engine-split P0, engine-split P5 · summary Mere is the semantic-web engine and the person's profile of it; the host, reading and spatial stacks leave; each crate keeps one intention.

- **D2. Graphshell is the host, contract and hosting together (Mark, 2026-11-07):** asked where
  the workspace host lives given cycle-breaks D8, against a new repository and against
  staying in Mere: "eh, this would reorient the dependency graph anyway. reorienting
  graphshell around the host contract makes more sense than just putting a wire there and
  leaving the hosting on top. otherwise, we'll be making a cambium repo, which i'd rather
  avoid making more repos unless there's a really good reason. indeed,
  consolidating/removing repos is a priority for me: once we get above like ~30, my brain
  starts to fizz and pop. 25 is better, 20 moreso." The revived repository holds the D9
  leaves as its bottom root and the hosting above. Outcome: refines cycle-breaks D8
  ("graphshell = the protocol") and D9; the repository count becomes a constraint.

  Links: area The stack · amends cycle-breaks D8, cycle-breaks D9 · draws on mere:stack.3 · plans engine-split P3 · summary The Graphshell repository holds the host contract and the hosting; repositories are a cost to be paid down.

- **D3. The reservoir service lives in Mere, outside the engine (Mark, 2026-11-07):** "Mere
  repo, own crate, outside the engine (Recommended)". Pandect splits three ways; the
  Woodshed check is the done-condition. Outcome: applies adoption D8 and contract C5.

  Links: area The stack · draws on domain-adoption D8, domain-contract C5 · plans engine-split P4 · summary The reservoir service is its own crate in the Mere repository; Pandect keeps the graph-domain revision lifecycle.

- **D4. Moves do not wait on the engine contract (Mark, 2026-11-07):** asked what must be
  true before the first move: "inker and the physics can move. the hosting can move. i don't
  mind figuring out the contract after things are clearer". Outcome: new; sets the phase
  order and sends the contract to P8.

  Links: area The stack · plans engine-split P1, engine-split P2, engine-split P3, engine-split P8 · summary Inker, Conatus and the hosting move first; the engine-to-workspace contract is settled after.

- **D5. The spatial split is the runtime only (Mark, 2026-11-07):** "Runtime only: conatus,
  modulus, nisus, tenant, numen, seiche (Recommended)". The projection crates stay with the
  host. Outcome: applies Stack 3 (scene crates published, hosts consume them).

  Links: area The stack · draws on mere:stack.3 · plans engine-split P2 · summary Seiche takes the spatial runtime; the kernel-consuming projections stay with the host.

- **D6. The spatial repository is named seiche (Mark, 2026-11-07):** "if i was gonna pick a
  name to foreground for the spatial repo, i like seiche. what can i say, it's a cool name."
  The published crate keeps its name and the repository takes it; no new word is spent.
  Outcome: applies D5.

  Links: area The stack · draws on engine-split D5 · plans engine-split P2 · summary The spatial runtime's repository is merely-made/seiche.

- **D7. Consolidations (Mark, 2026-11-07):** "the consolidation targets are reasonable. i
  think the wgpu ones probably should stay separate but smolweb (inker?), emblem (inker?
  graphshell?), and wavicle (woodshed?) are good picks." Read against the consumers: smolweb's
  consumers are `nematic` and `inker`, so Inker; emblem's only consumer is `pictograph`, so
  Graphshell; wavicle's only consumer is Woodshed. The `wgpu-*` repositories stay. Outcome:
  applies D2's repository-count constraint; the family nets 24 repositories from 25.

  Links: area The stack · draws on engine-split D2 · plans engine-split C · summary smolweb folds into Inker, emblem into Graphshell, wavicle into Woodshed; the wgpu repositories stay separate.

- **D8. The workspace kernel is incipit (Mark, 2026-11-07):** asked whether a name could be
  reclaimed from a crate due for reorganisation rather than spent: "Namewise, frisket or
  incipit feel right to me. Incipit in particular". `incipit` is already the family's
  "workspace identity vocabulary" (298 lines, published 0.2.1, depended on by the `mere`
  root, `mere-view`, `fleece`, Turnstone and Cleromancy, none in the protocol layer); the
  kernel grows from it, and the ids stay a minimal default feature. `frisket` stays a
  name claim with no code (`genet/support/name-claims`). Outcome: applies D1.

  Links: area The stack · draws on engine-split D1 · plans engine-split P3 · summary The workspace kernel is incipit, grown from the ids crate with the ids kept behind a minimal feature.

- **D9. The reservoir service crate is catchment (Mark, 2026-11-07):** "catchment
  (Recommended)", `reservoir` being taken on crates.io (a sampling crate). Checked free on
  crates.io on 2026-11-07; claimed when the crate publishes. Outcome: applies D3.

  Links: area The stack · draws on engine-split D3 · plans engine-split P4 · summary The reservoir service crate is catchment.

- **D10. Squish the sprawl; free names before spending them (Mark, 2026-11-07):** "Ok, look, if
  the sprawl can be squished in a practically advantageous way, that's valuable. I'd rather
  free names for actually distinct purposes than make new ones". Merging becomes P0's default
  disposition where a crate's job is one module of a neighbour's, and a freed family name is
  taken before a new word. Outcome: applies Stack 1 ("a component is a module in its parent
  crate, not a crate of its own"); refines the naming ledger's rules.

  Links: area The stack · draws on mere:stack.1, engine-split D1 · plans engine-split P0 · summary Crates whose job is a neighbour's module merge into it; a distinct purpose takes a freed family name before a new word is spent.

- **D11. Sweep the whole tree (Mark, 2026-11-07):** asked whether to commit the split-plan files
  alone, sweep, or wait, since both lanes' branches carry their own copies of the uncommitted
  plan: "Sweep the whole tree". One commit on main carrying everything dirty, its message
  naming what it swept. Outcome: operational; recorded here only because the lanes' merges
  depend on it.

  Links: area The stack · plans engine-split P8 · summary Main commits the whole dirty tree so the lanes' plan copies can merge.

- **D12. state-witness and mere-framing go to Eidetic (Mark, 2026-11-07):** P2's blocking fork,
  seiche's dev-edge into Mere being a mere/seiche cycle under cycle-breaks D6 and Isocosm a
  direct consumer: "Eidetic (Recommended)". Both crates move below Mere and Seiche; Isocosm,
  Mere and Seiche repin to eidetic.git. Settles the dynamics grammar plan's open question on
  seiche taking state-witness, and audit fork F9. Outcome: new; applies cycle-breaks D6.

  Links: area The stack · draws on cycle-breaks D6, engine-split D5 · plans engine-split P2 · summary state-witness and mere-framing move to Eidetic; Seiche and Mere consume them from there.

- **D13. The canvas takes the cartography name; pictograph shrinks to faces (Mark, 2026-11-07):**
  audit fork F1, pictograph being 93% graph canvas and mere-cartography holding six layout
  strategies: "Canvas plus strategies take the cartography name; pictograph shrinks to faces
  (Recommended)". The 63.8k canvas lines and cartography's strategies and contracts become one
  crate under `mere-cartography`; `pictograph` keeps the 4.4k lines its name describes. No name
  freed; two used correctly. Outcome: applies D10. Timing (Mark, 2026-11-08, with another
  session making 11 pictograph commits in a day): "Fold it into P3"; the rename happens at the canvas's
  move to Graphshell, one move instead of two.

  Links: area The stack · draws on engine-split D10 · plans engine-split P3 · summary The graph canvas and the layout strategies are one crate named mere-cartography; pictograph is node faces only.

- **D14. Retire the five dead registries now (Mark, 2026-11-07):** audit fork F17, 3,876 lines
  with no consumer in six repositories: "Retire now (Recommended)". `input`, `knowledge`,
  `layout`, `lens` and `protocol` are deleted; git keeps them; `mod-loader`, `observations` and
  `diagnostics` move to their owners and `mere-registry` is freed. Outcome: applies D10. Refined by D26: the crate keeps its name as
  the diagnostics and observations library.

  Links: area The stack · draws on engine-split D10 · plans engine-split P3 · summary The five never-enabled registries are deleted; the three live ones move to their owners; mere-registry is freed.

- **D15. Repin Knot before P1 lands (Mark, 2026-11-07):** the pre-commit clippy fails on main
  before any P1 change, Knot's locked `knot-composition` still using `scenomise::backdrops`
  after cycle-breaks D17 moved it: "Repin Knot first (Recommended)", over committing P1 with
  the hook skipped. A Knot repin lane updates `knot-composition`, Mere relocks, and P1 commits
  normally. Outcome: operational; it orders P1 and unblocks every Rust commit on main.

  Links: area The stack · draws on cycle-breaks D17 · plans engine-split P1 · summary Knot is repinned to the moved backdrops and Mere relocked before P1 commits; the hook is not skipped.

- **D16. The reader lanes own their types (Mark, 2026-11-07):** P1 fork F1, the lanes' API taking
  Tabard's `ReadingPreferences` and `ReadingAnchor`, Turnstone using them in forty-odd places and
  persisting the anchor: "The lanes own their types; hosts convert at the edge (Recommended)".
  Inker gains no Tabard dependency; Turnstone and the Graphshell port convert at the call
  and at anchor load. Outcome: applies cycle-breaks "cut first".

  Links: area The stack · draws on engine-split D1 · plans engine-split P1 · summary mere-lanes owns ReadingPreferences and ReadingAnchor; hosts convert Tabard's settings at the edge.

- **D17. The Knot editor lives in knot-document (Mark, 2026-11-07):** P1 fork F2, `KnotEditor`
  wrapping Cambium's `TextInput` with three importers: "Knot's knot-document (Recommended)".
  Knot owns its editor and takes Cambium for it; the lexers go to Illume; `knot-editor-host`
  retires and its name is freed. Outcome: applies D10.

  Links: area The stack · draws on engine-split D10 · plans engine-split P1 · summary KnotEditor moves to Knot's knot-document; the lexers to Illume; knot-editor-host retires.

- **D18. Create both repositories now, empty (Mark, 2026-11-07):** "Create both now, empty;
  lanes populate once clean (Recommended)". `merely-made/inker` and `merely-made/seiche` were
  created public the same day, with nothing pushed. Outcome: operational.

  Links: area The stack · plans engine-split P1, engine-split P2 · summary The inker and seiche repositories are created empty under merely-made; their lanes populate them once clean.

- **D19. Inker may name the bottom root; tinct joins it (Mark, 2026-11-07):** Tinct's ten
  consumers in six repositories all sit beside Cambium or Tabard, Tinct depends on serde only,
  and P1's F4 (`script-rhai` naming `hest`) and F6 (the smolweb palette deriving through Tinct)
  are the same question: "Yes: tinct joins the bottom root, Inker may name it (Recommended)".
  `tinct` moves into the Graphshell repository's Mere-free contract root (cycle-breaks D9's
  leaves); Inker takes `tinct` and `hest` from that root, which names nothing above it; the
  palette moves into the lanes over Tinct and `script-rhai` keeps its `command` module.
  Outcome: refines cycle-breaks D9 (the root gains tinct) and settles P1's F4 and F6. Cost
  named on 2026-11-07: the contract root drifts from "the host/guest contract" toward "the
  family's leaves" (hest, now tinct), tolerable while it names nothing above it, so the next
  leaf is a decision, not a habit; and Inker naming graphshell.git while the Graphshell host
  names Inker is a repository-level back edge with no package cycle, which fixes the lockfile
  order as bottom root, then Inker, then host.

  Links: area The stack · amends cycle-breaks D9 · draws on engine-split D2, engine-split D16 · plans engine-split P1, engine-split P3 · summary The Graphshell contract root gains tinct and is a leaf layer Inker may name; the palette lives in the lanes over Tinct.

- **D20. scrying and welding move into Inker; cue and graft stay (Mark, 2026-11-07):** on the
  producer/host reading of the wgpu family (scry and weld drive the OS webview and CEF and have
  no consumer but Inker's adapters; cue is the host's embedding contract and graft its GPU
  importer, pinned by Pelt, Graphshell, Mere and Turnstone): "scry and weld into Inker as
  feature-gated members; cue and graft stay (Recommended)". CEF and WebKit build weight is
  opt-in behind features. Mark, on the difference: "huh. odd. wonder why cue and graft are
  different than the other two on this count." Outcome: refines D7 (the wgpu repositories no
  longer all stay); the family nets 22 repositories from 25.

  Links: area The stack · amends engine-split D7 · draws on mere:stack.3 · plans engine-split C · summary wgpu-scry and wgpu-weld fold into Inker as feature-gated engine members; wgpu-cue and wgpu-graft stay below Inker.

- **D21. D20 reverted: scrying and welding stay separate, Inker named as their owner (Mark,
  2026-11-07):** on the pushback that a Cargo workspace member cannot be feature-gated (it is
  always resolved, and `cargo check --workspace` builds it), so welding's `cef-dll-sys` build
  script, which downloads the CEF bundle, and scrying's WebKitGTK and WPE system libraries
  would land on every machine that touches the reader, and two published crates at 0.7 and
  0.15 would be tied to Inker's cadence, for two fewer repositories: "Revert D20: scry and
  weld stay separate, Inker named as their owner (Recommended)". D7 stands for all four wgpu
  repositories; Inker's docs list scrying and welding as the engines it orchestrates; the
  audit's demo folds and the `grafting-servo` rename happen inside each. The family nets 24
  repositories from 25. Outcome: replaces D20; applies D7.

  Links: area The stack · replaces engine-split D20 · draws on engine-split D7 · plans engine-split C · summary The wgpu repositories all stay; Inker is recorded as the owner of the scrying and welding engines.

- **D22. An eighth Stack statement, for the roots (Mark, 2026-11-07):** asked what the trunk is
  if it is not Mere, Graphshell, Inker or Genet, and whether leaves are guests: "i will give one
  more statement for a core architectural concern. 8?" The answer given: leaves are not guests
  (a guest implements the contract; a leaf is a library both sides link); the graph has two
  roots by nature, a data root (Eidetic: logs, stores, the domain interface, the pack header,
  the witness and the frame) and a presentation root (the contract workspace: projection
  contract, WIT world, scene types, command vocabulary, colour), with custody beside them;
  a leaf goes to the root of its nature; one trunk is not forced. Outcome: new, Stack 9; the
  Stack budget rises to eight.

  Links: area The stack · draws on engine-split D12, engine-split D19, domain-contract C5 · summary The stack has a data root and a presentation root; a leaf goes to the root of its nature; Stack 9 says so.

- **D23. Graphshell is the host layer as a library; Turnstone takes the reference-host duties
  (Mark, 2026-11-07):** asked whether to make Graphshell infrastructure with Turnstone taking
  its duties, or expand Cambium and make Graphshell only a host: "Graphshell is the host layer
  as a library; Turnstone takes the reference-host duties (Recommended)". The repository keeps
  the contract root below and the toolkit, kernel, projections and resident assembly above,
  with no application; the reference host application, its loopback acceptance view and the
  MCP server move to Turnstone, which already composes Pelt and Graphshell. The toolkit's home
  is fixed by its consumers (Knot's desktop, Woodshed, Cleromancy and Isocosm pin Cambium,
  Tabard and mere-view), so it cannot live in a product repository. Outcome: refines D2 and
  cycle-breaks D8 ("graphshell = the protocol" becomes "graphshell = the host layer"); the
  name stops meaning an application.

  **Amended (2026-12-23, `graphshell:shared-mcp-server D1`).** The MCP server
  is to be a shared library in Graphshell's host workspace. The reference host
  stays in Turnstone.

  Links: area The stack · amends engine-split D2, cycle-breaks D8 · draws on mere:stack.3 · plans engine-split P3 · summary The Graphshell repository is the host layer as a library, contract root below and hosting above, with no application; Turnstone holds the reference host and the MCP server.

- **D24. Fleece's fixtures copy into the Graphshell port (Mark, 2026-11-07):** when Mere deletes
  `crates/fleece`, the port's tests and fixture example read Fleece's portable-clip fixtures
  (`knot.json`, `redshank.json`, `voice.wav`) by relative path in eight places: "Copy the three
  fixtures into the port (Recommended)", over reading them from Inker's checkout or a shared
  test-asset home (the family-wide answer F5 also raised). Outcome: applies P1; the shared
  asset home stays an open fork.

  Links: area The stack · draws on engine-split D1 · plans engine-split P1 · summary The Graphshell port carries its own copies of Fleece's three portable-clip fixtures.

- **D25. The conatus engine plan and its two briefs move to Seiche as its first area (Mark,
  2026-11-07):** they sat in `mere_docs/` with no area root, so by the letter they stayed, while
  their subject is now entirely Seiche: "Move the conatus plan and its two briefs to Seiche as its
  first area (Recommended)". Mere's addendum rule, when code moves out its docs move with it. The
  dynamics grammar and physics catalog plans have consumers on both sides and stay in Mere, cited
  from both. Outcome: applies DOC_POLICY §4 (docs live with the owner of the subject).

  Links: area The stack · draws on engine-split D5 · plans engine-split P2 · summary Seiche's first design area holds the conatus engine plan and its two briefs; the dynamics grammar and physics catalog plans stay in Mere.

- **D26. Diagnostics stays a library; mere-registry keeps its name as that library (Mark,
  2026-11-08):** D14 met a cycle in the lane: `mod_loader` (2,385 lines) calls `diagnostics`'
  `emit_event`, `DiagnosticEvent` and eight `CHANNEL_MOD_*` constants, Turnstone names
  `mere-registry` for `diagnostics` alone, and `diagnostics` is 4,346 lines with its
  subdirectories, not the 956 the audit counted. Moving it to the resident would make
  `document-host` and Turnstone depend on a port. Offered a module of `document-host` or a small
  crate under the freed name: "either 1 or 2 are ok with me, whatever makes life easier". The
  easier is the crate: `mere-registry` stays, trimmed to `diagnostics` and `observations`; the five
  dead registries are deleted; `mod_loader` moves to `document-host`; no consumer row changes.
  Outcome: refines D14 (the name is not freed; the retirement of the five and the loader's move
  stand). The same round confirmed two lane choices under D10: `incipit` 0.2.2 rather than 0.3.0
  (Distillery needs `^0.2`) and `persona_picker` behind an optional `cambium` feature (its
  dependencies add about 160 identity and crypto crates to a crate 23 manifests depend on):
  "Both stand".

  Links: area The stack · draws on engine-split D10, engine-split D14 · plans engine-split P0 · summary mere-registry stays as the diagnostics and observations library; the five dead registries go and mod_loader moves to document-host; incipit bumps compatibly and persona_picker is a cambium feature.

- **D27. backstep grows into the editor's ephemeral state (Mark, 2026-11-08):** P0 fork F4, the
  `cambium` merge being a cycle and `meristem` the only receiver left: "If undo history can be diff,
  merge it. If not, keep it and consider what we might do with it. Do we want to add code from, say,
  arboard or something in there? Are there relevant utility states/commands? Compass? Idk, throwing
  spaghetti here". Evidence: meristem diffs retained view trees for a renderer; backstep records
  whole-document snapshots before each edit and rules out inverse commands, with durable undo in the
  session journal, so undo cannot ride that diff. No `arboard` in Mere; clipboard is a host operation
  refused at four sites (Cambium's text input, rootstock's egui and iced embeddings, chrome's frame
  model, the Graphshell web share); navigation history exists three times with three subjects
  (chrome's linear back/forward, 383 lines; the kernel's shared browse trail, 488; the port's
  checkpoints, 319); nothing is named compass. Put back as keep, grow with a clipboard contract, or
  grow with the contract and chrome's back/forward: "Grow: undo, clipboard contract, and chrome's
  back/forward". `backstep` stays dependency-free: it gains a host-implemented clipboard trait the
  four sites code against (hosts bind arboard or the browser API) and chrome's linear history as its
  second ephemeral history; the kernel's trail and the port's checkpoints stay. Outcome: refines D10
  (a crate may grow by taking its neighbours' scattered copies of its own job).

  Links: area The stack · draws on engine-split D10 · plans engine-split P0 · summary backstep is the editor's ephemeral state: snapshot undo, a host-implemented clipboard contract, and chrome's linear back/forward; it stays dependency-free.

- **D28. forme merges into incipit behind an arrangement feature (Mark, 2026-11-08):** P0 fork
  F5: "Compare 1 and 2. 2 seems cleaner, should incipit grow its ambit?" Evidence: forme is
  framework-free (serde, incipit, serde_json, taffy, optional petgraph, uuid; the receipt's kernel
  dependency is a dev-dependency and its manifest's "mere-kernel depends on mere-forme" comment is
  stale); platen carries kernel, backstep, inker, document-canvas, workbench, uxtree and accesskit,
  and forme's other dependents `mere-chrome` and `pictograph` take only forme, so into platen hands
  them the reading stack for a data type; into incipit costs a feature carrying taffy and petgraph
  with the default still serde and uuid, which is the growth D8 already rules. "Into incipit behind
  an arrangement feature (Recommended)". Frees `mere-forme`. Outcome: applies D8 and D10.

  Links: area The stack · draws on engine-split D8, engine-split D10 · plans engine-split P0 · summary forme's arrangement authority is incipit's arrangement feature; incipit's default stays ids and curation; mere-forme is freed.

- **D29. A host-enacted effect from chrome is a hest Invocation; no clipboard enum on the frame
  model (Mark, 2026-11-08):** D27's F2 lane bound rootstock's iced embedding and the Graphshell web
  share to backstep's request/completion pair and found the frame model's outgoing leg had nothing
  to ride on: its "host ports" are a 2026-06 doc comment with no type in Mere, Graphshell or
  Turnstone. Offered a drained request list, a new port type or leaving it: "Are enums really the
  best approach here? Isn't this plan a bit stale relative to newer work on the subject?" Evidence:
  hest's `Invocation` (id, schema, opaque arguments, `EffectClass::ExternalEffect`) and host-established
  `Outcome` are the family's vocabulary for a runtime asking its host to enact an effect, mirrored on
  the wire by chirograph's `AdvertisedAction` with `IntentEffect::ExternalEffect` and `IntentResult`,
  already used by the Graphshell port's handlers and transfer endpoint and the resident's identity
  endpoint; chrome does not speak hest yet. Put back as hest on the frame model with Outcomes back,
  hest at the frame model with backstep's pair kept at the bindings, retiring the pair for hest, or
  leaving it: "A hest Invocation with ExternalEffect; Outcome back (Recommended)". chrome takes hest;
  the frame model's `clipboard_completions` becomes hest Outcomes keyed by invocation id and carries
  no clipboard-specific type; the stale comment is rewritten; the host enacts the write through
  backstep's binding or its own clipboard; the same shape later carries webview creation and focus
  handoff. backstep 0.2.0 (published 2026-11-08) keeps the pair for host-internal bindings.
  Outcome: refines D27 (the pair is a binding shape, not the runtime-to-host contract) and applies
  Stack 9 (chrome names the contract root's vocabulary rather than minting its own).

  Links: area The stack · draws on engine-split D27, engine-split D22 · plans engine-split P3 · summary chrome asks its host to enact an effect with a hest Invocation and reads a hest Outcome; the frame model carries no clipboard-specific type.

- **D30. The frame model retires; chrome is audited for dissolution (Mark, 2026-11-08):** the D29
  lane found that nothing in Mere, Graphshell or Turnstone constructs `FrameViewModel` or consumes
  `FrameHostInput`. First ruled "Record it as a P3 drift line; keep the contract"; then, asked what
  to do with the contract: "I'm alright with retirement but want to know if we would need the
  contract and the runtime in the future. What was going to depend on it? Does something need to
  become that shape?" The answer, from the tree: the pre-pivot desktop shell depended on it (the types
  lived in `shell/desktop/ui/frame_model.rs` in April; meerkat's egui shell painted a view model each
  frame and fed the host input back; they moved to graphshell-core on 2026-06-07, two days before the
  2026-06-09 pivot to Cambium over Genet retired that shell, and no consumer followed). The shape is
  live twice already, built where its consumer is: chirograph's projection sessions across a process
  or wire, and cambium-rootstock's embedding (per-toolkit `Input` in, `OwnerInput` out, the clipboard
  as request and completion) inside a foreign immediate-mode host. A future embedding takes
  rootstock's shape, and D29's hest Invocation and Outcome apply there. By module path the only chrome
  code any crate imports is `routing::ToolSurfaceReturnTarget` and `toolbar` (ux-events) and
  `nav::History` (Turnstone; now backstep's); omnibar, suggest, authorities and host_intent (1,270
  lines) have no importer and Turnstone carries its own omnibar view. "Retire the frame model now;
  audit the rest of chrome for dissolution (Recommended)": `frame_model`, `effects` and `host_intent`
  are deleted (git keeps them); a read-only audit confirms the other modules' consumers, after which
  chrome dissolves under D10 (routing and toolbar to their users; the name freed). Outcome: refines
  D29 (its shape is the rule for rootstock's embedding and any future runtime step, not for a kept
  type) and replaces the P3 drift line above; applies D10.

  Links: area The stack · draws on engine-split D29, engine-split D10 · plans engine-split P0 · summary The frame model retires with the shell that needed it; rootstock's embedding and chirograph are the living shapes; chrome is audited for dissolution.

- **D31. chrome dissolves (Mark, 2026-11-08):** the D30 audit (receipt file, 2026-11-08) found no
  chrome module with two consumers: `authorities` (400 lines), `omnibar` (398), `suggest` (326) and
  `toolbar` (215) have no importer and Turnstone and Pelt carry their own; `routing` (69) serves one
  type, `ToolSurfaceReturnTarget`, to ux-events alone; `nav` (259) serves Turnstone four uses of
  `History`, which is backstep's re-exported. The crate is 0.0.1 and unpublished. "Yes, dissolve
  chrome": the four modules and nav's classifier retire (1,598 lines; git keeps them), `routing`
  goes "Into ux-events, its only consumer", Turnstone swaps its `mere-chrome` row and four paths
  for `backstep`, the member and workspace row go, and `mere-chrome` is freed. Doc comments in the
  kernel and ux-events that name the retired types are cleaned in the same lane. Outcome: applies
  D10 and D30; chrome joins the names freed in P0.

  Links: area The stack · draws on engine-split D10, engine-split D30 · plans engine-split P0 · summary chrome dissolves: routing to ux-events, nav::History is backstep's, the rest retires; mere-chrome is freed.

- **D32. Errand stays its own repository (Mark, 2026-11-09):** Mark asked: "Should errand go
  to inker? Or does it contain unique transports that would put it in murm?" The evidence lane
  (receipt file, 2026-11-09) answered neither. Errand is 14 crates and about 33.9k lines, and
  nine crates in six repositories consume it: Mere, Inker (`nematic` for parsing only,
  `mere-lanes` for transport), Turnstone, Woodshed, Gemot and Murm. The `inker` crate does not
  consume it. No errand crate carries a peer carrier: those are all Murm's, and errand speaks
  client/server TLS, TCP and UDP to the public small web. Its 2026-08-03 home decision gives
  the protocol crates to their communities. Ruling: "Stays its own repo (Recommended)". D7's
  smolweb clause is withdrawn. Later the same day, iconography D1 kept emblem too, so C folds
  only wavicle and the family nets 26. Outcome: refines D7, which rested on a consumer premise the manifests do not bear
  out.

  Links: area The stack · amends engine-split D7 · plans engine-split C · summary merely-made/errand stays a supplier repository below Inker and the host; D7's smolweb fold is withdrawn.

- **D33. Misfin stays with errand (Mark, 2026-11-09):** misfin is 5.4k lines, a TLS mail
  protocol rather than a carrier. Its only real consumer is Murm's `mere-comms` mailbox adapter
  (247 lines), and its crates.io name is held in stewardship for the protocol's author. Ruling:
  "Stays with errand (Recommended)". Murm keeps the adapter, and errand does not come to name
  Murm. Outcome: settles the open question "Misfin's home"; applies D32.

  Links: area The stack · draws on engine-split D32 · plans engine-split C · summary misfin stays in the errand repository; Murm keeps its comms adapter.

- **D34. Fleece's structured-data feature retires (Mark, 2026-11-09):** P1 F3. The feature
  (561 lines in `structured_data.rs`, enabled by no manifest) is Inker's last edge into Mere. It
  keeps Inker's 11-row mere.git patch table and a mere→inker→mere repository loop, and it
  returns `GraphContribution`, which P5 sends to the host's legacy adapter. Ruling: "Retire it
  (Recommended)". The feature and its `linked-data` row are deleted (git keeps them), and a
  host that needs JSON-LD blocks composes Inker's block with the engine's parse. Outcome:
  settles P1 F3 and meets P1's done-condition once Inker lands it.

  Links: area The stack · draws on engine-split D1 · plans engine-split P1 · summary mere-fleece's structured-data feature and its mere-rdf edge retire; Inker names nothing in Mere.

- **D35. The family cycle checker treats each workspace root as a node (Mark, 2026-11-09):**
  the P3 cut map (receipt file, 2026-11-09) found that `check_family_cycles.py` blocks every
  P3 slice. It reads cycles at repository level, so the first Graphshell host crate that names
  mere.git closes graphshell↔mere (Mere's engine names hest and sceno from the contract root),
  and graphshell↔inker likewise. Ruling: "Each root is a node (Recommended)". The checker assigns
  manifest rows to a workspace root by path prefix and checks the root graph. This is D19's
  lockfile order made mechanical, and the allowlist stays for edges ruled but not yet broken.
  Outcome: refines cycle-breaks D6 (the unit is a workspace root, not a repository); applies
  D2 and D19.

  Links: area The stack · amends cycle-breaks D6 · draws on engine-split D2, engine-split D19 · plans engine-split P3 · summary The cycle checker's node is a workspace root; Graphshell's contract root and host workspace are separate nodes.

- **D36. Pelt's and Tabard's binaries go to Turnstone; their libraries go to Graphshell (Mark,
  2026-11-09):** the dispositions list put `pelt`, `pelt-desktop` and `tabard-desktop` in
  Graphshell, while D23 says Graphshell holds no application. Ruling: "Only binaries to
  Turnstone". The `pelt` and `tabard-desktop` binaries move to Turnstone. `pelt-core`,
  `pelt-desktop` and `tabard-workshop` move to Graphshell's host workspace as libraries.
  Outcome: applies D23.

  Links: area The stack · draws on engine-split D23 · plans engine-split P3 · summary Applications go to Turnstone and their libraries to Graphshell; pelt and tabard-desktop are binaries in Turnstone.

- **D37. Graphshell's host workspace sits at host/ beside the contract root (Mark,
  2026-11-09):** Ruling: "host/ beside the root (Recommended)". The repository root stays the
  contract workspace with its own lock and `exclude = ["host"]`. `host/Cargo.toml` is the
  hosting workspace with its own lock. It mirrors Mere's subpaths (`host/crates/cambium/…`,
  `host/ports/…`), so history imports and line-ceiling prefixes carry over, and it names the
  contract crates by path. Outcome: applies D2, D19 and D35.

  Links: area The stack · draws on engine-split D2, engine-split D35 · plans engine-split P3 · summary Graphshell's hosting workspace is host/ with its own lock, beside the unchanged contract root.

- **D38. Signals moves with the canvas; pictograph is faces only (Mark, 2026-11-09):** D13's
  "4.4k lines its name describes" counted `signals` (2,828 lines) as faces, but faces are 1,294
  lines. The canvas uses `crate::signals` 58 times in 25 files, and signals uses
  `cartography::IntelligenceSignals`, so leaving signals behind would make
  cartography→pictograph→cartography a cycle. Ruling: "Signals moves with canvas
  (Recommended)". `mere-cartography` becomes about 71.7k lines: the strategies, the canvas and
  signals. `pictograph` is about 1.3k, and it goes to the emblem repository under iconography
  D1. The 777 test attributes carry over. Outcome: refines D13's
  figure; its intent stands.

  Links: area The stack · amends engine-split D13 · plans engine-split P3 · summary mere-cartography takes the canvas and signals; pictograph keeps node faces only.

- **D39. A crate with no dependents is kept unless it declares itself superseded (Mark,
  2026-11-09):** P0 F8, F13 and F12's `document-host`. Three crates have no dependent manifest
  in ten repositories: `ux-events` (2,183 lines, routing's home under D31), `document-host`
  (3,722, the mod loader under D26) and `gazette-ledger` (477, published 0.0.1, whose own
  comment says it retires at the Dramatis split, which landed 2026-11-03). Ruling: "Keep unless
  self-declared (Recommended)". `gazette-ledger` retires, after its parity test is checked
  against the shared derivation. `ux-events` and `document-host` are kept as host leaves and
  move with P3. Outcome: new; refines D10 (a missing dependency row is not by itself
  evidence of dead code) and settles F8 and F13.

  Links: area The stack · draws on engine-split D10, engine-split D14 · plans engine-split P0, engine-split P3 · summary A crate with no dependents stays unless its own docs say it is a superseded stopgap; gazette-ledger retires, ux-events and document-host stay.

- **D40. mere-edit goes to Eidetic's data root (Mark, 2026-11-09):** P0 F16. `mere-edit` is
  232 source lines, serde only, unpublished: "revision-bound UTF-8 edit proposals without
  parser, editor or storage authority". Its consumers are Knot's `knot-document` and Isocosm's
  pack author, both of which already name eidetic.git, and nothing in Mere uses it. Ruling:
  "4, 1 if that's not reasonable". It is reasonable: no consumer gains a repository edge, and a
  revision-bound proposal is data that both sides link (Stack 9). It moves to Eidetic under
  its own name. Outcome: applies D22, and keeps D19's contract root from taking another leaf.

  Links: area The stack · draws on engine-split D22, engine-split D19 · plans engine-split P3 · summary mere-edit moves to Eidetic as a data-root leaf; the Graphshell contract root does not grow.

- **D41. The app's linked modules leave by the door or the wire, not by extraction (Mark,
  2026-11-09):** P3 Cut A. The reference app (`ports/graphshell`, about 105k lines) cannot go
  to Turnstone first, because `mere-resident` links 13 of its modules (81 use lines in 19
  files, about 23k lines), and Cleromancy (`personal_sync`) and Woodshed (`block_editing`,
  `capsule_applet`) link it too. Offered an extracted hosting crate, door and wire, or parking
  the app in Graphshell. Ruling: "Over the door or wire". The resident and the outside consumers
  reach the app through the door or the wire instead of linking it. That is the
  resident split plan (`graphshell/design_docs/graphshell_docs/implementation_strategy/2026-11-05_resident_split_plan.md`)'s ground, so P3's slices past the
  first wait on it. Outcome: new; orders P3 after the resident's door and wire work.

  Links: area The stack · draws on engine-split D23 · plans engine-split P3 · summary The resident, Cleromancy and Woodshed stop linking the reference app and reach it over the door or the wire; P3's toolkit and canvas moves wait on that.

- **D42. statements.rs retires (Mark, 2026-11-09):** P0 F2. `linked-data/src/statements.rs`
  (309 lines plus 625 of tests) is the engine's only edge to `inker`, and its apply half has no
  caller in ten repositories. Ruling: "Retire it (Recommended)". The file and `mere-rdf`'s
  `inker` row are deleted (git keeps them). Inker keeps the `link_statements` walk, and P5
  writes apply against the dataset. With D34, the engine and Inker name nothing of each
  other. Outcome: settles F2 and corrects P1's "statements walk the engine ingests".

  Links: area The stack · draws on engine-split D34 · plans engine-split P1, engine-split P5 · summary The unused statements apply module retires; mere-rdf drops its inker edge.

- **D43. The session manifest splits at the type (Mark, 2026-11-09):** P0 F21.
  `GraphSessionManifest` has 22 fields, three of them host-flavoured (`active_workers`,
  `engine_profile`, `policy`). `WorkerKind`, `SessionPolicy` and pandect's `EngineProfileBinding`
  enum have no user outside pandect. The lifecycle reads the manifest, so moving it whole would be
  a cycle. Ruling: "Split at the type (Recommended)". Lineage, marks and the codicil fields stay. The
  three host fields become one opaque `#[serde(default)]` extension slot that pandect round-trips
  without naming. `WorkerKind`, `SessionPolicy`, `session_service_runner` and
  `engine_profile_store` go to the host. Outcome: applies P4 ("worker declarations ... most to
  the host") and keeps room reserved for the session-service-runner plan.

  Links: area The stack · draws on engine-split D3 · plans engine-split P4 · summary The session manifest keeps lineage and marks; host fields ride an opaque extension slot; worker and policy types go to the host.

- **D44. The view stream keeps its log in pandect with an opaque payload (Mark, 2026-11-09):**
  P0 F24. `graph_session` stores `ViewIntent`, a host sidecar type naming incipit curation and
  sceno, in a stream written atomically with the journal batch. Ruling: "Opaque payload
  (Recommended)". Pandect keeps `ViewKey` and the log beside the journal, with a
  schema-referenced value as the payload. `ViewIntent` and `view_intent_store` move to
  Graphshell, which defines and edits them. Outcome: applies P4 and domain contract C7.

  Links: area The stack · draws on engine-split D3 · plans engine-split P4 · summary Pandect keeps the view log with an opaque payload; ViewIntent and its store move to Graphshell.

- **D45. The furnace splits by nature: retention to Eidetic, consolidation stays (Mark,
  2026-11-09):** P0 F22. Asked first, Mark answered: "this feels less like graph and more like
  dealing with stm in eidetic, no? What does furnace do?" The code (`pandect/src/furnace.rs`,
  842 lines) is housekeeping, not distillation. It has four propose/apply passes:
  - forgetting evicts the cached page bodies of untagged short-term nodes;
  - image GC drops unreferenced preview blobs;
  - consolidation composes the lineage of saved codicils that cover the same material;
  - retirement empties aged tombstones.
  `memory_levels` (404 lines) classifies nodes as short-term or long-term. The apply halves call
  Eidetic's `content_store`, `purge_deleted` and retention. Ruling: "Split by nature
  (Recommended)":
  - Retention goes to Eidetic's memory program: `memory_levels`, made generic over node records
    with no kernel types, plus forgetting's apply and retirement.
  - Consolidation, which is codicil lineage, stays in pandect as lifecycle.
  - The graph-reading propose halves stay as thin pandect adapters.
  Outcome: refines distillery-extraction D12 (graph-reading stays with the graph, retention
  mechanics go to the store's memory program). Weigh it with the Eidetic squish F4, still open,
  since it grows `eidetic-core`'s product half.

  Links: area The stack · amends distillery:distillery-extraction D12 · plans engine-split P4 · summary Memory levels, forgetting and retirement go to Eidetic; codicil consolidation stays in pandect; graph-reading proposals are pandect adapters.

- **D46. Session distillation is reserved in Distillery (Mark, 2026-11-09):** Mark's account
  of the furnace's purpose is winnowing browsing sessions into an indexed slice to inform a
  model or agent adapter, for example one offered to a moot's FLoRA round. That exists nowhere in
  code. Gemot's `moot/flora.rs` holds round contracts and "does not execute training", and the
  2026-06-09 Alembic doc's "mints distillates" went with the workshop to Distillery unbuilt.
  Ruling: "Distillery, reserved now (Recommended)". It is a known future, not P4 work. A
  Distillery job reads Eidetic captures, codicils and search, and emits a dataset engram that a
  FLORA round can cite. Distillery's plans carry the reservation. Outcome: new; applies
  "design for known futures".

  Links: area The stack · draws on engine-split D45 · summary Distilling sessions into dataset engrams for adapters is Distillery's reserved job, reading Eidetic and cited by Gemot's FLORA rounds.

- **D47. The preview-image store goes to Eidetic beside content_store (Mark, 2026-11-09):**
  P0 F23. Asked first: "is it the graph's images, or images saved in sessions?" It is the
  graph's node preview imagery: favicons, page previews and last-render snapshots. Kernel nodes
  hold an `ImageRef`, and the pixels live content-addressed at `content/image/<blake3>`. It is
  the sibling of `eidetic::content_store`. Session content images are Turnstone's own sidecar.
  Ruling: "Store half to Eidetic (Recommended)". Save, load, delete and list by digest (about
  130 lines) go to Eidetic. The orphan check stays with pandect's graph-reading propose, and
  `migrate_legacy_images` goes to the legacy snapshot adapter. Outcome: applies D45.

  Links: area The stack · draws on engine-split D45 · plans engine-split P4 · summary The content-addressed preview-image store moves to Eidetic; pandect keeps the graph-aware orphan check.

- **D48. nisus and modulus stay, because each has more to become (Mark, 2026-11-09):** P2
  fork. Mark's rule: "I am ok with 1 if there is more nisus can become, or 2 if not. Same with
  modulus." Both have a ruled future:
  - nisus (635 lines): Isocosm wing rulings 330 ("nisus grows into the voxel authority") and
    697 (the store behind Isometer), and the conatus engine plan's T2, make it the revisioned
    voxel world store.
  - modulus (2,239 lines): the product-neutral sparse-brick GPU ABI and the exact CPU walk that
    Isometer calls (wing 361) and Eponym draws through.
  Both stay whole. Outcome: applies D10's "one intention per crate" (each has its own); the P2
  nisus fork is closed.

  Links: area The stack · draws on engine-split D10 · plans engine-split P2 · summary nisus (the voxel authority to be) and modulus (the brick ABI) each keep their own crate.

- **D49. numen splits: field definitions go to chartulary, evaluation stays in Seiche (Mark,
  2026-11-09):** P2 fork, `graph-kernel`'s `numen` edge. Offered the workspace half, the engine
  half, or a split. Mark: "Wait, why wouldn't we do 3? I figure the definitions for the three
  should be together… and fields becoming meaningful in an rdf sense could be done,
  potentially. If nothing else, then with querying and scripting, no?" Nothing argues against
  it except its size: a crate split across three repositories, and `numen` is published.
  - numen's definition half (about 930 lines: `field`, `coupling`, `field_ast`, `edge_path`)
    moves down to Eidetic's `chartulary`, beside the generic nodes and relations and its
    existing RDF projection.
  - The evaluator stays in Seiche.
  - Neither engine nor host names Seiche for field truth.
  Link-model L9 (fields act as forces, never as assertions) stands. A field becoming queryable
  or scriptable through the RDF projection is a later P6 or P7 question, not an assertion.
  Outcome: new; applies Stack 9 (a leaf goes to the root of its nature).

  Links: area The stack · draws on engine-split D22 · plans engine-split P2, engine-split P5 · summary Field definitions join nodes and edges in chartulary; numen's evaluator stays in Seiche; fields may become queryable through chartulary's RDF projection later.

- **D50. eidetic-core's product half is feature-gated in place (Mark, 2026-11-09):** Eidetic
  squish F4. `eidetic-core` is 16,557 lines, about 65% of them browsing-memory product
  (`browsing`, `models`, `import`, `records`, `capture` and smaller ones), compiled by 42
  manifests in 11 repositories, while Gemot and Dramatis use substrate paths only. D45 and D47
  add more product. Ruling: "Feature-gate in place (Recommended)". The product modules sit
  behind features, and substrate-only consumers set `default-features = false`. No name is
  spent and no ruling is reversed. Outcome: applies memory-gates D17 and D10; settles F4.

  Links: area The stack · draws on engine-split D45, engine-split D47 · plans engine-split P4 · summary eidetic-core gates its browsing-memory modules behind features; substrate-only consumers opt out.

- **D51. mere-overmap and mere-view stay separate (Mark, 2026-11-09):** P0 F3. Two hosts take
  overmap's `wire` without the view: the Graphshell port, and the headless `mere-resident`.
  `mere-view` carries Cambium, cartography, pictograph and sprigging as non-optional
  dependencies. Ruling: "Keep both (Recommended)". Both move with P3. Outcome: applies D10's
  test (overmap's job is not one module of the view's).

  Links: area The stack · draws on engine-split D10 · plans engine-split P3 · summary overmap keeps its wire crate apart from the view so the headless resident avoids the Cambium cone.

- **D52. The three small script hosts merge into app-host (Mark, 2026-11-09):** P0 F12. There
  are four wasm hosts, each repeating `wasmtime = "45"`, a `build.rs` and a guest: `app-host`
  (483 lines), `block-host` (273), `authority-host` (411) and `document-host` (3,722, which D39
  keeps). Ruling: "Three small into app-host (Recommended)". `block` and `authority` become
  features of `app-host`, sharing one wasmtime pin. `document-host` stays separate with its own
  Genet and Inker cone. Frees `block-host` and `authority-host`. Outcome: applies D10.

  Links: area The stack · draws on engine-split D10, engine-split D39 · plans engine-split P3 · summary block-host and authority-host become features of app-host; document-host stays its own crate.

- **D53. uxtree grows into the stack's accessibility and automation spine (Mark, 2026-11-09):**
  P0 F6. Asked first: "Is there more that can be done with it to support accessibility,
  diagnostics, and automation stack wise?" uxtree projects documents and workbenches into
  AccessKit with stable path-derived IDs. Its `graft` joins independent trees, and `frozen`
  catches unlabelled nodes. Turnstone's a11y layer (25 files, 1.3k lines) sits on it, while
  Cambium (sprigging, rootstock) and Genet's taproot (the scenario driver formerly named
  genet-probe) build their own AccessKit trees. Ruling: "Grow into the spine (Recommended)".
  It stays whole and gets a brief, with no code now, covering four directions:
  - graft joins the Cambium and taproot subtrees into one ID space;
  - taproot scenarios address native surfaces by uxtree path, one automation grammar for both;
  - a lint pass (unlabelled, orphaned and unstable IDs) asserts through `mere-registry`'s
    diagnostics;
  - Turnstone's generic a11y pieces are audited for promotion.
  Outcome: new; refines the 2026-11-07 finding that uxtree stays whole, and gives it a
  direction. The brief is written (2026-11-11): `graphshell/design_docs/graphshell_docs/research/2026-11-11_uxtree_spine_brief.md`; its nine forks wait for Mark. Mark's rulings on the briefs are recorded as `graphshell:uxtree-spine D1` to `D9` in the plan at
  `graphshell/design_docs/graphshell_docs/implementation_strategy/2026-11-11_uxtree_spine_plan.md`; D8 there deletes the kernel's `descriptor_for`.

  Links: area The stack · draws on engine-split D10, engine-split D26 · plans engine-split P3 · summary uxtree becomes the one accessibility and automation tree: grafted subtrees, path-addressed automation, invariant lints through diagnostics.

- **D54. query_view moves into mere-view (Mark, 2026-11-09):** P0 F10. The `mere` facade's
  `query_view` (892 production and 727 test lines) sits behind a `query` feature that pulls in
  SPARQL, yet it uses none. It applies views over `kernel::Graph` and `incipit::forme`, and
  its consumers are mere-view's query editor and the Graphshell port. Ruling: "Into mere-view
  (Recommended)". It moves into `mere-view` as a module, `mere-view` drops its `mere` edge, and
  the port's `query-views` feature repoints. Outcome: applies the plan's facade dissolution
  and keeps the engine's Query stage meaning SPARQL.

  Links: area The stack · draws on engine-split D1 · plans engine-split P3 · summary query_view goes with its editor into mere-view; the engine's query stage is SPARQL only.

- **D55. mere-moot stays a host port (Mark, 2026-11-09):** P0 F14. Ruling: "Stays a host port
  (Recommended)". Gemot stays presentation-free, and the port moves with P3. Outcome: applies
  the Layering constraint.

  Links: area The stack · plans engine-split P3 · summary mere-moot is a Graphshell host port; Gemot names no host crate.

- **D56. Alembic merges into Athanor, which stays with the host (Mark, 2026-11-09):** P0 F15
  and P3 F4. Athanor (5,243 lines) depends on Alembic (747), its workshop surface. Athanor's
  `workshop-destination` names pandect and the kernel, and moving Alembic alone would make a
  Graphshell→Distillery→Graphshell triangle. Ruling: "Merge, home unchanged (Recommended)".
  Alembic folds into `mere-athanor` behind features, and the merged crate moves with the host
  in P3. Any later move to Distillery is one move. Frees `mere-alembic`. Outcome: refines the
  plan's "mere-alembic to Distillery"; applies D10.

  Links: area The stack · draws on engine-split D10, distillery:distillery-extraction D12 · plans engine-split P3 · summary mere-alembic folds into mere-athanor, which moves with the host; a Distillery move later is one move.

- **D57. djinn-testkit stays with the resident (Mark, 2026-11-09):** P0 F11. Its one dependent
  is mere-resident's tests, and it spawns the resident's own `djinn` binary. Ruling: "Stays with
  the resident (Recommended)". It moves beside `mere-resident`, not to Armillary. Outcome:
  confirms the dispositions list; P0's "to Armillary" line is withdrawn.

  Links: area The stack · plans engine-split P3 · summary djinn-testkit tests the resident and moves with it.

- **D58. The mere facade dissolves in P3's third slice (Mark, 2026-11-09):** P3 F6. The facade
  (6,928 lines) is named about 970 times across Mere, Turnstone and Cleromancy, mostly as
  re-exports, and P5 reuses the name `mere`. Ruling: "Dissolve in slice 3 (Recommended)".
  Navigation, trail and roster go to incipit, and consumers name the kernel, cartography and
  the rest directly. The name is free for P5's engine. Outcome: applies P3 as written and D54.

  Links: area The stack · draws on engine-split D8, engine-split D54 · plans engine-split P3, engine-split P5 · summary The mere facade dissolves when the toolkit moves; the name passes to the engine crate.

- **D59. graph-kernel's split waits for P8 (Mark, 2026-11-09):** P3 F7. The kernel's "surface
  half" is not a module set (`kernel::graph` alone is used 631 times by host crates), and the
  kernel has no Mere dependencies. Ruling: "Wait for P8 (Recommended)". P3 moves no kernel
  code, hosts name `mere-kernel` from mere.git, and the split follows the engine-to-workspace
  contract. Outcome: applies D4.

  Links: area The stack · draws on engine-split D4 · plans engine-split P3, engine-split P8 · summary P3 moves no kernel code; hosts take mere-kernel from mere.git until the P8 contract.

- **D60. pandect's edges to incipit and tabard are cut in P3 (Mark, 2026-11-09):** P3 F8.
  pandect names incipit (`SessionId` and curation folds, in 11 store files) and tabard
  (`ThemeChoice` and `Mode` in its settings stores). These are the engine's only edges into
  Graphshell-bound crates, and they pin both crates in Mere. Ruling: "Cut in P3", over holding
  until P4. The settings and curation store work of P4 (D43, D44) is pulled forward far enough
  to cut both edges, so incipit and tabard can leave with the toolkit rather than in a slice
  after P4. Outcome: reorders P3 and P4; P3's slice 4 is no longer gated on P4.

  Links: area The stack · draws on engine-split D43, engine-split D44 · plans engine-split P3, engine-split P4 · summary P3 cuts pandect's incipit and tabard edges so both leave with the toolkit.

- **D61. The conformance ledger scores two layers (Mark, 2026-11-09):** ledger fork F2. The
  first run (`mere_docs/testing/2026-11-09_conformance_ledger.md`) recorded two layers. The
  parser layer is the Oxigraph component crates as the adapter configures them. The adapter
  layer is `mere-rdf`'s own entry points, scored accept or reject, and it surfaces gaps such as
  TriG 1.1 at 199/214 because `from_trig` takes no base IRI. Ruling: "Both layers
  (Recommended)", marked provisional until P5's engine API. Outcome: refines the Constraints
  ledger columns.

  Links: area The stack · plans engine-split P0, engine-split P5 · summary Ledger rows record both the parser layer and the adapter layer until the engine API exists.

- **D62. The ledger runs SPARQL evaluation and RDF/XML now (Mark, 2026-11-09):** ledger fork F3.
  Asked first: "I don't mind either, but costs?" `sparesults` is already in Mere's lock (0.3.5,
  through spareval), so the 341 SPARQL 1.1 evaluation tests cost harness code only. `oxrdfxml`
  is about one new crate over `oxrdf` and `quick-xml`, both present, and the Formats stage names
  RDF/XML. Ruling: "Both (Recommended)". SHACL waits for P6. Outcome: applies "Standards follow
  the suites".

  Links: area The stack · draws on engine-split D61 · plans engine-split P0 · summary The ledger adds SPARQL evaluation through sparesults and RDF/XML through oxrdfxml; SHACL waits for P6.

- **D63. The ledger's first-run choices stand (Mark, 2026-11-09):** ledger forks F4 to F6.
  Ruling: "Accept all three (Recommended)". The RDF 1.1 baseline and SPARQL 1.2 rows stay, since
  rdf12 is only a delta over 1.1. Spec revision is the suite directory plus the clone HEAD,
  since the suites carry no dated snapshot. The file keeps its dated name. Outcome: applies P0.

  Links: area The stack · plans engine-split P0 · summary The ledger keeps its RDF 1.1 baseline rows, records suite directory and clone revision, and keeps its dated name.

- **D64. murm-ocapn-transport becomes a feature of murm-ocapn (Mark, 2026-11-09):** asked
  whether Murm needs squishing, the evidence lane audited its 39 packages under D10 and found
  one real candidate. `murm-ocapn-transport` (294 lines) admits OCapN onto an existing
  transport, owns no endpoint, discovery or keys, and has one dependent, a Mere testing probe.
  Ruling: "Merge as a feature (Recommended)". It becomes murm-ocapn's `native` feature and frees
  its name, done in Murm on Murm's schedule. The rest of Murm passes D10, and its crates with no
  dependents are kept under D39. Outcome: applies D10 and D39.

  Links: area The stack · draws on engine-split D10, engine-split D39 · summary Murm needs one squish: murm-ocapn-transport folds into murm-ocapn as a feature.

- **D65. SPARQL update evaluation waits for the engine's update stage (Mark, 2026-11-09):** ledger fork F7. spareval 0.2.9 evaluates queries and DELETE/INSERT-WHERE deltas only, and no dependency executes INSERT DATA, DELETE DATA, LOAD, CREATE, CLEAR, DROP, ADD, COPY or MOVE, so running the 97 update tests (94 in 1.1, 3 in 1.2) would score a harness executor, not the engine. Ruling: "Not run until the engine (Recommended)". The rows read "not run: no update stage" until P5 or P6 adds one. Outcome: applies D61.

  Links: area The stack · draws on engine-split D61 · plans engine-split P5 · summary SPARQL update evaluation is not run until the engine has an update stage.

- **D66. A move re-addresses its consumers' git rows; no pins, no version addressing (Mark,
  2026-11-09):** P3 slice 1 moved `tabard-workshop` to graphshell.git, leaving seven rows in
  Woodshed, Cleromancy and Murm that named mere.git. Those rows already followed the
  cycle-breaks rule (`branch = "main"`, no `rev`); the break is the address, because a git row
  names the repository Cargo fetches from. Offered version addressing (crates.io or a family
  registry) so that moves become invisible, or keeping git rows and fixing them per move. Mark:
  "we should have the names either way. for when they deserve stable releases. readdress the
  repos. no pins. although it would probably be easier to just do cargo bumps and make all the
  crates name a minimum acceptable version, but somehow i'm sure that will become a monkey's
  paw". Each move rewrites its consumers' rows to the crate's new canonical URL, still
  `branch = "main"`, as part of the same phase. Version requirements are not used for family
  crates. Crate names are claimed on crates.io for when a crate earns a stable release, which
  is not a way of addressing it. Outcome: applies the cycle-breaks row rule; P3's later slices
  carry their consumer re-addressing as a done-condition.

  Links: area The stack · plans engine-split P3 · summary Moving a crate rewrites every consumer's git row to its new repository, branch main, no pins; family crates are not version-addressed; names are claimed for future stable releases.

- **D67. The app's linked modules dissolve into their owners; D41's door and wire is withdrawn
  (Mark, 2026-11-09):** D41 ruled that the resident and outside consumers reach the reference
  app "over the door or wire". The evidence lane (receipt file, 2026-11-09) found the premise
  wrong for the resident. The resident serves all 13 linked modules and never calls the app:
  `MereHost` is the resident's own `mere` route provider, `receipts` says "authoring is the
  resident host's alone", and coop's owner side runs in the resident. There is no app process
  for it to call. Put back as dissolve into owners, literal routes, or the hosting crate D41
  declined. Ruling: "Dissolve into owners (Recommended)". Each module moves to the owner below
  both sides, the way Turnstone dropped the package on 2026-10-15. No hosting crate and no new
  routes; the app keeps reaching the resident over the existing doors. Older rulings in the
  way: "Supersede both (Recommended)". Stack-lift's "Group 4 product truth is not lifted" and
  key-lane D4's "the personal-graph event types travel with `ports/graphshell`" are both
  superseded here. Outcome: replaces D41; applies domain contract C5; P3's later slices no
  longer wait on the resident split plan.

  Links: area The stack · replaces engine-split D41 · amends graphshell:key-lane D4 · draws on engine-split D23 · plans engine-split P3 · summary The modules the resident, Cleromancy, Woodshed and Knot link from the app move to owners below both sides; no new routes; stack-lift Group 4 and key-lane D4's event-types clause are superseded.

- **D68. The mere endpoint closure is a feature of graphshell-host (Mark, 2026-11-09):** D67's
  F3. `mere_host` (2,467 lines), `handlers` (328), `session_item` (81) and `resident_host` (305)
  are used by the resident and by about 60 app files, and implement `graphshell-endpoint` traits
  over chirograph, sceno and scenograph. Ruling: "graphshell-host feature (Recommended)". They
  become a `mere-host` feature of `graphshell-host`, below both the app and the resident.
  Outcome: applies D67.

  Links: area The stack · draws on engine-split D67 · plans engine-split P3 · summary MereHost and its handlers live in graphshell-host behind a mere-host feature.

- **D69. personal_sync moves to pandect now, as it is (Mark, 2026-11-09):** D67's F4.
  `personal_sync` (about 4.7k lines) names facets 54 times while the facet-dissolution brief is
  open, and key-lane D1 is removing `PublishPrekey` and `GroupDispatch` from it. Ruling: "Move
  as-is now (Recommended)". It moves with `access` (581 lines), and the facet and key-lane
  rulings land in pandect afterwards. Cleromancy then builds with no `graphshell` package.
  Outcome: applies domain contract C5 and D67.

  Links: area The stack · draws on engine-split D67 · plans engine-split P3, engine-split P4 · summary personal_sync and access move to pandect now; later facet and key-lane rulings land there.

- **D70. Transfer's data types and offer decode move down; product stays the app's (Mark,
  2026-11-09):** D67's F5. The resident's production code uses transfer's data types and
  `offer_for`, which calls `product::decode_profiled_codicil`. Ruling: "Data types + offer
  decode move (Recommended)". The data types, `transfer_offer` and the codicil decode move with
  `personal_sync`. `product` stays the app's data source, and the resident's tests that called
  `prepare_transfer` and `apply_transfer` are rewritten. Outcome: applies D67.

  Links: area The stack · draws on engine-split D67, engine-split D69 · plans engine-split P3 · summary Transfer data types and the offer decode move below the resident; product stays in the app.

- **D71. kept_text goes to Eidetic; the goal-surface provider goes to the resident (Mark,
  2026-11-09):** D67's F6. `kept_text` (245 lines) imports only eidetic, muniment, serde and
  url. The goal surface's resident half (provider, facts and door, 713 lines) also imports
  Fleece's retained traversal, so Eidetic cannot hold it. Ruling: "kept_text to Eidetic,
  provider to resident (Recommended)". The roughly 2.9k-line viewer stays in the app. Outcome:
  applies D67.

  Links: area The stack · draws on engine-split D67 · plans engine-split P3 · summary kept_text's intents, policy and writer join Eidetic; the goal-surface provider becomes resident code; the viewer stays in the app.

- **D72. Woodshed's conformance test runs over block-host (Mark, 2026-11-09):** D67's F7. The
  test loads the signed pack through the app's `block_editing`, `capsule_applet` and
  `graphshell-blocks`, a dev row that becomes a cycle once the app is in Turnstone. Ruling:
  "Rewrite over block-host (Recommended)". It tests over the `block-guest` WIT world with
  Eidetic's pack review, and `GuestAdapter` and `GuestEngine` move into an app-agnostic crate.
  Outcome: applies D67 and cycle-breaks D6.

  Links: area The stack · draws on engine-split D67 · plans engine-split P3 · summary Woodshed tests its pack over the block-guest wire, with no link to the app.

- **D73. BlockEditor moves to cambium, message-shaped (Mark, 2026-11-09):** D67's F8. Offered
  the Knot adapter moving to Turnstone, the trait moving to cambium, or a wire guest. Mark: "my
  instinct is 2 but... i mean, would 3 impart modifiability in some manner, or enforce a
  correct boundary we'd otherwise have to derive?" It would enforce one boundary: five of the
  trait's seven methods are already messages, and only `input()` and `input_mut()`, which hand
  out Cambium's `TextInput`, couple it in-process. Ruling: "Cambium, message-shaped
  (Recommended)". The trait moves to cambium without the two widget accessors, and the pane
  owns its `TextInput`. That is the wire's boundary kept in-process, and a WIT editor guest is
  a mechanical wrap later. Outcome: new; applies D67.

  Links: area The stack · draws on engine-split D67 · plans engine-split P3 · summary BlockEditor is a cambium trait of messages only; the pane owns the text widget; a wire guest can wrap it later.

- **D74. catchment is generic over the author of an access decision (Mark, 2026-11-09):** P4
  F1. The access record named `kernel::graph::Author`, which would put the kernel in
  catchment's path and fail P4's done-condition. Ruling: "Generic over author (Recommended)".
  `MereApplicationAccess<A>` and `ReservoirStore<B, A>` are generic, and pandect aliases them
  with `Author`. Stored bytes and consumers are unchanged. Outcome: applies D3 and D9.

  Links: area The stack · draws on engine-split D3, engine-split D9 · plans engine-split P4 · summary catchment's access types are generic over the author; pandect supplies the kernel's Author.

- **D75. SessionId and GraphId live in catchment (Mark, 2026-11-09):** P4 F4, for D60. pandect
  uses incipit's ids in about 100 places and keys the manifest by them. Ruling: "catchment
  (Recommended)". The ids move into catchment, below both pandect and incipit, and incipit
  re-exports them. incipit's default then carries catchment rather than only serde and uuid.
  Outcome: applies D60; refines D8's "ids behind a minimal default feature".

  Links: area The stack · amends engine-split D8 · draws on engine-split D60 · plans engine-split P4 · summary Session and graph ids are catchment's; incipit re-exports them; pandect no longer names incipit for ids.

- **D76. chartulary takes uuid's v4 and js features, and no strum (Mark, 2026-11-09):** D49's
  fork. numen's definitions need `strum` for one derive and uuid's `v4` for random ids, neither
  of which chartulary has. Ruling: "uuid features, no strum (Recommended)". chartulary's
  existing uuid gains `v4` (native) and `js` (wasm), and the derive becomes a hand-written
  `iter()` of the same signature. Outcome: applies D49.

  Links: area The stack · draws on engine-split D49 · plans engine-split P2 · summary chartulary widens uuid's features for field ids and hand-writes the one iteration strum provided.

- **D77. D43's host types split by job (Mark, 2026-11-09):** P4 F2. Nothing outside pandect
  uses `WorkerKind`, `SessionPolicy`, `session_service_runner` or `engine_profile_store`.
  Ruling: "Split by job (Recommended)". The runner, `WorkerKind` and `SessionPolicy` go to a
  `mere-resident` module. `engine_profile_store` and its `EngineProfileBinding` go to
  `mere-fetch`, beside the fetch service's per-engine site data. Outcome: applies D43.

  Links: area The stack · draws on engine-split D43 · plans engine-split P4 · summary The session service runner and its types go to the resident; the engine profile store goes to mere-fetch.

- **D78. ViewIntent lives in incipit behind a view feature (Mark, 2026-11-09):** P4 F3, for
  D44. `ViewIntent` and `view_intent_store` (602 lines) name incipit's `FoldRecord`, sceno's
  `LinkKey` and hest's `CommandChoices`, and crates below the port use them. Ruling: "incipit
  `view` feature (Recommended)". They move to incipit behind a `view` feature that carries
  sceno and hest, and pandect drops those two edges. Outcome: applies D44 and D8.

  Links: area The stack · draws on engine-split D44, engine-split D8 · plans engine-split P4 · summary ViewIntent and its store are incipit's view feature; pandect stops naming sceno and hest.

- **D79. The settings theme is stored opaque, with the same bytes (Mark, 2026-11-09):** P4 F5,
  for D60. `ApplicationSettings` held `tabard::ThemeChoice`, and its only outside consumer is
  Turnstone. Ruling: "Opaque theme, same bytes (Recommended)". The store stays in pandect and
  holds the theme as a plain id, mode key and fonts with identical serialization. Turnstone
  converts to `ThemeChoice` at its edge. Outcome: applies D60.

  Links: area The stack · draws on engine-split D60 · plans engine-split P4 · summary pandect stores the theme as plain values; Turnstone converts to tabard's type.

- **D80. subgraph moves into mere-view with query_view, now (Mark, 2026-11-09):** D54's
  premise was wrong. `query_view` uses no SPARQL itself, but `QueryViewSpec::members` calls
  `mere::subgraph::try_derive_members`, which evaluates saved SPARQL through linked-data's
  `query` feature. Offered deferral to slice 3, moving subgraph now, or moving the module with
  the `mere` edge kept. Ruling: "Move subgraph now", over the recommended deferral. `subgraph`
  (556 lines with tests) moves into mere-view with `query_view`, and mere-view takes
  linked-data's `query` directly and drops `mere`. Outcome: refines D54.

  Links: area The stack · amends engine-split D54 · draws on engine-split D58 · plans engine-split P3 · summary subgraph derivation and query_view both live in mere-view, which names linked-data's query directly and not the mere facade.

- **D81. carriage and receipts become resident code (Mark, 2026-11-09):** D67's F11.
  `carriage` (608 lines) has no app consumer, and `receipts` (1,637) says "authoring is the
  resident host's alone". Ruling: "Resident sync/ (Recommended)". Both move into
  mere-resident's `sync/`, beside `carriage_host`; the key-lane plan's later changes land
  there. Outcome: applies D67.

  Links: area The stack · draws on engine-split D67 · plans engine-split P3 · summary carriage and receipts move from the app into the resident's sync module.

- **D82. The resident's MCP test moves to Turnstone with graphshell-mcp (Mark, 2026-11-09):**
  D67's F10. mere-resident names `graphshell-mcp` as a dev dependency for one test, and D23
  sends that crate to Turnstone. Ruling: "Port to the MCP crate's home (Recommended)". The test
  becomes a Turnstone consumer test over the resident's test-fixtures export. Outcome: applies
  D23 and cycle-breaks D6.

  Links: area The stack · draws on engine-split D23, engine-split D67 · plans engine-split P3 · summary The MCP test over the resident lives in Turnstone beside graphshell-mcp.

- **D83. The dissolve work is P3's slice 2 (Mark, 2026-11-09):** D67's F9. The resident split
  plan moves different pieces in the other direction and does not mention the app link.
  Ruling: "Engine split P3, slice 2 (Recommended)". The steps S1 to S6 are written under P3,
  and the resident split plan's constraint on `graphshell::` types notes that slice 2 removes
  those paths. Outcome: applies D67.

  Links: area The stack · draws on engine-split D67 · plans engine-split P3 · summary The dissolution of the app's linked modules is written and tracked as P3 slice 2.

- **D84. slot_guard moves into catchment (Mark, 2026-11-09):** P4 F6. `slot_guard` (170 lines,
  compare-and-replace over a muniment slot) is used only by four Graphshell port files. Offered
  leaving it in pandect until P3, catchment, or Eidetic's muniment. Ruling: "Move to
  catchment", over the recommended wait. It sits behind catchment's `store` feature (D85).
  Outcome: applies the P0 audit's placement.

  Links: area The stack · draws on engine-split D9 · plans engine-split P4 · summary slot_guard is catchment's, behind its store feature.

- **D85. catchment's default is ids only; the reservoir sits behind a store feature (Mark,
  2026-11-09):** D75 landed (`b67021f0c`) and, measured, took incipit's default from serde and
  uuid to 168 crates: catchment brings eidetic, muniment, dramatis.git's personae and sporran,
  and their crypto. The cost put to Mark for D75 had understated it. incipit is published and
  catchment is not, and D8 keeps the ids "behind a minimal default feature". Offered gating
  catchment, the ids in Eidetic, the ids back in incipit, or accepting the weight. Ruling:
  "Gate catchment (Recommended)". catchment's default holds `SessionId` and `GraphId` over
  serde and uuid. The catalog, store, sealing and custody sit behind `store`, which pandect and
  the resident enable. catchment publishes before incipit's next release. Outcome: refines
  D75; restores D8's minimal default.

  Links: area The stack · amends engine-split D75 · draws on engine-split D8 · plans engine-split P4 · summary catchment's default feature is the ids alone; the reservoir, sealing and custody are its store feature; incipit's default stays light.

- **D86. live_view moves to graphshell-host (Mark, 2026-11-09):** P4 F7. `pandect::live_view` (431
  lines) embeds `ViewIntent` in a persisted `LiveViewRecord` and validates its folds, and has no
  consumer in any repository. While it stayed, pandect still named incipit's view feature, sceno
  and hest. Offered graphshell-host, retirement, an opaque payload in pandect, or incipit's view
  feature. Ruling: "graphshell-host feature (Recommended)". It moves to the host side behind a
  feature, where the P0 audit placed it, and is kept under D39. Outcome: applies D44, D60 and D78.

  Links: area The stack · draws on engine-split D44, engine-split D78, engine-split D39 · plans engine-split P4 · summary live_view is a graphshell-host feature; pandect no longer names incipit's view feature, sceno or hest.

- **D87. The retention passes are eidetic::memory (Mark, 2026-11-09):** D45's placement. Eidetic
  already has `eidetic::retention`, a different subject (owner-scoped retained copies with custody
  and quota; it never evicts). The moved code classifies short-term and long-term records, drops
  cached content and purges tombstones. Offered submodules of `retention`, a new `memory` module,
  or another name. Ruling: "eidetic::memory (Recommended)". The modules are
  `memory::{levels, forgetting, retirement}` behind a `memory` feature that needs `content_store`
  and `deleted` and is part of the default-on `product`. Outcome: applies D45 and D50's one feature
  per module.

  Links: area The stack · draws on engine-split D45, engine-split D50 · plans engine-split P4 · summary Memory levels, forgetting and retirement live in eidetic::memory behind a memory feature; eidetic::retention stays the custody module.

- **D88. The whole of coop moves to graphshell-host (Mark, 2026-11-09):** Slice 2's S1 sent
  "`coop`'s owner side" to `graphshell-host`. The S1 lane found no separable owner side. Of
  coop's 1,508 non-test lines, the shared types (`Data`, `Edit`, `Operation`) and `Owner` sit
  together in `mod.rs` (702), `network.rs` (536) mixes the owner's `host` with a 207-line
  `Guest`, and one 527-line test file shares a fixture across all of it. The app uses the owner
  too (`graphshell_coop` calls `Owner::open`), and the resident uses `Owner`, `control` and
  `network`. Offered the whole module, a split leaving `Guest` in the app, or a crate of its
  own. Ruling: "Whole coop to graphshell-host (Recommended)". All of `coop/` moves behind a
  `coop` feature of `graphshell-host`, and the app and the resident both import it from there.
  Outcome: refines S1's coop line; applies D67.

  Links: area The stack · draws on engine-split D67 · plans engine-split P3 · summary All of coop, guest and shared tests included, lives in graphshell-host behind a coop feature.

- **D89. The provenance tooling label is the caller's (Mark, 2026-11-09):** S2 moved `access`
  to pandect as it was (D69). It stamps stored records with a tooling label built from the
  crate version, `graphshell/{version}` and `graphshell-access/{version}`, so new records read
  `graphshell/0.2.0` (pandect's version) where they read `graphshell/0.0.2`. Schema ids are
  unchanged. Offered the caller passing it, relabelling to `pandect/`, or leaving it. Ruling:
  "Caller passes it (Recommended)". pandect takes the tooling string as an argument, and the
  app and the resident each name themselves and their own version. Outcome: new; applies D69.

  Links: area The stack · draws on engine-split D69 · plans engine-split P3 · summary pandect's access takes the provenance tooling label from its caller; the app and the resident each name themselves.

- **D90. The block pane keeps one undo journal (Mark, 2026-11-09):** D73 took `input()` and
  `input_mut()` off `BlockEditor`, so the pane owns its text widget. The lane landed the
  widget's Ctrl+Z on the widget's own history, apart from the editor's journal: that history
  resets when the editor changes the text, and the Undo button takes back one flush of typing
  per step. Offered one shared journal, keeping it as landed, or a headed look first. Ruling:
  "One shared journal (Recommended)". Ctrl+Z in the widget goes to the editor as an undo
  message, the widget's local history is not used, and a coalesced run of typing is one step
  as before. Outcome: refines D73.

  Links: area The stack · draws on engine-split D73 · plans engine-split P3 · summary The block pane's widget sends undo and redo to the editor; the editor's journal is the only history.

- **D91. The goal surface's provider, facts and door are a graphshell-host feature (Mark,
  2026-11-09):** D71 sent them to the resident. The lane found the app's viewer uses all three:
  `GoalSurface` holds `RetainedPages`, `suggest.rs` (326 lines) uses `GraphFacts` and
  `RetainedPages`, the web tree uses `Origin`, and `graphshell-mere` calls `door::from_wire`.
  In the resident they would make the app depend on the resident. Offered a graphshell-host
  feature, a crate of its own, or splitting the viewer out to reach pages over the door.
  Ruling: "graphshell-host feature (Recommended)". `provider`, `facts`, `door` and the fixture
  (about 800 lines) become a `goal-surface` feature of `graphshell-host`, below both the app and
  the resident; the viewer stays in the app and `kept_text` stays in Eidetic. Outcome: refines
  D71; applies D67.

  Links: area The stack · draws on engine-split D67, engine-split D71 · plans engine-split P3 · summary The goal surface's provider, facts and door live in graphshell-host behind a goal-surface feature, not in the resident.

- **D92. receipt_ingest moves to the resident with receipts (Mark, 2026-11-09):** D81 sent
  `receipts` to the resident's `sync/`. The lane found one app user that is not a test: the
  `receipt_ingest` bin (151 lines, `personal-sync`), the CLI `remote-receipt.ps1` calls to write
  receipts into the inbox. Offered both to the resident, `receipts` to pandect with the bin
  staying in the app, or retiring the bin. Ruling: "Both to the resident (Recommended)".
  `receipts` moves as D81 ruled, `receipt_ingest` becomes a resident bin beside it, and the
  script is repointed. Outcome: applies D81.

  Links: area The stack · draws on engine-split D81 · plans engine-split P3 · summary The receipt_ingest CLI is a resident bin beside receipts; receipt authoring stays in one place.

- **D93. The app's methods on MereHost become extension traits (Mark, 2026-11-10):** S3 moved
  `handlers` and `session_item` and stopped at `MereHost`. The app adds methods directly to it:
  14 in `product.rs` and 4 in `capture.rs`, called at 172 sites in 19 files, and Rust forbids
  that across crates. D70 keeps `product` in the app. The methods use four private primitives
  (`mutate_product_graph`, `set_facet`, `edit_candidate`, `commit_candidate`) and one private
  field. Offered extension traits in the app, free functions, or moving the methods down.
  Ruling: "Extension traits in the app (Recommended)". The app defines `ProductHost` and
  `CaptureHost`, implemented for graphshell-host's `MereHost`; call sites keep their shape and
  gain a `use`. The four primitives become `MereHost`'s public mutation interface. Outcome:
  new; applies D68 and D70.

  Links: area The stack · draws on engine-split D68, engine-split D70 · plans engine-split P3 · summary The app's product and capture methods on MereHost are extension traits over its public mutation primitives.

- **D94. The alembic workshop methods stay in the app (Mark, 2026-11-10):** `mere_host_alembic.rs`
  (519 lines, feature `alembic-workshop`) is 10 more methods on `MereHost` over athanor's
  workshop types, reading four private fields at 9 places. Only the app's `alembic_workshop`
  calls it; the resident does not. Offered staying in the app or moving with `MereHost` behind a
  graphshell-host feature that would name athanor and servitor. Ruling: "Stays in the app
  (Recommended)". It becomes app code over `MereHost` the way D93's methods do, reading the
  four fields through public accessors; graphshell-host gains no edge to athanor. Outcome:
  applies D93.

  Links: area The stack · draws on engine-split D68, engine-split D93 · plans engine-split P3 · summary The workshop methods on MereHost stay in the app as an extension over public accessors; graphshell-host names no athanor crate.

- **D95. The block adapter contract is a crate of its own (Mark, 2026-11-10):** D72 moved
  `GuestAdapter` and `GuestEngine` to "an app-agnostic crate". The lane found they implement
  the app's `BlockAdapter` trait and speak about 260 lines of its types (`Claim`, `Command`,
  `Field`, `Row`, `BlockInput`, `RunResult`, `ViewAsk`, `GuestView`), which need only sceno and
  vector-sheet, so the trait and types move with them. Offered a new crate or `block-host`.
  Ruling: "A new block-adapter crate (Recommended)". Trait, types and `GuestAdapter` live in
  `block-adapter`, over `block-host` and sceno; `block-host` stays a bare WIT host. Outcome:
  refines D72.

  Links: area The stack · draws on engine-split D72 · plans engine-split P3 · summary BlockAdapter, its types and GuestAdapter live in a block-adapter crate; block-host stays a bare WIT host.

- **D96. GuestAdapter::attach takes bytes and grants from its caller (Mark, 2026-11-10):**
  `attach` took the app's `CapsuleMount`, which cannot move down. Offered the caller passing
  bytes and grants, or a small review type moving with the adapter. Ruling: "Caller passes
  bytes and grants (Recommended)". The app reviews through `CapsuleMount` and Woodshed's test
  through Eidetic's `verify_pack`; the hash and `power:block-adapter` checks are the caller's.
  Outcome: applies D95.

  Links: area The stack · draws on engine-split D95 · plans engine-split P3 · summary attach takes component bytes and the granted powers; pack review is the caller's.

- **D97. The undo and paint checks stay with the app (Mark, 2026-11-10):** Without the app,
  Woodshed's conformance test keeps the claim, change-map and view-region checks and loses two
  that need app types: one undo restoring the document byte for byte (`Document`, `Preview`),
  and each view building a `SheetLeaf`. Offered an app-side test, dropping them, or a
  text-splice check. Ruling: "App-side test in Mere keeps them (Recommended)". They move to a
  test in the app's `graphshell-blocks` crate and travel with the app to Turnstone; Woodshed's
  test proves the wire. Outcome: applies D72.

  Links: area The stack · draws on engine-split D72 · plans engine-split P3 · summary Woodshed's test proves the block-guest wire; the document-undo and paint checks are an app-side test.

- **D98. gloss and glossary go to mere-view (Mark, 2026-11-10):** Slice 3's assessment found the
  facade at 3,522 lines. D58 sends `navigation`, `trail` and `roster` (2,206) to incipit; five
  modules had no ruled home. `gloss` (458 lines: outline snapshot, minimap geometry, the
  document outline into uxtree) needs pictograph, inker, tabard, netrender and accesskit;
  `glossary` (362: graph digests) needs only the kernel. Nothing outside the facade names
  `gloss`, and only `gloss` names `glossary`. Offered both to mere-view, splitting them, or
  retiring both. Ruling: "Both to mere-view (Recommended)", behind a `gloss` feature.
  Outcome: applies D58 and D54.

  Links: area The stack · draws on engine-split D54, engine-split D58 · plans engine-split P3 · summary gloss and glossary live in mere-view behind a gloss feature.

- **D99. coupling_edit goes to graphshell-host (Mark, 2026-11-10):** `coupling_edit` (208 lines)
  drafts one coupling's authored strength; "Writing the candidate is the host's". Its users
  are graphshell-host's `mere_host_coupling`, the one place graphshell-host names the facade,
  and two files in the app's web tree. Offered graphshell-host or incipit. Ruling:
  "graphshell-host (Recommended)", behind `mere-host`. Outcome: applies D58 and D68.

  Links: area The stack · draws on engine-split D58, engine-split D68 · plans engine-split P3 · summary The coupling strength draft lives in graphshell-host behind mere-host.

- **D100. clip is a graphshell-host feature (Mark, 2026-11-10):** `clip` (127 lines) records the
  graph relation for a clip gathered by Fleece; it needs the kernel, incipit and Fleece, and
  nothing calls it. Offered a graphshell-host feature, incipit, or retiring it. Ruling:
  "graphshell-host feature (Recommended)": a `clip` feature beside the goal surface.
  Outcome: applies D58.

  Links: area The stack · draws on engine-split D58, engine-split D91 · plans engine-split P3 · summary Graph insertion for Fleece clips is a clip feature of graphshell-host.

- **D101. routing goes to Turnstone (Mark, 2026-11-10):** `routing` (110 lines) is the
  app-flavoured routing vocabulary over Inker's host-neutral policy; its one code user is
  Turnstone's `standard_route_policy`. Offered Turnstone, graphshell-host or mere-fetch.
  Ruling: "Turnstone (Recommended)". Outcome: applies D58.

  Links: area The stack · draws on engine-split D58 · plans engine-split P3 · summary The app-flavoured route ids live in Turnstone, their one user.

- **D102. Slice 4 is one step (Mark, 2026-11-11):** The slice 4 assessment (Mere `42f5a2f4f`;
  evidence in `Code/testing/engine-split/slice4_assessment.md`) found 41 of Mere's 46 workspace
  crates leave, 452,687 source lines, and 5 stay (`mere-kernel`, `mere-rdf`, `catchment`,
  `pandect`, `mere-facts`, 93,911 lines). No staying crate depends on a leaving one. The move
  order is dependents first, so the reference app (96,423 lines with its sub-crates) leaves
  before or with the toolkit. Offered the app to Turnstone first, everything in one step, or
  the app parked in Graphshell. Ruling: "Everything in one step", over the recommended two
  landings. The toolkit's 33 crates and 13 layers: "One step for the toolkit (Recommended)".
  The app goes to Turnstone and the toolkit to Graphshell in one cutover; the 151 rows in 7
  consumer repos are re-addressed and their 20 lock roots relocked once. Outcome: new; applies
  D23 and D66.

  Links: area The stack · draws on engine-split D23, engine-split D66 · plans engine-split P3 · summary Slice 4 moves the app to Turnstone and the toolkit to Graphshell in one cutover, with consumers re-addressed once.

- **D103. The canvas fold comes first, in Mere (Mark, 2026-11-11):** `pictograph` is still
  71,819 lines; D38's fold of the canvas and signals into `mere-cartography` (5,404 lines) had
  not happened, and iconography D1 sends the faces-only crate to the emblem repository. Offered
  moving pictograph whole and folding later, folding first in Mere, or leaving it in Mere.
  Ruling: "Fold the canvas first, in Mere", over the recommended fold-later. On sequencing
  against the iconography session, which had committed to pictograph 14 times since
  2026-11-09: "it's paused". The fold runs now, before anything moves. Outcome: applies D38.

  Links: area The stack · draws on engine-split D13, engine-split D38 · plans engine-split P3 · summary The canvas and signals fold into mere-cartography in Mere before slice 4's move; pictograph leaves as faces only.

- **D104. The four unassigned crates go by what they are (Mark, 2026-11-11):** The plan named no
  home for `graphshell-door`, `block-adapter`, `graphshell-mere` and `graphshell-dramatis-pane`
  (8,561 lines). Ruling: "By what they are (Recommended)". `graphshell-door` and
  `block-adapter` are libraries below the app and go to Graphshell's `host/`; `graphshell-mere`
  and `graphshell-dramatis-pane` are app pieces and go to Turnstone with the app. Outcome:
  applies D36.

  Links: area The stack · draws on engine-split D36 · plans engine-split P3 · summary graphshell-door and block-adapter go to Graphshell; graphshell-mere and graphshell-dramatis-pane go to Turnstone.

- **D105. The kernel's hest edge is removed (Mark, 2026-11-11):** `mere-kernel` names `hest`
  from Graphshell's contract root. D35 makes that acyclic, but P3's done-condition says "no
  Mere crate depending back". Offered keeping it and rewording the condition, or removing it.
  Ruling: "Remove the edge". The edge is one module, `kernel::actions` (207 lines and a
  39-line test): `ActionId`, "the typed form of `hest`'s catalogue". No Mere crate outside the
  kernel names `ActionId`; six Graphshell files do. The module moves to `hest`, beside the
  catalogue it types, and the kernel drops its `hest` row. Outcome: amends D59, which moved no
  kernel code in P3, by this one module.

  Links: area The stack · amends engine-split D59 · draws on engine-split D35 · plans engine-split P3 · summary ActionId moves from the kernel to hest; mere-kernel names nothing in graphshell.git.

- **D106. Slice 4 moves with history (Mark, 2026-11-11):** Slice 1 imported its five crates with
  history (filter-repo, then a merge of unrelated histories). Offered the same for slice 4's 41
  crates, or a copy at the tip. Ruling: "With history (Recommended)". The size the history
  adds to Graphshell and Turnstone is reported before pushing. Outcome: applies slice 1's
  method.

  Links: area The stack · plans engine-split P3 · summary The toolkit and the app move with their git history, as slice 1 did.

- **D107. Graphshell's design docs are set up in slice 4 (Mark, 2026-11-11):** Graphshell has no
  `design_docs/` and no `DOC_POLICY.md`; Mere's policy moves docs with their code. Offered
  leaving design docs in Mere this slice, or setting up Graphshell's now. Ruling: "Set up
  Graphshell's docs now", over the recommended deferral. Graphshell gets `design_docs/` and the
  canonical `DOC_POLICY.md` core, and the host layer's plans and briefs move with the code.
  Which documents are the host's is sorted as a list and put back before any move. Outcome:
  new.

  Links: area The stack · plans engine-split P3 · summary Graphshell gets design_docs and the canonical DOC_POLICY core in slice 4, and the host layer's plans move with the code.

- **D108. flat_icon stays in pictograph and becomes public (Mark, 2026-11-11):** The fold lane
  measured the dividing line before moving anything. `flat_icon` (365 lines: lowering an icon
  to paint-list commands, and the wash added this week) is private to pictograph and used by
  the canvas, the icon pack and `SymbolImage`. The pack and `SymbolImage` stay, and pictograph
  may not depend on cartography, so it cannot move with the canvas. Offered making it public in
  pictograph, splitting the wash off to cartography, or two copies. Ruling: "Stays in
  pictograph, made public (Recommended)", behind a `paint-list` feature that the pack enables
  and cartography's canvas forwards. `palette_from_rgba` and three backdrop constants the
  canvas reads become public with it. Outcome: refines D38.

  Links: area The stack · draws on engine-split D38, engine-split D103 · plans engine-split P3 · summary flat_icon is a public pictograph module behind a paint-list feature; the canvas in cartography uses it from there.

- **D109. SymbolImage stays with the faces (Mark, 2026-11-11):** `symbols::SymbolImage` (48
  lines) sat behind pictograph's `canvas` feature only for genet-livery's `VectorImage` and
  `flat_icon`; it never uses the canvas, and its one user is the app's web tree. Offered a new
  pictograph feature or moving it with the canvas. Ruling: "Stays in pictograph, new feature
  (Recommended)": a `livery` feature, forwarded by cartography's canvas so the app's manifest
  does not change. Outcome: refines D38.

  Links: area The stack · draws on engine-split D38 · plans engine-split P3 · summary SymbolImage stays in pictograph behind a livery feature.

- **D110. Which design docs move to Graphshell (Mark, 2026-11-11):** The docs sort (evidence in
  `Code/testing/engine-split/slice4_docs_sort.md`, Mere `0c4f551d6`) classed Mere's 227 active
  documents: 39 plainly the host's (11,674 lines), 4 mixed, 50 unsure. Asked which set moves:
  "Rule the 54 uncertain ones first". Ruled in six groups. To Graphshell, each "Graphshell
  (Recommended)": the 9 UI-model designs in `mere_docs/design` (pane UX, gloss navigator, roster
  and frame taxonomy, subgraph derivation, scope model, swatch, node card, one state N windows,
  pool); the 15 resident, door, pairing and route documents (device pairing, family update
  resident, resident inference, app projection offers, native confirmation, resident split, key
  lane, resident host design, remote mere route spec and admission, transport agnosticism,
  delegation petition, session merge-in, interaction model spine, one-node facets layer map);
  and the 10 canvas dynamics and physics documents (node body and face model, dynamics grammar
  plan and brief, graph behaviours, graph view curation, illume text lexer, physics catalog,
  arrangement and dynamics, orrery physics environments, graph projections research). Staying
  in Mere: the four mixed plans, "Stay in Mere whole (Recommended)" (ownership repair, Alembic
  implementation, stack lift, capability door); the stack-wide records, "Stay in Mere as family
  record (Recommended)" (ambiance, GUI catalog, projection scenes brief, Turnstone census,
  application experience brief and plan, MCP-native graph, ranged fetch); and the product and
  workspace research, "Stay in Mere (Recommended)". 73 documents move. Outcome: applies D107.

  Links: area The stack · draws on engine-split D107 · plans engine-split P3 · summary 73 documents move to Graphshell: the 39 host documents, the UI-model designs, the resident and route documents and the canvas dynamics documents; mixed plans, stack-wide records and research stay in Mere.

- **D111. Graphshell's docs get responsa and line-ceiling; the archive stays; the docs move
  before the code (Mark, 2026-11-11):** Three rulings on the mechanics. Tooling: "responsa and
  line-ceiling hooks (Recommended)": Graphshell gets a pre-commit config and its own generated
  `decisions.toml`; the moved decisions leave Mere's manifest and other repos cite them as
  `graphshell:<key>`. History: "Stay in Mere as history (Recommended)": the 139 host-leaning
  archived files stay, cited across repos by path. Timing, offered with the cutover or before
  it: "Now, before the code", over the recommended single repointing. The documents' path
  citations into moved crates are repointed again at U4. Outcome: applies D107.

  Links: area The stack · draws on engine-split D107, engine-split D110 · plans engine-split P3 · summary Graphshell runs responsa and line-ceiling with its own manifest; archived host documents stay in Mere; the documents move ahead of the code.

- **D112. The moved documents are reviewed after the code (Mark, 2026-11-11):** After D110, on the
  73 documents: "I bet some of that is irrelevant now or should be refactored/rewritten" and
  "But, after the code". Asked whether the move waits too, he chose the former of two: move now
  as they are, review after the cutover. The documents moved verbatim (Graphshell `7e34fec0`,
  Mere `dbb505336`); the relevance review and rewrites follow U4. The area root
  `graphshell_docs/` is kept: "Keep graphshell_docs/ (Recommended)". Outcome: applies D110.

  Links: area The stack · draws on engine-split D110 · plans engine-split P3 · summary The 73 documents moved verbatim; their relevance review and rewrites come after the code cutover; graphshell_docs/ stays the area root.

- **D113. What the cutover carries besides code (Mark, 2026-11-11):** Four rulings on U4's edges.
  Hooks: "Carry all of Mere's hooks (Recommended)": clippy, the clippy query hook and cargo
  deny come to Graphshell's two roots with `deny.toml` and the lint tables. App documents:
  "To Turnstone with the app, in U4 (Recommended)" for the three app-only documents. Graphshell's
  README and its `docs/2026-11-06_cut_over.md`: "At the cutover (Recommended)"; the README is
  rewritten against the real tree and the note moves into `design_docs`. The headed check that
  P3's done-condition asks for: "Once, after the cutover (Recommended)", in U6, covering
  slices 2 to 4 together. Outcome: applies D102.

  Links: area The stack · draws on engine-split D102 · plans engine-split P3 · summary Graphshell takes all of Mere's hooks at the cutover; the app's three documents go to Turnstone; Graphshell's README is rewritten then; one headed pass follows in U6.

- **D114. athanor goes to Distillery; Moot's code stays a host port (Mark, 2026-11-11):** Two
  corrections to slice 4's move set. `ports/distillery` is one package, `athanor` (6,076 lines,
  holding the folded `mere-alembic` under D56); the slice 4 assessment classed it as toolkit,
  but the Distillery extraction plan's D20 sends the workshop core to Distillery. Ruling:
  "Distillery, as extraction D20 said". The U4 dry run measures whether that makes a cycle
  between Distillery's root and Graphshell's `host/` root; if it does, that comes back as a
  fork. Moot: the four Moot product documents go to Gemot ("Gemot"); shown that `mere-moot` is
  5,776 lines with 643 touching the toolkit, and that in Gemot it would grow Gemot's build from
  616 to about 1,009 packages and risk a cycle through the resident's site rows, the code:
  "Graphshell, as D55 ruled (Recommended)". Outcome: refines D104; applies D55.

  Links: area The stack · draws on engine-split D55, engine-split D56, engine-split D104 · plans engine-split P3 · summary athanor leaves for the Distillery repository at the cutover; mere-moot stays a host port in Graphshell and only Moot's product documents go to Gemot.

- **D115. D52 waits for Graphshell; three set-asides start now (Mark, 2026-11-11):** D52's merge
  of `block-host` and `authority-host` into `app-host`: "After the cutover, in Graphshell
  (Recommended)". D64, the D53 brief and the move of Distillery's plans: "All three now". D64
  landed in Murm (`6d354536e89`: `murm-ocapn`'s `native` feature); the D53 brief is in
  graphshell.git; Distillery's documents are moving (D116). Also ruled: the app's dead
  `p2panda-store` row is pruned before the move, "Prune p2panda-store only (Recommended)", and
  Cleromancy's two tests that call the kernel's private `facets_mut()` are repointed, "Fix them
  now (Recommended)". Outcome: applies D52, D53, D64.

  Links: area The stack · draws on engine-split D52, engine-split D53, engine-split D64 · plans engine-split P3 · summary D52 is done in Graphshell after the cutover; D64, the uxtree brief and the Distillery document move run beside slice 4.

- **D116. Ten documents move to Distillery, and a repo with rulings runs responsa (Mark,
  2026-11-11):** The Distillery docs sort (`Code/testing/engine-split/distillery_docs_sort.md`)
  found 3 documents plainly Distillery's, 2 mixed and 5 unsure. The three: "Move all three now
  (Recommended)". The extraction plan, with 21 indexed decisions, offered staying, moving or
  archiving: "2, they all should get responsa if they have docs, right?", so it moves whole and
  Distillery adopts responsa and a manifest, cited from Mere as `distillery:<key>`. The six
  remaining uncertain documents: "Move to Distillery". The Alembic implementation plan stays in
  Mere under D110. How far the responsa rule goes: "Every repo that records rulings, after
  slice 4 (Recommended)"; a sweep lists each repo whose docs hold decision headings, with
  counts, before any hook is added. Outcome: new.

  Links: area The stack · plans engine-split P3 · summary Ten Distillery documents, the extraction plan among them, move to distillery.git with responsa; after slice 4 every repo that records rulings gets the hook and a manifest.

- **D117. athanor sits in its own workspace root in Distillery (Mark, 2026-11-11):** The U4 dry run
  (`Code/testing/engine-split/slice4_u4_dryrun.md`; scratch Graphshell, emblem and a five-crate
  Mere all build) found that D114 makes a cycle the checker would fail. Distillery names
  Graphshell's `host/` because athanor's `workshop-native` feature names `cambium-desktop` (2
  use lines); `host/` names Distillery because `mere-resident` names `distillery`, `mere-mesh`
  and `esp`, and `mere-cartography` names `esp`. Offered a nested root, moving `workshop-native`
  out, athanor to Graphshell after all, or an allowlist entry. Ruling: "athanor in its own root
  in Distillery (Recommended)", the device Graphshell uses for `host/`. Distillery's main root
  names no host crate. The dry run confirms how the checker classifies a nested root before the
  cutover relies on it. Outcome: refines D114; applies D35.

  Links: area The stack · draws on engine-split D35, engine-split D114 · plans engine-split P3 · summary athanor is a nested workspace root inside the Distillery repository, so Distillery's main root and Graphshell's host root do not name each other.

- **D118. How much history travels, and emblem's shape (Mark, 2026-11-11):** The import tool cuts
  history at a crate's last rename: with current paths Graphshell gains 1,043 commits (about
  13 MiB) and `mere-resident` loses its months as `ports/djinn`; with the old paths, 1,402
  commits. For pictograph, the whole directory is 297 commits and ten times emblem's size,
  because it holds the deleted canvas; current files only is 46 commits and 121 KiB. Ruling:
  "Old paths for the toolkit; current files for pictograph (Recommended)". The canvas's history
  travels to Graphshell with `mere-cartography`. Emblem: "crates/pictograph, and a tracked lock
  (Recommended)"; emblem starts tracking `Cargo.lock` so its gates run `--locked`. Outcome:
  refines D106.

  Links: area The stack · draws on engine-split D106 · plans engine-split P3 · summary The toolkit moves with history including pre-rename paths; pictograph moves to emblem's crates/pictograph with only its current files' history; emblem tracks a lock.

- **D119. The cutover's loose ends (Mark, 2026-11-11):** Six rulings on the dry run's smaller forks.
  Unowned leftovers in Mere (probes, fixtures that already do not build, the coop relay server,
  retired patch crates, the resident's run scripts): "Follow the nearest user; delete what does
  not build", over the recommended item-by-item round. The four toolkit files over the line
  ceiling with no exception: "Exceptions now, splits after (Recommended)". Path citations in
  the moved documents (107 in 28 Graphshell documents): "Repoint paths at the cutover
  (Recommended)"; a path string is not a rewrite under D112. The backdrop studies read by both
  the canvas and the app: "With the canvas in Graphshell (Recommended)". The resident test that
  checks the app's committed `identity_cards.json`: shown that the file is the resident's own
  projection, "The app builds it live from the resident (Recommended)"; the resident exports
  the builder under `test-fixtures` and the file and its drift check go. Consumers that still
  use pictograph's removed canvas features (Cleromancy 8 lines, Isocosm 3, Knot 13, Woodshed 13,
  Turnstone 149): "In U5, with re-addressing (Recommended)". Taken without a question, as
  having one answer: only used patch rows are carried, consumers relock in strict order with
  Turnstone last, and Graphshell's toolchain file gains `wasm32-wasip2`. Outcome: applies D102,
  D111, D112.

  Links: area The stack · draws on engine-split D102, engine-split D111, engine-split D112 · plans engine-split P3 · summary Leftovers follow their nearest user or are deleted; ceiling exceptions now and splits later; document paths repointed at the cutover; backdrops with the canvas; the app builds the identity cards from the resident; consumers repoint to cartography in U5.

- **D120. The app in Turnstone (Mark, 2026-11-11):** The app dry run (`slice4_u4_dryrun.md`, section
  "App lane") built scratch Turnstone with the app: 297 and 320 lib tests and 585 test attributes
  match Mere. Four rulings. Receipts: the app's history is 1,234 commits; with its receipt
  directories Turnstone grows by 128 MiB, without them by 7.4 MiB, and Turnstone has ruled since
  2026-11-02 that receipts leave the repo: "No; they stay in Mere's history (Recommended)".
  Name: the package is `graphshell` while D23 says the name stops meaning an application:
  "Rename after the cutover (Recommended)"; it moves as `graphshell` and is renamed in Turnstone
  afterwards, the name chosen then. Placement: "Mirror Mere's subpaths (Recommended)",
  `ports/graphshell` and `crates/graphshell/graphshell-mcp`, as rehearsed. Hooks: "The same set
  as Graphshell (Recommended)"; workspace clippy, cargo deny and responsa. Outcome: applies D23,
  D113.

  Links: area The stack · draws on engine-split D23, engine-split D113 · plans engine-split P3 · summary The app moves to Turnstone at ports/graphshell without its receipts, keeps the package name until a later rename, and Turnstone runs the same hooks as Graphshell.

- **D121. Order, fixtures and the last leftovers (Mark, 2026-11-11):** Order: the app lane needed six
  bridge patch rows because Knot and Woodshed still name leaving crates from mere.git, and found
  Inker is an eighth consumer the earlier count missed: "Strict order, no bridge (Recommended)".
  Graphshell, emblem and Distillery are pushed; Mere deletes the moved crates; Inker, Cleromancy,
  Knot, Woodshed, Isocosm, mer3ly and Murm's signalman-desktop are re-addressed and relocked;
  Turnstone goes last and receives the app in that step. Cross-repo fixture reads (the blocks
  test loading block-host's fixture guest by path; Moot's capsule-library scripts reading app
  files): "The owner crate exposes them (Recommended)"; no path points into another repo.
  athanor's history: "With former paths, like the toolkit (Recommended)". The two probes that
  build but have no user, `murm-direct-phy` and `muniment-opfs-probe`: "To their subjects' repos
  (Recommended)", Murm and Eidetic. Outcome: applies D118, D119.

  Links: area The stack · draws on engine-split D118, engine-split D119 · plans engine-split P3 · summary Consumers relock in strict order with Turnstone last and no bridge rows; fixtures are exposed by their owner crates; athanor moves with former-path history; the two unused probes go to Murm and Eidetic.

- **D122. Three forks from the final rehearsal (Mark, 2026-11-11):** The final rehearsal
  (`Code/testing/engine-split/slice4_u4_final.md`) built push-ready branches for Graphshell,
  emblem, Distillery and Mere with every gate green, and raised three forks. `mere-moot` carries
  its own receipts, 94 files and 6.8 MB under `ports/moot/docs/receipts`: "Stay in Mere's history
  (Recommended)", the rule D120 set for the app's receipts; they are left out of Graphshell's
  history as well as its tree. The Turnstone half of Moot's capsule-library check hashes four
  toolkit sources that now live in Graphshell; offered the digests written into the site, cargo
  metadata, a checkout argument, or dropping the hashes: "Graphshell writes the digests into the
  site (Recommended)", so no path points into another repo. Graphshell's cut-over note, archived
  or live: "Live, in technical_architecture (Recommended)". Outcome: applies D113, D120, D121.

  Links: area The stack · draws on engine-split D113, engine-split D120, engine-split D121 · plans engine-split P3 · summary Moot's receipts stay in Mere's history; Graphshell's Moot build writes the toolkit digests into the site for Turnstone to read; Graphshell's cut-over note stays live under technical_architecture.

- **D123. Four forks from the app's first stage in Turnstone (Mark, 2026-11-11):** The cutover is
  pushed (Graphshell `893818f6`, emblem `e577e849`, Distillery `8908f7e4`, Mere `299d19b63`). The
  app lane's first stage (`Code/testing/engine-split/slice5_app.md`) imported the app into scratch
  Turnstone, 612 new commits and about 3 MiB, and raised four forks. Five receipt files are read
  by the app's own code, an example and three tests: "Move to tests/fixtures (Recommended)",
  renamed in the filter so no receipts directory appears in Turnstone's history, as Turnstone's
  own rule of 2026-11-02 did. The Turnstone half of Moot's capsule-library scripts:
  "ports/graphshell/examples/capsule-library (Recommended)". Mere's three crates.io patch rows
  the app's graph uses, `cubek-matmul`, `light-file-dialog` and `peer-facts`: "Carry all three
  (Recommended)", so the app builds against what it was tested with. Nested build directories:
  "target/ at every level (Recommended)". Taken without a question: responsa is in Turnstone's
  hook set as D120 ruled, ahead of D116's sweep (5 decisions found, none live). Outcome: applies
  D119, D120, D122.

  Links: area The stack · draws on engine-split D119, engine-split D120, engine-split D122 · plans engine-split P3 · summary In Turnstone the five code-read receipts become test fixtures, Moot's half sits at ports/graphshell/examples/capsule-library, the three used patch rows are carried, and target/ is ignored at every level.

- **D124. The consumer relock's forks (Mark, 2026-11-11):** The relock lane
  (`Code/testing/engine-split/slice5_u5.md`) built one gated commit each for Murm, Cleromancy,
  Knot, Woodshed, Isocosm and mer3ly; no crates.io version moved in any lock. It found Inker's
  main names nothing from mere.git, so Inker needs no commit, which corrects D121's count of an
  eighth consumer. Four rulings. Graphshell's toolkit needs Genet at `c1d25be4` or later and
  Cleromancy's old Distillery pin doubled chirograph; which revisions the locks take: "The
  revisions Graphshell's host lock records (Recommended)", Genet `3fa3ec62` and Distillery
  `30bf5510`, over each family's main. chirograph 0.0.5's new `icon` field on `AdvertisedAction`,
  at 6 sites in Cleromancy and 2 in Isocosm: "icon: None now (Recommended)"; real icons come
  under the iconography plan. Patch rows already unused before the split (Cleromancy 7, Knot 3,
  and no-op `[patch."mere.git"]` tables): "Remove now", over the recommended wait for U6; a
  second commit per repo, each row proved dead by an unchanged lock, and the same rule is applied
  to Turnstone's 26. Isocosm's main moved three times during the run: "Rebase and push with the
  fast gates (Recommended)"; check on all seven lock roots and the hooks, since the full tests
  passed on the previous base. Outcome: refines D121; applies D119.

  Links: area The stack · draws on engine-split D119, engine-split D121 · plans engine-split P3 · summary Consumers lock Genet and Distillery at the revisions Graphshell's host lock records; new action icons are None for now; patch rows already unused are removed now; Isocosm lands on a rebase with the fast gates; Inker needed no change.

- **D125. The close's document and tooling forks (Mark, 2026-11-11):** U6's first pass
  (`Code/testing/engine-split/slice6_u6_docs.md`) repointed 254 path citations in 40 of Mere's
  documents and removed 35 dead ignore and attribute rows (Mere `ae1ed8ff8`). Four rulings. The
  four uxtree documents in Graphshell hold 25 stale paths, 19 of them written as `mere.git` plus
  a path under "paths as of the audit base": "Only the 6 present-tense paths (Recommended)";
  the 19 stand as the documents' own record. Graphshell's other active documents: 16 citations
  lack `host/`, 125 resolve nowhere there (30 exist in Turnstone, 14 in Mere, 81 nowhere) and 45
  relative links are broken: "Now, the resolvable ones (Recommended)"; the 81 take the policy's
  historical-citation note. Mere's ignore and workspace-exclude rows for `crates/probes/`:
  "Remove it (Recommended)"; the 19 probes are parked in `Code/probes` until sorted. Five
  scripts in Mere that only served crates that left: "Follow the nearest user (Recommended)";
  each moves to the repo whose code it checks if it still runs there and is deleted if not.
  Outcome: applies D112, D119.

  Links: area The stack · draws on engine-split D112, engine-split D119 · plans engine-split P3 · summary In the uxtree documents only present-tense paths are repointed; Graphshell's resolvable citations are fixed now and the rest marked historical; Mere drops its probes convention; scripts that served departed crates follow their nearest user or are deleted.

- **D126. The headed pass's forks, and licences follow content (Mark, 2026-11-11):** The headed
  pass (`Code/testing/engine-split/slice6_u6_headed.md`) built Turnstone `2672b635`, the app's web
  root and Pelt `--locked` and ran them through their self-drive scenarios; a pre-split build
  made the same day (Turnstone `ea971f17`, Mere `325b0083b`) shows the same frames, the web app
  pixel-identical. Three rulings. The resident starting and the native viewer connecting over the
  door has a macOS/Linux driver only: "Run it on the Fedora machine (Recommended)". The four
  frame-receipt scripts went to Turnstone with the app but drive Cambium, now Graphshell's:
  "Move them to Graphshell (Recommended)", which amends D120's placement of them. Five defects
  that reproduce identically before the split (session saving fails on Windows with "Access is
  denied", which is also Turnstone's 48 failing lib tests; the Roster pane runs off the window
  edge; two stale web scenarios; Pelt's `reader` receipt; stale README screenshots): "Record as
  findings, fix later (Recommended)". Separately, on the note that Graphshell has no
  `LICENSES.md` while the rows for third-party content that moved there are still in Mere's:
  "License for sure"; each row follows its content to the repo that now holds it, text verbatim.
  Outcome: refines D120; applies D113, D119.

  Links: area The stack · draws on engine-split D113, engine-split D119, engine-split D120 · plans engine-split P3 · summary The door surface is checked on Fedora; the frame-receipt scripts move to Graphshell; five pre-split defects are recorded as findings; licence rows follow their content to the repo that holds it.

- **D127. The close's second round (Mark, 2026-11-11):** The docs lane's second pass is pushed
  (Graphshell `21c9d70b`: broken relative links 45 to 0, citations resolving nowhere 130 to 5, a
  `LICENSES.md` with 4 rows, `check-physics-engine-off.sh` and the four frame-receipt scripts
  under `host/scripts`; Turnstone `b4961fdb`; Mere `4c91721ef`). Four rulings on what it stopped
  at. Mere's "Ruled 2026-08-27" derivatives paragraph covers Xilem-derived code now in Graphshell
  and tucket and luggage in Eidetic: "Split into per-repo paragraphs", over the recommended
  verbatim copy; each paragraph is drafted beside the original and read by Mark before it is
  committed. `check_port_boundaries.py`, three checks with two homes: "Split it in two
  (Recommended)". `cross-repo-smoke.ps1` and `dr_c_receipts.py`: "Delete both", over the
  recommended move of the smoke to Turnstone. The custody-projection fixture generator, already
  failing in Mere: "Move the whole combined/ directory to Graphshell (Recommended)"; it is run
  once there and committed only if its hashes match what the S79 receipts pin. Taken without a
  question: each pre-split defect is recorded in the Findings of the Turnstone plan that owns
  its surface. Outcome: applies D125, D126.

  Links: area The stack · draws on engine-split D125, engine-split D126 · plans engine-split P3 · summary The derivatives ruling is split into per-repo paragraphs that Mark reads first; the port-boundary check is split between Graphshell and Turnstone; two historical cross-repo scripts are deleted; the custody fixture generator moves to Graphshell if its hashes still match.

- **D128. The derivatives text, the custody fixture and the door build (Mark, 2026-11-11):** Five
  rulings. Graphshell's part of the 2026-08-27 derivatives ruling, drafted by striking words only
  (36 removed, none added): "Yes, as drafted (Recommended)". Eidetic, whose ledger already
  carries its own paraphrase for luggage: "Leave Eidetic as it is (Recommended)". tucket is in
  Murm, which keeps a `THIRD_PARTY_NOTICES.md`: "An entry in Murm's THIRD_PARTY_NOTICES.md
  (Recommended)", the ruling's sentence verbatim. The custody fixture's regenerated manifest and
  lock hashes differ from what the S79 receipt pins, and its sources already differed in Mere:
  "Move it, mark the receipt historical (Recommended)", which settles D127's condition. The door
  check on Fedora built the split cleanly (`--locked`, the first Linux build) but the harness
  starts the resident without a custodian, which the resident has refused since custody isolation
  on 2026-10-26: "Test build with in-process custody (Recommended)", harness unchanged. Outcome:
  applies D126, D127.

  Links: area The stack · draws on engine-split D126, engine-split D127 · plans engine-split P3 · summary Graphshell takes the derivatives paragraph with only words struck; Eidetic is unchanged; tucket's sentence goes into Murm's notices file; the custody fixture moves and its receipt is marked historical; the door surface is checked with an in-process-custody test build.

- **D129. The coop harness is repaired inside U6 (Mark, 2026-11-11):** The second Fedora run
  (`Code/testing/engine-split/slice6_u6_door_fedora.md`) started the in-process-custody resident
  on Linux after the split (sockets listening, status ready, unlocked), then the harness's seeding
  step was refused at the door: "graphshell is not an application this device admits". Since
  admission by consent (2026-11-01) a fresh profile admits no application until the owner
  consents, and the harness cannot answer. `support/graphshell-coop` predates custody isolation
  (2026-10-26), admission by consent and the split's two-repository layout. Offered recording the
  door surface as blocked and closing, repairing the harness inside U6, or pre-seeding consent as
  a second test-only shortcut: "Repair the harness now, inside U6", over the recommended
  record-and-close. The repair is assessed first and its design forks come to Mark before code;
  the split stays open until the door surface passes. Outcome: refines D113, D128.

  Links: area The stack · draws on engine-split D113, engine-split D128 · plans engine-split P3 · summary The coop harness is brought up to custody isolation, admission by consent and the two-repository layout inside U6, forks first, and the split closes only when the door surface passes headed.

- **D130. How the coop harness is repaired (Mark, 2026-11-11):** The assessment
  (`Code/testing/engine-split/slice6_u6_harness_assessment.md`) confirmed three causes and found a
  fourth: `verify.py` requires a Darwin x86_64 owner. Seven rulings. Custody: "Fixture custodian
  process (Recommended)"; a Graphshell example starts the djinn-custodian fixture and the
  production `passphrase-fd` Djinn is handed `--custodian`; the receipt proves Djinn's custody
  client and grant checks, not the custodian binary or its confinement. Consent: "Grant written
  by Graphshell's own code (Recommended)", a `grant` subcommand of `coop_existing_graph` calling
  the resident's `grant_for`, so the grant cannot drift from the declaration; it proves the state
  after a real yes, not the dialog. Two repositories: "Turnstone is the root (Recommended)";
  Graphshell is checked out at the revision Turnstone's lock pins and both commits and locks are
  recorded and verified. Machines: "Single-machine baseline mode (Recommended)" with a positive
  control gates U6; the two-machine co-op phases come back afterwards. Home: "Harness in
  Turnstone, new Turnstone plan (Recommended)". Owner platform: "Owner may be Linux or macOS, any
  arch (Recommended)", recorded in the receipt. The custody fixture's S79 receipt: "Add a
  one-line prose note" in its citing document, over leaving it. Outcome: refines D129.

  Links: area The stack · draws on engine-split D129 · plans engine-split P3 · summary The coop harness gets a fixture custodian, a grant from Graphshell's own code, Turnstone-rooted two-repository builds and a single-machine baseline with a positive control, owned by a new Turnstone plan.

- **D131. How a lock moves (Mark, 2026-11-12):** The P3 done-conditions check
  (`Code/testing/engine-split/slice6_p3_doneconditions.md`) asked whether Graphshell's
  `host/Cargo.lock`, still pinning mere.git `325b0083b`, should be relocked. That surfaced a
  conflict: Mark had said on 2026-11-09, in another session and recorded nowhere, "Stop pinning.
  Stop hand pinning. Stop editing locks.", while every relock of this split (U5's seven, the coop
  harness's Turnstone move to Graphshell `aed944eb`) moved lock text by substitution under a
  standing no-`cargo update` rule; no crates.io version moved in any of them. Put to Mark through
  the first-reader session. Which rule governs moving a lock: "cargo update, scoped to packages
  (Recommended)"; a lock moves by `cargo update -p <family package>`, cargo writes it, crates.io
  versions stay unless a dependency requires it, and no lock text is edited. The eight locks
  already moved by substitution: "Leave them; new rule from here (Recommended)"; they stand and
  the harness lock lands as it is. Graphshell's `host/Cargo.lock` moves when a scoped update next
  runs there. Outcome: refines D119, D124.

  Links: area The stack · draws on engine-split D119, engine-split D124 · plans engine-split P3 · summary From 2026-11-12 a lock moves only by a scoped cargo update -p, never by editing its text; the eight locks moved by substitution stand.

- **D132. Where the parked probes go (Mark, 2026-11-12):** The probes sort
  (`Code/testing/engine-split/probes_sort.md`) read the 19 local probes parked in `Code/probes` under
  D125. They were untracked throwaways, so deleting one destroys its only copy. Six have one home
  by subject and move there as tracked files if they build (the first reader's reading of D119 and
  D121, listed to Mark): `rdf-kernel-footprint` to Mere, `webrtc-ping` to Murm,
  `netrender-face-ceiling` to Netrender, `nexus-lbvh` to Seiche, `document-script-p0` and
  `wasmtime-async-p1` to Graphshell. Three held only a stale `Cargo.lock` whose source is in Mere's
  history (`mesh-lexical-wasm`, `pack-distribution`, `wing-three-paths`) and are deleted. Four
  rulings, put to Mark by the first reader. The six that no longer build, needing the folded `quint`
  and a patch the split deleted (`cubecl-repulsion`, `resident-diffusion`, `resident-graph`,
  `ground-resident`, `resident-tracer-lease`, `seed-crystal`): "Archive, then remove
  (Recommended)", into `Code/archive/engine-split-probes-2026-11-12`. `image-store-check`: "Mere now,
  moves with D47 (Recommended)". `nexus-rbd`: "Seiche (Recommended)". `webrtc-join`: "Turnstone
  (Recommended)", without its built `pkg/`. The archive answer refines D119's "delete what does not
  build" for work that was never tracked. Separately, D121's two probes were prepared in a scratch
  clone that was deleted before they were pushed; they are redone from `325b0083b`. Outcome: refines
  D119; applies D121, D125.

  Links: area The stack · draws on engine-split D119, engine-split D121, engine-split D125 · plans engine-split P3 · summary The parked probes move to the repository of their subject if they build there; the six that no longer build are archived under Code/archive; stale lock-only directories are deleted.

- **D133. What P4's done-conditions mean (Mark, 2026-11-12):** The P4 assessment
  (`Code/testing/engine-split/p4_assessment.md`, read-only, catchment 26 and pandect 281 tests
  passing at `255a12838`) found the first condition met for today's per-session journal but not
  in contract C2's single causal log; the second met only by catchment's stand-in test, since
  Woodshed has no music domain, Knot's `KnotSyncStore` opens its own redb, and every client path
  today names the host and pandect; the third met for storage only, a view stamped with a journal
  cursor that nothing rebuilds from, with "dataset revision" not existing until P5; and C7's split
  not applied to `ViewIntent`, which holds arrangement and attention in one record. Four rulings,
  put to Mark by the first reader. What proves the second condition: "A real Knot domain crate
  over catchment (Recommended)"; Knot carves its sync grammar, fold and store into a pure crate
  and tests it through catchment, `cargo tree -i catchment` names only that crate, one Knot change,
  and where Knot's store lives on disk stays Knot's own plan. The question said catchment's path
  carries Eidetic's generic `chartulary` and `petgraph`; the first reader reads the answer as
  those not counting as "a graph crate" for this condition, which Mark was not asked separately.
  The third condition before P5: "Journal cursor counts, one host test (Recommended)"; one test in
  Graphshell `host/` sets a view at cursor N, edits past it, reopens, rebuilds from `graph_at(N)`
  and `view_at(N)` and compares, with no format change, and P8 revisits it with the real dataset.
  C7's split of `ViewIntent`: "Now, in P4 (Recommended)"; arrangement stays in the view log,
  attention (camera, focus, `mirror_tiles`) moves to a device-local host store, one schema bump in
  Graphshell and Turnstone, proved by a reopen test over a store written before the change. C2 in
  P4: "No: P4 is ownership (Recommended)"; C2 is built under the domain adoption plan with
  replication, P4's sentence is corrected, and the first condition stands on today's journal.
  Separately, the first reader answered where replication lives from D9 and D69 without a ruling:
  generic replication is catchment's when the adoption plan's M4 builds it and the graph domain's
  sync stays pandect's `personal_sync`, so catchment's crate doc and the Crate dispositions line are
  corrected. Outcome: refines P4; applies D9, D69 and contract C7.

  Links: area The stack · draws on engine-split D9, engine-split D69, domain-contract C2, domain-contract C7 · plans engine-split P4 · summary P4's second condition is proved by a pure Knot sync crate over catchment, the third by a journal-cursor host test, C7's attention split happens now, and C2 stays with domain adoption.

- **D134. Owners for pandect's remaining sidecars (Mark, 2026-11-12):** The same assessment's
  fourth condition: fourteen job-3 modules in pandect (about 5,000 lines) had a P0 owner
  candidate and no ruling. Four rulings, put to Mark by the first reader. `switcher_thumbnail`,
  `script_bindings_store`, `settings_store` and `persona_settings_store`: "Retire two, settings to
  the resident (Recommended)"; the first two, with no users found, are deleted (git keeps them),
  and the two settings stores move to `mere-resident` in Graphshell. `web_facets` and
  `browser_node_state`: "Turnstone (Recommended)". `cartography_geometry`, `saved_scene`,
  `scene_facets` and `arrangement_facets`: "mere-cartography and incipit (Recommended)"; the canvas
  three go to `mere-cartography`, `arrangement_facets` to incipit's arrangement, and a session fork
  copies container facets generically instead of naming scene facets, proved by a reopen test over
  a store written before the change. The remaining four: "Recommended set"; `facet_store` stays in
  pandect as graph state beside the journal, `manifest_store` goes to Turnstone's legacy adapter,
  `denizen_facets` to Turnstone pending Gemot, and `notochord_policy_store` to Dramatis.
  `application_settings_store` stays in pandect under D79. A move that changes a type other
  repositories construct lands its registry consumers first, then Mere, then Knot, and locks move
  by scoped `cargo update -p` (D131). Outcome: applies P4; refines the P0 audit's candidates.

  Links: area The stack · draws on engine-split D79, engine-split D131 · plans engine-split P4 · summary Two of pandect's unruled sidecars are retired, settings go to the resident, web state to Turnstone, canvas facets to mere-cartography and incipit, policy to Dramatis; facet_store stays.

- **D135. Where D134's moves land (Mark, 2026-11-12):** Carrying out D134, the move lane's map
  (`Code/testing/engine-split/p4_lane_a.md`, at Mere `31bf7ab3b`, Graphshell `b957d819`) found five
  places where the ruling could not be followed as worded. One went to Mark through the first
  reader, because it contradicts D134. `arrangement_facets` to incipit's arrangement is infeasible:
  incipit's arrangement is geometry-free by its own doc (`forme/arrangement.rs:95`), while
  `arrangement_facets` stores positions, sizes, sprites, regions and mosaic over `NodeFacetStore`
  and cartography's geometry types, and `mere-cartography` depends on incipit, so incipit cannot
  name them. Ruling: "mere-cartography, with the canvas three (Recommended)"; all four canvas facet
  modules land together in the canvas crate, with no new edge, and incipit's arrangement stays
  geometry-free. The other four the first reader answered from existing rulings, listed to Mark.
  First, pandect's `personal_sync` (`SaveScene`, `scenes`) and `product_codicil` embed the saved-scene
  types, and pandect cannot name the canvas crate above it. So the sync events and the codicil
  carry the scene opaquely (superseded by D136: the two wire types stay in pandect), the pattern of D43, D44 and D79, with the wire bytes proved identical
  over a fixture written before the change. The three saved-scene facet names stay public
  constants in pandect, which reserves them, and `mere-cartography` imports them (Stack 6). Second,
  "Turnstone's legacy adapter" was the option's label, not a module. Nothing in Turnstone bears
  that name and `manifest_store` is the live store, so do not look for an adapter: `manifest_store`,
  `web_facets` and `browser_node_state` go to Turnstone's `src/session/` and `denizen_facets` to
  `src/denizen/` (Stack 1). Third, the generic fork copy is the existing namespace-blind
  `copy_node_facets` over the container pair, replacing `copy_scene_facets`. A component fork now
  carries regions, mosaic and saved-scene facets that name donor nodes it lacks, and a donor with
  no scene facets no longer has defaults written; tests prove that a fork naming absent nodes
  reopens, reads and projects without them appearing, that a facet-less donor's fork reads the same
  defaults, and that a store written before the change reopens. Fourth, `notochord_policy_store`
  goes to Dramatis's `sporran`, which holds `device_settings_store` and `PERSONAS_DIR` (Stack 1),
  and its load and save take the persona's settings directory from the caller, so Dramatis gains
  no pandect or Graphshell edge and never learns `PersonaId`. That follows the Constraints' "Nothing
  lower names anything higher", cycle-breaks D6 and Stack 6, and a Graphshell host test loads a
  policy file written by today's pandect through the new path. Outcome: refines D134.

  Links: area The stack · draws on engine-split D43, engine-split D44, engine-split D79, engine-split D134 · plans engine-split P4 · summary All four canvas facet modules go to mere-cartography; pandect carries saved scenes opaquely; Turnstone takes its four in src/session and src/denizen; the fork copies container facets namespace-blind; the notochord store goes to sporran behind a directory API.

- **D136. The saved-scene wire types stay in pandect, and the old sha1 leaves (Mark, 2026-11-12):**
  Two findings from carrying out D134 and D135, put to Mark by the first reader. First, D135's
  reading that the sync events carry a scene opaquely was the first reader's, and it was wrong
  to close it without Mark. The lane's fixtures, written by the code before the change, showed
  that `serde_json::Value` cannot hold the old CBOR scene, because `selected: Vec<Uuid>` is
  encoded as 16-byte byte strings. Re-encoding a product codicil also reorders its keys. Every
  opaque form needs a byte-to-uuid heuristic and drops strict decoding at the sync boundary,
  which the workspace data-formats rule (`Code/CLAUDE.md`, "Data formats": "CBOR at trust
  boundaries, deterministic and strictly decoded where signed or hashed") cuts against. Ruling:
  "The two wire types stay in pandect (Recommended)". `SavedSceneV2` and `CartographyGeometry`
  are part of the sync grammar pandect owns (D69), so they stay there as its types, and
  `mere-cartography` imports them. Decoding stays strict, the bytes are unchanged, and there is
  one copy. The canvas logic in their files and the other modules still move. Second, in
  Graphshell `host/` (at `b957d819`) a scoped `cargo update -p sporran` re-picked spareval's
  `sha1` edge from 0.11.0 to 0.10.7, breaking the query-feature build (E0277). That happened
  because two `sha1` versions were locked. The only holder of 0.10.7 is `str0m-rust-crypto` 0.6.0
  under `str0m` 0.23.1 through `murm-webrtc` (`cargo tree --target all --all-features -i
  sha1@0.10.7`). Who removes it: "I do it now (Recommended)"; the first reader bumps `str0m` in
  Murm to 0.25, whose `str0m-rust-crypto` 0.7.0 is on `sha1` 0.11.0, and the scoped update reruns
  after it. D131 stands, with one lesson for lane briefs. A scoped update can re-pick an edge only
  where two versions of a crate are both locked, so a new third-party duplicate is worth removing
  when it appears. A scoped update names every package of each family repository it moves, so
  none is left split across two commits, as three of Eidetic's ten were. Outcome: refines D134,
  D135; applies D69, D131.

  Links: area The stack · draws on engine-split D69, engine-split D131, engine-split D134, engine-split D135 · plans engine-split P4 · summary SavedSceneV2 and CartographyGeometry stay in pandect as sync-grammar types with strict decoding; the old sha1 leaves by a str0m bump in Murm so scoped updates have nothing to re-pick.

- **D137. A flipped edge is a duplicate to remove (Mark, 2026-11-12):** P4's relocks
  (`Code/testing/engine-split/p4_lane_a.md`) showed that a scoped update which moves `mere-rdf`
  re-resolves spareval's `sha1` edge. In Graphshell `host/` it fell to 0.10.7 on every attempt
  that moved mere.git (mere-only, and all family repositories together), breaking the
  query-feature build. The same mechanism moved `gpu-allocator`'s `windows` edge 0.62 to 0.57 in
  Woodshed's root lock, breaking wgpu-hal's dx12 backend. Each happens because two versions of one
  third-party crate are locked and a wide range accepts both. The first reader offered a
  substitution script, a restore script, or fixing each break. Mark took none of the three: "Sounds
  like it is doing what it should: revealing cruft and papered over duplication. You should be
  happy to resolve these conflicts". So D131 stands unchanged, and a flipped edge is not routed
  around. It marks a duplicate: find the package that holds the older version and get it off it
  (bump that dependent in whichever family repository names it, or drop a dependency nobody uses),
  then rerun the one scoped update. No substitution, no edge restore, no hold as policy. Murm's
  `str0m` 0.25 bump (`9e094b6c3f2`) was one such resolution. `zip` 0.6.6 under Burn's optional
  libtorch backend (`burn-dispatch` to `burn-tch` to `tch` and `torch-sys`) still holds `sha1`
  0.10.7 in Graphshell `host/`, and what holds `windows` 0.57 in Woodshed is being traced. A scoped
  update names every package of each family repository it moves (D136). The three relocks that
  showed no drift: "Land now", without a baseline run first; knot-editor `3effc7a`, cleromancy
  `617e005` and isocosm `89c2e207` are on main. Their two failing test targets are Findings in
  their own plans, read and not baselined: Cleromancy `2374bb5`, Isocosm `3236e7ee`. Graphshell
  `host/` stays at mere `325b0083b`, and Woodshed on its old locks, until their duplicates are
  removed. Outcome: refines D131; applies D136.

  Links: area The stack · draws on engine-split D131, engine-split D136 · plans engine-split P4 · summary A scoped update that flips a third-party edge has found a duplicated crate; remove the duplicate by bumping or dropping its holder, then rerun the update, never edit or restore the lock.

- **D138. How C7's split is built, and P4's third condition met (first reader, 2026-11-12, listed to
  Mark):** Under D133's "Now, in P4", the view lane's design (`Code/testing/engine-split/p4_lane_b.md`)
  found that a view is an opaque `ViewState` in pandect's view log. Its evidence on the attention
  fields: `focus` has one writer, `RouteSession::view_invocation` in `mere-overmap`, set on Activate;
  `camera` and `mirror_tiles` have no production writer or reader; `live_view` (D86) embeds the whole
  `ViewIntent` in `mere.live-view/v1` records; and Turnstone writes no attention into `ViewIntent`.
  The design is C7 as ruled. `ViewIntent` becomes arrangement-only, stored as `mere.view-intent/v2`,
  and the decoder reads v1 and v2, leaving old entries untouched. Attention (`camera`, `focus`,
  `mirror_tiles`) moves to an `AttentionState` in a device-local slot, never in the journal or view log
  and never synced. Seven forks were answered by the first reader from C7's words and existing rules,
  with no card, because Mark said the split is what P4 waits on. Attention found in v1 entries is
  dropped on read, since seeding a device slot from a possibly foreign entry is the import C7 forbids.
  The device store is a `JsonSlots` slot keyed by root graph, on the `ResidentSettings` precedent, not
  a second mechanism (Stack 1). `AttentionState` and `CameraSnapshot` live in `incipit::view`
  (Constraints: nothing lower names anything higher). A new `SET_ATTENTION` intent and
  `SessionGraphV1.attention` carry attention, so the replicated wire type stops mixing the two planes.
  As a result, attention can be set on a read-only archive: looking is not writing, and a test proves
  the journal and view log stay byte-identical while `SET_VIEW` is still refused. `live_view` recipes
  become arrangement-only with no schema bump, because old blobs still decode (DOC_POLICY §3).
  Turnstone only consumes the arrangement-only type; "one schema bump in Graphshell and Turnstone" was
  the option's wording, and Turnstone's native `view-intent.json` holds no attention. The Turnstone
  half rides its next relock. `camera` and `mirror_tiles` keep their place in the type, with no paths
  built for them. Separately, P4's third condition is met under D133:
  `mere_host::cursor_tests::a_view_is_rebuilt_from_its_cursor_after_later_edits_and_a_reopen`
  (Graphshell `657e9ed8`) sets a view at cursor N, edits past it, reopens and compares `graph_at(N)`
  and `view_at(N)` with what was captured at N, with positive controls. It compares state, not the
  projected scene, which is P8's probe (D4). Outcome: applies D133 and contract C7.

  Links: area The stack · draws on engine-split D86, engine-split D133, domain-contract C7 · plans engine-split P4 · summary ViewIntent becomes arrangement-only at view-intent/v2 with attention in a device-local slot keyed by root graph; P4's third condition is met by a journal-cursor host test.

- **D139. No tracked locks (Mark, 2026-11-12):** P4's relocks (D131, D136, D137) spent the day moving
  locks one scoped update at a time and chasing third-party edges that flipped between two locked
  versions (spareval's `sha1`, `gpu-allocator`'s `windows`, a second `cubecl` cohort). Put to Mark
  by the first reader. His words: "i would like to be done with locks, to not even use them, at this
  point". When the first reader argued for keeping a record of what each build resolved, so an old
  commit can be rebuilt and a regression bisected: "sure ... if it doesn't generate churn work
  cycles and is just a matter of correctly noting commits". So no `Cargo.lock` is tracked in any
  family repository. Each is untracked and ignored, and no hook or workflow passes `--locked`. A
  consumer takes its dependencies' mains by building, and nothing is relocked. What cargo resolved
  rides on each commit as a git note under `refs/notes/resolved`. Distillery's
  `scripts/record-resolved.sh` attaches every lock in the working tree after a commit and pushes the
  notes beside the branch, and `git notes --ref=resolved show <commit>` prints them. A first
  lock-free build that resolves newer third-party versions and fails is cruft revealed: the fix is a
  bump of the dependent, never a pin (D137's reading carries over). Receipts and verifiers that hash
  a tracked lock, such as the coop harness's `lock_sha256`, read the note instead, a follow-up for
  the harness. Rolled out repository by repository, starting with Distillery (`5902e90`); the first
  reader takes Eidetic, Murm, Dramatis, Woodshed, Cleromancy, Isocosm and the smaller repositories,
  and this plan's lanes take Mere, Graphshell, Turnstone, Knot and Seiche. Outcome: supersedes D131;
  refines D137.

  Links: area The stack · draws on engine-split D131, engine-split D136, engine-split D137 · plans engine-split P4 · summary No Cargo.lock is tracked in the family; builds resolve fresh and what they resolved is a git note on each commit; a failing fresh resolve is fixed by bumping the dependent.

- **D140. knot-sync proves P4's second condition and is not the pattern (Mark, 2026-11-12):**
  Carrying out D133's Knot carve, the lane's first map missed that `CollectionItem` also holds
  `projection_recipe`, typed with scenograph and scenomise types (scenograph reaches incipit and
  catchment). The first reader's A1 reading, which kept the record typed, therefore failed the tree
  check. It was replaced: `knot-sync` carries the recipe as exact-text JSON (`RawValue`, since
  `serde_json::Value` widens f32 to f64 and re-sorts keys, which breaks byte identity), and the
  scenomise-backed recipe validator is supplied by the domain, so admission keeps its check. That
  follows contract C5 and pandect's own `GraphValidator`. A recipe refused today is refused through
  the carved store with the same text, for both the shape check and the 1 MiB bound. `metre_scene`
  stays typed: `sceno` and `sceno-backdrops` are the published scene contract, not a graph or host
  crate. Mark then asked: "what you've done here is set a model that other repos would need to
  adhere to. is that what we want: knot-sync and cleromancy-sync and woodshed-sync? or is there a
  simpler way that doesn't result in duplicated work". Contract C5 already answers that a domain
  supplies grammar, fold and validator while the stack supplies the log and store, so the carve is
  shaped not to be copied. Shown the two shapes, his choice was "In knot-sync now, lifted later
  (Recommended)", with "you're allowed to think about it and argue. idk, 1". From that answer on,
  forks of that size are argued, decided and listed by the first reader and this plan's lanes, not
  carded. So `knot-sync` has two modules with a hard line between them. `generic/` (1,545 lines)
  holds the store over a backend, generic over a `SyncDomain` trait, and names no Knot type.
  `knot/` (7,159 lines) holds Knot's grammar, fold and validator, and is the only way to build a
  Knot store; no accept-all domain is exported. Left Knot-side because each would need a design
  choice to go generic: the error enum, checkpoint build, save, load and repair, epoch pruning and
  member recovery, the projection fold and the sealed-variant methods, relations, predicates,
  `did_key`, `djot_merge`, the composition records and checkpoint history, the projection strictness
  policy, and two Knot-named strings in `generic/migration.rs`. Production Knot is unchanged:
  catchment sits behind a `reservoir` feature that knot-editor does not enable, and where Knot's
  store lives on disk stays Knot's plan. The follow-up, under the domain adoption plan, is lifting
  `generic/` into the stack (Stickleback or catchment, per C5) as a move, after which `knot-sync` is
  only Knot's domain. Outcome: refines D133; applies contract C5.

  Links: area The stack · draws on engine-split D133, engine-split D136, domain-contract C5 · plans engine-split P4 · summary knot-sync proves P4's second condition with a generic store module behind a domain trait and Knot's domain beside it; the generic half is lifted into the stack later, so other domains do not copy a crate.

- **D141. What P5 folds, and what it measures (first reader, 2026-11-12, listed to Mark):** The P5
  assessment (`Code/testing/engine-split/p5_assessment.md`, read-only at Mere `70cec005e`) found
  that P5 as written conflicts with D59: P5 folds "the resource half of `graph-kernel`" and needs P3
  "so the surface half has a home", while D59 keeps the kernel's split for P8 and P3 moved only
  `kernel::actions` (D105). The seam is one struct, `kernel::graph::Graph`, holding surfaces,
  resources, their join (`shown_resources`), shared revision counters and one capture hook.
  `EdgePayload`'s assertion rules serve both halves, `CapturedDelta` has 50 variants of which 3 are
  resource, and the snapshot is the authority-guest wire format. About 1,460 lines name `kernel::`
  outside it. The assessment also found that no P0 performance baseline exists, though P0's ledger
  reruns with identical counts and the indexed-dataset brief's D1 to D5 are built. Two forks, decided
  by the first reader under Mark's "you're allowed to think about it and argue" and listed to him:
  what P5 folds is an in-repo seam. A new `mere` crate takes linked-data, the assertion model and
  `ResourceGraph`; `mere-kernel` stays in Mere as the surface graph over `mere` and re-exports, at
  their old paths, only the moved names that something outside Mere uses (grep first). The
  re-exports are the kernel's public surface until P8 and retire when the kernel moves, not a
  standing compatibility layer. This keeps D59's substance (the kernel's move and the split's final
  shape follow the P8 contract) and gives P5 an engine crate that owns its model and builds with no
  host. Folding the whole kernel would put surfaces and navigation in the engine; the full split now
  reverses D59; linked-data alone leaves `accesskit` in the engine's closure. Frame cost is the
  engine's share of a frame, measured headlessly (per-edit assert and withdraw, edit then
  `is_current` then rebuild, at 10k and 100k); the frame budget stays with P8, which owns "what
  crosses at frame rate" (D4). This is also the measurement the quad index plan's P3 owes, so it is
  taken once. The assessment's twelve smaller forks stand as it decided them: stage modules only
  where code exists; the baseline taken at the commit before the fold; the surface projection and
  `apply_contribution` become `mere-kernel`'s `rdf` module (the "legacy snapshot adapter", which
  leaves with the kernel at P8); additive first, consumers repoint, then delete (under D139 a
  repoint is a manifest row); no SPARQL Update stage (D65); an `engine` layer in the ledger; format
  entry points take a base IRI and return a dataset through `IndexedDataset::from_quads`, so the
  ledger and the query path share one dataset type; no Oxigraph fork; the inspector is
  `mere/examples/inspect.rs`; package `mere`, publishable, versioned above 0.0.2; no new
  dataset-revision id before P8; the kernel's unused host vocabulary goes to Mark as a list later.
  Outcome: refines P5; applies D59, D4, D65.

  Links: area The stack · draws on engine-split D4, engine-split D59, engine-split D65 · plans engine-split P5 · summary P5 folds linked-data, the assertion model and the resource graph into a new mere crate inside Mere, with mere-kernel re-exporting until P8; frame cost is the engine's headless share and the budget stays with P8.

- **D142. The engine's stance on each linked-data standard (Mark, 2026-11-12):** Asked whether later
  phases cover additional standards, the plan placed the core (the RDF model and main syntaxes,
  SPARQL query, RDFS and OWL RL, SHACL, RDFC-1.0, WebID and DID) and named nothing else. A draft gave
  every standard in Mere's field a stance (engine, pack, host or out), a phase and a reason
  (`Code/testing/engine-split/standards_stance_draft.md`), and argued it should be ruled before P5's
  stage layout. Put to Mark as one round by the first reader. Ruling: "Accept with those four changes
  (Recommended)". First, SHACL SPARQL rules (`sh:SPARQLRule`) are admitted as an input format that
  lowers into pack rules, so one rule mechanism remains; SHACL functions and triple rules stay out
  unless they lower as cheaply. Second, ShEx is out unless the SHACL library P6 adopts brings it free
  (Stack 3), decided when that library is chosen. Third, federated query and the client side of the
  SPARQL and Graph Store protocols are acquisition, with a per-endpoint grant refused by default,
  because a federated query sends bindings from a person's graph to the endpoint. Fourth, two rows
  were missing and are added with a proposed stance, listed to Mark. did:webvh is engine resolve and
  verify, following the lessons brief's D5, D17 and D18 and gated by its D19 ("Wait for 1.0").
  VC-JOSE-COSE and SD-JWT are verify only if a maintained library covers them at P6's library
  choice, and out otherwise, by the security rule. Everything else stands as drafted: vocabularies
  are packs, serving protocols are host, N3, the heavier OWL profiles, RIF, SWRL, CBOR-LD, HDT, TPF
  and the tabular mappings are out, RDF/XML is parse-only, and proof verification is verify-only on
  maintained crypto, with issuing in custody. The ruled table is
  `mere_docs/technical_architecture/2026-11-12_standards_stance.md`. P5's seam is untouched; P6's
  scope and the ledger's rows grow. Outcome: refines P6; applies D65, D141.

  Links: area The stack · draws on engine-split D65, engine-split D141 · plans engine-split P5, engine-split P6 · summary Every linked-data standard in Mere's field has a ruled stance; P6 grows by framing, RDFa extraction, Update, granted federation, SHACL-SPARQL and its rules, and verify-only credentials.

- **D143. P6's reading, libraries and order (Mark and the first reader, 2026-11-12):** The P6
  assessment (`Code/testing/engine-split/p6_assessment.md`, read-only at Mere `2fa594c1f`, by the
  reviewer session) found none of P6's four done-conditions met; the declared-lens plan unwritten and
  Eidetic holding only the participant `mere.pack/v1` (signed `serde_json`), not lessons D10's shared
  header; `IndexedDataset` unable to list its quads without `query` (why the harness needs it); and
  `parse_jsonld` with no 1.0 mode though `oxjsonld` has one. It found five conflicts: derived facts
  against the one-index rulings (C1), the pack-rule language unnamed (C2), "reopen the same revision"
  against D141 F13 (C3), the candidate SHACL and DID libraries carrying HTTP clients against P5 L6b's
  no-HTTP gate (C4), and did:webvh in P6's scope against D19 (C5). The probes
  (`Code/testing/engine-split/p6_probes.md`) measured the library forks before the round.
  Mark's rulings, put to him as cards by the reviewer:
  SHACL (F-M2). First round: "could we fork/tailor?". Put back with the measured size, about 190
  lines across about 20 files of rudof's 49,000 in the three crates used, and its wasm build already
  compiling without the store and HTTP stack. Ruling: "Carry a tailored patch now". So rudof's
  `shacl` sits in a crate beside `mere` and validates over the engine's dataset through rudof's
  traits (`Rdf`, `NeighsRDF`, `ShaclProcessor`; a stub over `Vec<oxrdf::Quad>` compiled and
  validated in the probe), with a patch carried under `support/patches` that turns rudof's
  wasm-only switch into a feature, so native builds also drop oxigraph, tokio, reqwest and rustls.
  The accepted cost is reapplying the patch on each rudof release taken. rudof brings `oxiri` 0.3
  beside Mere's 0.2; the lane bumps the holder or lists the duplicate (D137). ShEx comes on the same
  code but needs rudof's `QueryRDF` (SPARQL strings); by D142 it gets its own rows only if that is
  small, decided by the lane that sees it. It was: ShEx has its rows since 2026-12-25, S11 of the
  [standards and scale plan](2026-12-22_standards_scale_plan.md).
  Credentials (F-M3). First round: "again, can we fork/tailor?". Put back with the 2026-10-04
  security rule against forking crypto libraries, and four options. Ruling: "Our own thin
  verifier". No credential library: verification code of our own that follows the Data Integrity
  spec's algorithms over maintained crates only (`oxrdf`'s `rdfc-10` for canonicalization, the
  family's `ed25519-dalek` 3 and `p256` 0.14 for signatures, `sha2` 0.11), with no cryptographic
  math of ours. This refines the security rule for this case: spec-following protocol code over
  maintained crypto is in, and forks of crypto libraries stay out. The risk named to Mark is that
  the verification logic is ours to get right (proof purpose, multikey decoding, binding a key to
  its controller), and the W3C vectors mostly cover the happy path, so the lane writes negative tests
  of its own from the spec's verification steps. VC-JOSE-COSE and SD-JWT follow under the same
  ruling as later lanes, each behind its rows, outside P6's close; this replaces D142's "out
  otherwise" for them (listed to Mark).
  Suites (F-M5): "All six now". The OWL 2 conformance cases, the cryptosuite vectors (eddsa,
  ecdsa), the didwebvh vectors, `json-ld-framing`, the RDFa suite and the ShEx suite are vendored
  under `Code/crates` the way `wpt` is.
  Decided by the first reader and the reviewer under Mark's "you're allowed to think about it and
  argue", listed to him. The ten reviewer forks of the assessment's §6 stand as argued: the dataset
  lists its quads without `query` (F-R1); `parse_jsonld` takes a processing mode, 1.1 by default
  (F-R2); the cursor reading of C3 (F-R3); SHACL 1.2 core and sparql as the SHACL row, SHACL 1.0 as a
  second (F-R4); did:web mapped to its URL by the engine and fetched by the host, with no resolver
  library (F-R5); D142's extras do not hold P6's close (F-R6); RDFC-1.0 through `oxrdf`'s `rdfc-10`
  (F-R7); did:key through `insigne` (F-R8); `sh:SPARQLRule` lowered in `mere::interpret::derive`
  (F-R9); the SHACL report as an `sh:ValidationReport` dataset plus a typed summary (F-R10). The
  declared-lens plan is written as a doc lane beside the stages that need no pack, and its own forks
  go to Mark (F-M1). Where derived facts live is measured before either design is built (F-M4,
  amended the same day after the reviewer's quad-index prior-art survey,
  `Code/testing/engine-split/quad_index_prior_art.md`: GraphDB, RDFox and Blazegraph store a fact
  once with an explicit or inferred flag, and Jena keeps two graphs and reads their union). The
  derived-layer lane benches both at 100k nodes, two-hop and full scan, with a fact that is both
  asserted and derived yielded once (quad-index D6): a second `IndexedDataset` keyed by (rule digest,
  cursor) read through a union adapter for `spareval` and SHACL, which keeps quad-index D5 for
  asserted data and needs no Eidetic change; and one index with a derived marker, which needs a third
  `View` or a meta bit in chartulary so exports and asserted-only reads can leave derived rows out.
  If the one-index design wins, it goes to Mark as a fork, since it touches quad-index D5 and
  lessons D25. D275 resolves that fork. P6 closes without
  did:webvh, whose row reads "waiting on D19" (F-M6). The pack-rule language is SPARQL 1.2 RL, per
  lessons D26 ("labeled as a draft"); `sh:SPARQLRule` and the SHACL 1.2 inference rules lower into
  it, so D142's one rule mechanism holds; its rows are `sparql12-rl` (pack rules, scored against the
  draft dated in the row) and `shacl12-inference-rules` (SHACL rules) (C2). Probe facts carried:
  differential-dataflow 0.26 with timely 0.32 runs a join on wasm32 single-threaded only through a
  hand-built `Worker` stepped with `step()` (`execute_directly` traps on `Instant::now()`); `oxrdf`
  0.3.5's `rdfc-10` runs, not yet against `rdf-canon`; Dramatis' castellan already holds
  `ed25519-dalek` 2 through `ssh-key`, so the family is not uniformly on 3. Outcome: refines P6,
  D142; applies D26, D59, D141.

  Links: area The stack · draws on engine-split D141, engine-split D142, engine-split D59 · plans engine-split P6 · summary P6 is read as four conditions with D142's extras outside its close; SHACL is rudof beside the engine on a carried patch, proofs a thin verifier of our own over maintained crypto, derived facts a derived-fact placement measured first, pack rules SPARQL 1.2 RL.

- **D144. One version, the latest, with no duplicates; patch or fork to get there (Mark, 2026-11-13):** relayed by the reviewer session, which put the question after Mark asked "Why skips?" of the skip-listed duplicates under Oxigraph's crates (`rand` 0.9 under `oxrdf` 0.3.5 and `quick-xml` 0.37 under `oxrdfxml` 0.2.5, both at their latest releases). His words: "If we have to patch and fork the snot out of these crates to get them in line with a unified stack, then we'll do it like we did wgpu. One version, latest version, no duplicates, unafraid to patch or fork if needed to complete standards compliance or ensure the latest, unified version." And: "Pure rust, data orientation. If no path exists with existing crates, we'll make our own. If only inefficient paths exist, we'll make our own." On stale holders in the family's own repositories: "Update freely." Two cards. Crypto-domain crates held by third parties at their latest release: "Version ports with vectors", so such a crate may be patched only to move its dependency versions and adapt the calls, never its algorithm code, and only when its own test vectors pass unchanged; otherwise its skip stays until upstream moves. Where patched third-party crates live: "2, in mark-ik. If it only contains patches and has no greater addition being considered", so a patch-only fork is one repository per crate under the mark-ik account, as wgpu is, not a copy under `support/patches` and not one shared patches repository. So every `[[bans.skip]]` in a `deny.toml` is a stopgap, not an end state: the reviewer's inventory across origin mains counts 263 skipped versions over 208 crates in 11 repositories (34 in Mere, 44 of the crates crypto-domain), and its removal plan (the family's own holders first, then third-party bounds, then forks) comes to the first reader before any lane touches Mere. First reader's reading, listed to Mark: `mere-rdfc` (P6 L2, declared-lens D11) is not a patch-only fork; it carries oxrdf's RDFC code with its own interner, budgets and spec fixes, a greater addition, so it stays a crate of Mere's own; the rudof patch D143 placed under `support/patches` is the existing thing this ruling may move, decided in the removal plan. Outcome: refines D137, D139.

  Links: area The stack · draws on engine-split D137, engine-split D139, engine-split D143 · plans engine-split P6 · summary One version of every crate, the latest: skips are stopgaps, family holders update freely, third-party crates are patched or forked (crypto crates only by version ports that pass their own vectors), and patch-only forks live one per repository under mark-ik.

- **D145. P8's "the engine" is the Mere workspace (Mark, 2026-11-13):** P8's first done-condition reads "neither product pins `mere.git` for anything but the engine". At Turnstone and Knot `origin/main` the remaining `mere.git` rows name `mere-kernel`, `pandect` and `catchment`, Mere workspace crates but not the `mere` engine crate, so the condition turned on whether "the engine" meant the crate or the workspace. Ruling: "i would say the mere workspace, like the genet workspace". So a product may take any crate of Mere's workspace from `mere.git`, as it takes Genet's crates from Genet's; what P8 removes is any pin of `mere.git` for something that has left for Graphshell, Inker or Seiche, or a reading pin of an old Mere revision for a moved crate. Outcome: refines P8's done-condition reading.

  Links: area The stack · draws on engine-split D4 · plans engine-split P8 · summary P8's "anything but the engine" means anything outside Mere's workspace: products may take Mere's workspace crates from mere.git, as they take Genet's from Genet.

- **D146. P8 moves the kernel's surface half, after the contract (Mark, 2026-11-13):** P8 assessment F1 (`Code/testing/engine-split/p8_assessment.md`). D59 deferred `mere-kernel`'s split with "the split follows the engine-to-workspace contract"; D141 has the kernel's re-exports and `kernel::rdf` "leave with the kernel at P8"; declared-lens L7 leaves `predicate_declarations.rs` in the kernel "until P8 moves it"; P8's own text named none of it. Asked whether P8 includes the move: "Yes, after the contract (Recommended)", against "No, a later phase". So P8 writes the contract and passes its three probes first, then moves the kernel's surface half to Graphshell as its last step, and lens L7's removal of the workspace enums rides on that move. Outcome: refines P8's scope; applies D59, D141.

  Links: area The stack · draws on engine-split D59, engine-split D141 · plans engine-split P8 · summary P8 ends by moving mere-kernel's surface half to Graphshell, after the engine-to-workspace contract and its probes.

- **D147. P8's third probe tests content: an arrangement edit leaves every Resource-stratum quad unchanged (Mark, 2026-11-13):** P8 assessment F5. The probe "an arrangement edit leaving the revision alone" reads two ways: arrangement as view state (`set_view` writes at the current journal cursor without advancing it, `graph_session.rs:1875-1900`), or arrangement as graph edges (`FrameMember`, `TileGroup`, `SplitPair`, Surface stratum, exported as RDF, and P7's "a layout grouping exports as RDF"), which are journal edits and do move the cursor. Offered: "Resource quads unchanged (Recommended)", "Arrangement is view state", "Per-stratum revision". Ruling: "I'm ok with 1. Are you considering different strata different views with entities/resources/local content (another strata; locally saved content?) connected by edges? Eh. 1 is probably fine". So an arrangement edit may advance the cursor, and the probe compares a digest of the Resource-stratum quads before and after, which must be equal; one revision counter stays. His question about strata as views over entities, resources and locally saved content is not taken up here and is noted under Open questions' successors if it returns. Outcome: refines P8's done-condition reading.

  Links: area The stack · draws on engine-split D44, engine-split D145 · plans engine-split P8, engine-split P7 · summary P8's arrangement probe checks that an arrangement edit leaves every Resource-stratum quad unchanged, not that the cursor stays put.

- **D148. A revision is named by session and journal cursor locally, and by the journal-prefix digest wherever it crosses (Mark, 2026-11-13):** P8 assessment F2. Four unrelated counters exist today: the journal cursor (built, tested, and D143's reading of "reopen the same revision"), the kernel's `ProjectionKey` counters (reset on reopen), the host's `projection_revision` (resets to 1 on open) and `scenotime::Revision` on the wire; D141 F13 held back an engine-minted id until P8, and muniment's `Journal::prefix_digest` already names a prefix by content. Mark asked the cost of hashing, whether an engine-minted id is the proper end state, and whether the cursor creates work to migrate from. Answered: `prefix_digest` re-encodes and BLAKE3-hashes every entry up to the cursor on each call (`eidetic/crates/muniment/src/journal/digest.rs`), so it is linear in history and unmeasured at 100k, and a running digest kept beside the journal makes each edit O(1); a minted id names nothing by content, needs storing and coordinating across replicas, and the family names packs by digest (linked-data-platform-lessons D22); a stored (session, cursor) fixes its prefix locally, so its digest can be computed later unless compaction drops the prefix. Ruling: "Cursor now, digest to cross (Recommended)", against the cursor only and the digest everywhere. So the engine mints no revision id (F13 stands); the host's counters derive from the cursor; the prefix digest, kept running, is the name used where a revision crosses a replica or device; P8's headless step measures both. Outcome: refines D141 F13 for P8.

  Links: area The stack · draws on engine-split D141, engine-split D143 · plans engine-split P8 · summary Revisions are session plus journal cursor locally and the running journal-prefix digest across replicas; the engine mints no revision id.

- **D149. Engine to host at frame rate: a snapshot keyframe, then deltas (Mark, 2026-11-13):** P8 assessment F4. Graphshell ships `SceneSnapshot` (epoch, a `u64` `Revision`, the dense scene) and refuses intents made against a stale revision; `IndexedDataset::refresh` already takes the sources an edit touched (0.3 to 1.7 ms per edit at 100k, against a 2.5 s rebuild). Mark asked which is cheapest and which syncs in real time: the snapshot is cheapest to build, deltas cheapest to run once edits are small, device-to-device sync already runs on journal entry deltas, and a keyframe with deltas is the shape that also streams to a remote host. Ruling: "Snapshot keyframe + deltas (Recommended)", against the snapshot only and a snapshot with a revision pair. So the snapshot stays for open and catch-up with its revision derived from the cursor (D148), and between keyframes the engine pushes touched-source deltas. Outcome: new.

  Links: area The stack · draws on engine-split D148 · plans engine-split P8 · summary The engine sends the host a scene snapshot as a keyframe and touched-source deltas between keyframes.

- **D150. The rudof fork is one `mark-ik/rudof`, taking every upstream release (Mark, 2026-11-13):** the SHACL fork assessment (`Code/testing/engine-split/shacl_fork_assessment.md`, F10 and F9) built D143's patch in scratch against rudof 0.3.39 (2026-11-10): `rudof_rdf`, `rudof_iri` and `prefixmap`, 7 files, +20/-13, turn the native-only `oxigraph`, `tokio` and `reqwest` rows into features and move `proptest` to dev-dependencies, so the native tree drops from 234 crates to 155 with no `oxigraph`, `oxhttp`, `hyper`, `tokio`, `reqwest`, `rustls` or `ring`, and upstream's behavior is unchanged with `sparql` on. The probe's example validates with one correct violation natively, and on wasm32 under node single-threaded. rudof's crates live in one upstream workspace and release together, so D144's "one repository per crate" had two readings. Ruling: "One mark-ik/rudof (Recommended)", against one repository per patched crate and one repository of extracted crates. So the fork is the whole rudof workspace under mark-ik, as `mark-ik/boa` and `mark-ik/p2panda` are, and D144's rule reads as one fork repository per upstream repository. On pace, against "when needed" and a fixed cadence: "Every release", so each rudof release is rebased onto the fork (three shipped in the nine days before the assessment). First reader's readings of the assessment's other forks, listed to Mark: the feature names `rudof_iri/http` and `shacl/sparql-constraints` (F1); `http` off by default, turned on by `rudof_rdf/sparql` (F2); native builds without `http` dereference as wasm builds do (F3); the fork also takes the measured dependency moves, `toml` 1 and dropping the unused `dashmap` and `getrandom` 0.4 rows, which leave SHACL adding no duplicate to Mere's graph (F8, by D144); ShEx waits, because it adds `nom` 7 beside 8 and `arrayvec` 0.5 beside 0.7 and so is not free by D142 (F7). Outcome: refines D143, D144.

  Links: area The stack · draws on engine-split D142, engine-split D143, engine-split D144 · plans engine-split P6 · summary rudof's SHACL is forked whole as mark-ik/rudof and rebased on every upstream release.

- **D151. The rudof fork grows to close SHACL-SPARQL (Mark, 2026-11-13):** assessment F4 and F5. Splitting `shacl`'s `sparql` feature (24 files, +113/-108, almost all one cfg rename) lets `sh:sparql` constraints run through a SPARQL implementation the caller supplies; a stub with a 45-line `QueryRDF` over `spareval` reported both violations with no `oxigraph` in the tree. Without the split, `sh:sparql` is skipped silently, not refused (one result where two are due), so the split goes in with the patch (F4, first reader, listed to Mark). But rudof's own harness ignores 18 of SHACL 1.0's 23 sparql tests (the SPARQL-based constraint components and pre-binding, which nothing in `shacl/src` parses), and its score on SHACL 1.2's 98 is unknown. Offered: "Score it first, then decide (Recommended)", "Grow the fork to close it", "Another library for that row" (purrdf). Ruling: "Grow the fork to close it". So the fork carries new code for the missing SPARQL-based features, which D144 says makes it more than a patch-only fork; it stays at `mark-ik/rudof` (D150), and the SHACL-SPARQL row is scored on `data-shapes` before and after the new code. Outcome: refines D143, D144.

  Links: area The stack · draws on engine-split D143, engine-split D144, engine-split D150 · plans engine-split P6 · summary The rudof fork takes new code to close the SHACL-SPARQL tests rudof skips, scored against data-shapes.

- **D152. rudof moves to oxiri 0.2 now, and a lane sizes an Oxigraph 0.5-line fork (Mark, 2026-11-13):** assessment F6. rudof takes `oxiri` 0.3.1 and Oxigraph's six crates in Mere's graph take 0.2.11, both at their latest releases; moving rudof to 0.2 is measured (one `#[from]` removed). Oxigraph's main branch has run as 0.6.0-dev since 2026-07-19 with `oxiri` 0.3.1, `rand` 0.10 and `quick-xml` 0.42, while releases ship from the 0.5 branch (0.5.13, 2026-10-22) and 0.6 has no date; tracking main means `oxrdf` 0.4-dev, `oxstr` and a rewritten SPARQL parser. Mark first asked "what do we lose? what could we gain by porting/forking oxigraph?", then, put back with those facts: "this dependency juggling sucks and doesn't seem to get what we want: standards compliance. do i have to... cobble together and own linked data for this?" Answered with the ledger: on Oxigraph's crates Mere scores RDF 1.1 syntax 579/579 and evaluation 412/414, RDF 1.2 181/182 and 85/87, SPARQL 1.1 evaluation 230/244 and 1.2 64/65, JSON-LD toRdf 439/449, none of the misses from a duplicate version and none from `oxiri` 0.2; the gaps are rows (JSON-LD expand, compact, flatten and fromRdf; SPARQL Update; SHACL-SPARQL; entailment; RDF/XML `parseType="Literal"`), owned row by row as `mere-rdfc` was. Offered: "rudof 0.2; own gaps by row (Recommended)", "rudof 0.2, measure a 0.5 port", "Own the RDF core". Ruling: "What would be the advantage to 3? 2 in the meantime." So the fork pins rudof to `oxiri` 0.2, and a lane measures a `mark-ik/oxigraph` fork of the 0.5 branch taking upstream main's `oxiri`, `rand` and `quick-xml` moves; if it lands, rudof's downgrade is dropped. The question of owning the RDF core stays open with Mark. Outcome: refines D144.

  Links: area The stack · draws on engine-split D144, engine-split D150 · plans engine-split P6 · summary rudof takes oxiri 0.2 for now; a lane sizes a fork of Oxigraph's 0.5 line with upstream's newer oxiri, rand and quick-xml; owning the RDF core is an open question.

- **D153. P8 fixes journal replay before ruling what a pinned view holds or the frame budget (Mark, 2026-11-14):** P8's headless measurement (instrument `crates/system/pandect/examples/history_cost/` on branch `p8-measure`, commit `e20e69771`; raw logs `Code/testing/engine-split/p8_measure/`) found replay quadratic in graph size: `graph_at` at the newest cursor takes 1.6 s at 1k nodes, 9.4 s at 2k, 48 s at 4k and 313 to 506 s at 10k on the development machine (278 s on the ThinkPad), so 100k projects to nine hours or more a call. Reopen costs the same, because `replay_from_with_baseline` re-replays the whole prefix for attribution and `graph_at` never reads a checkpoint; one session edit costs 350 to 490 ms at 10k against 0.006 ms on the bare kernel. Only resource edge and record entries grow (714 then 2,210 us at 1k then 2k); the likely cause, read from the code and not profiled, is replay admission calling `validate_handles_after` (`graph-kernel/src/graph/resource_content.rs`), which walks every resource edge and deserializes every resource's properties per write, the shape the statement-handle index fixed on the live path on 2026-11-10. Every timing carries its invariant and control (`graph_at(N)` equals the graph captured at N and differs one entry later; the pinned and refreshed datasets equal fresh builds), and the refresh rows reproduce quad index P4's on the ThinkPad within 3%. Offered: "Fix replay first (Recommended)", "Decide on today's numbers", "Spend the machine time". Ruling: "Fix replay first (Recommended)". So a kernel lane profiles and fixes replay admission and the session edit path, the instrument reruns unchanged at 10k and 100k, and only then do F3 (what a pinned view holds) and F6 (the frame budget) go to Mark. Outcome: refines P8's work order.

  Links: area The stack · draws on engine-split D148, engine-split D149 · plans engine-split P8 · summary Journal replay is quadratic, so P8 fixes it before ruling what a pinned view holds or the frame budget.

- **D154. The journal digest that crosses devices is a v2 chain (Mark, 2026-11-14):** D148 named "the prefix digest, kept running" and assumed a running digest makes each edit O(1). The measurement showed muniment's `prefix_digest` (Eidetic `crates/muniment/src/journal/digest.rs`) hashes the entry count before the entries, so no running hasher finalizes to it: matching it buffers the canonical bytes (about 500 B an entry, 300 MB at 100k) and finalizes in 54 to 85 ms at 100k, against 466 to 534 ms to recompute; the stored checkpoint `journal_digest` values are this v1. Put back as a contradiction of D148. Offered: "v2 chained (Recommended)", each entry's digest chaining the previous one, any cursor's name a lookup, about 1 us an append and 32 B an entry (19 MB at 100k); "v2 count last", O(1) only at the newest cursor; "Keep v1". Ruling: "v2 chained (Recommended)". So muniment gains a v2 definition under a new domain string, a chain over the canonical entries, with every cursor's digest kept; v1 checkpoint digests are recomputed as v2 at reopen. Outcome: refines D148.

  Links: area The stack · draws on engine-split D148 · plans engine-split P8 · summary A revision crosses devices named by a chained v2 journal digest, so any cursor's name is a lookup.

- **D155. Oxigraph is forked as `mark-ik/oxigraph` on its 0.5 line, with upstream's newer oxiri, rand and quick-xml and its RDF/XML literal fix (Mark, 2026-11-14):** the lane D152 asked for (`Code/testing/engine-split/oxigraph_port_assessment.md`, raw output beside it) ported the eight Oxigraph crates in Mere's graph from their crates.io 0.5-line sources to `oxiri` 0.3.1, `rand` 0.10.3 and `quick-xml` 0.42.0, mirroring upstream main's `d14ac0b5c`, `79554fa05`, `8df60614e` and the quick-xml commits: 17 files, +518/-406, with versions and signatures kept on the 0.5 line, though the re-exported `oxiri` types become 0.3 types. Every crate's own tests pass with identical counts; Mere compiles unchanged on native and wasm32; the conformance harness reproduces the ledger unpatched and moves one row patched, JSON-LD toRdf from 439/10/18 to 443/6/18. The rand 0.9 family leaves Mere's graph (its three skips stop matching), duplicates fall from 23 to 17 natively, and an `oxiri` 0.2/0.3 duplicate appears until Mere's and Eidetic's `oxiri` rows move (Mere's needs six lines in `Link::resolve`, measured). The six 0.5.x releases since April touched none of the patch's hunks. Four cards. "Yes, create and land (Recommended)", against waiting for Oxigraph 0.6. The base: "0.5 branch tip (Recommended)", `8cdb53e6f`, one commit past v0.5.13 (a sparopt correctness fix), against the tag. Upstream main's RDF/XML fix `d4c8140b9` (not on the 0.5 line), measured to take RDF 1.1 evaluation to 414/414 and RDF 1.2 to 87/87: "Take it into the fork (Recommended)", against keeping the fork to the version moves. And the rudof fork (D150), held for this lane: "Yes, now (Recommended)", at rudof's v0.3.39 release; with the Oxigraph fork rudof builds on `oxiri` 0.3.1, so D152's 0.2 pin goes and only its one-line `#[from]` removal stays. So the fork carries more than version patches, as D151's does for rudof. First reader's readings, listed to Mark: the fork ports the whole upstream workspace, as D150 does for rudof (F6); Eidetic's `oxiri` row moves first, then Mere's with the port, so no skip is added (F4); Mere's wasm rows move to `getrandom` 0.4 and drop `getrandom02` with it, measured to remove `getrandom` 0.2 and 0.3 (F5). Outcome: refines D144, D152.

  Links: area The stack · draws on engine-split D144, engine-split D150, engine-split D152 · plans engine-split P6 · summary Oxigraph is forked on its 0.5 line at the branch tip with newer oxiri, rand and quick-xml plus the RDF/XML literal fix, and the rudof fork is created now.

- **D156. Replay admission reads the handle index; the session edit's check compares typed values (Mark, 2026-11-14):** the lane D153 asked for (branch `kernel-replay`, raw output in `Code/testing/engine-split/p8_replay/`) confirmed the suspect: `validate_handles_after` was 98% of replay at 1k to 4k. Admission now asks the live statement-handle index whether the write's own handles collide, and runs the whole-graph rule only to name the handle of a write that does; a second scan in `set_resource_edges_between` went the same way. On the quiet ThinkPad, `graph_at` at the newest cursor fell from 278 s to 171 ms at 10k and takes 1.9 s at 100k, linear from 1k; reopen is 0.9 s at 10k and 10.3 s at 100k, because it and `graph_at` still replay from the baseline. 632 kernel and 307 pandect and mere tests pass, three new. The session edit was not admission-bound: at 10k it costs 350 ms and at 100k 3.6 s, about 80% building two whole-graph JSON states and comparing them, 12% two clones. Three cards. The edit's check: "Typed compare (Recommended)", comparing snapshot and facets as typed values, about 60 to 65% off and still the whole-graph guarantee, with an equivalence test against the JSON comparison for floats, skipped fields and map types; against comparing only the touched parts (a new record of the closure's writes), debug builds only, and keeping it. Legacy migration, whose literal writes still ran the whole-graph rule: "Use the index (Recommended)", since the settle check still refuses anything left colliding; against exact behaviour. Graphs that already break the handle rule, which only an unchecked load (`Graph::from_snapshot`, about 210 call sites in four repositories) or a crate-internal facets write can make, and on which a write that does not touch the collision is now admitted: "Accept, check merge (Recommended)", adding a whole-graph check where `merge.rs` builds a graph from a merged snapshot; against accepting with no check, a known-valid flag, and checking every load. Outcome: refines D153.

  Links: area The stack · draws on engine-split D153 · plans engine-split P8 · summary Journal replay is linear through the handle index; the session edit's check compares typed values, migration uses the index, and merges get a whole-graph check.

- **D157. The session edit's check compares serialized bytes; a colliding merge is refused by admission, proved by a test (Mark, 2026-11-14):** D156's typed compare came back from the lane (branch `kernel-replay`): typed equality is not the JSON check. Six legacy image fields on `PersistedNode` are `skip_serializing`, so JSON ignores them and a derived `==` would not; about six float fields (edge decay, coupling strength and factor, field-region points, scroll) have no finiteness check, and JSON writes NaN and infinity as null, so a stored NaN would make a typed `==` call every later edit unreplayable; and `GraphSnapshot` has no `PartialEq`. Put back as a contradiction with deriving and emulating as the options. Mark: "No alternatives aside from derivation, emulation...?" Put back with four, from the 10k profile (`to_snapshot_at` 2 x 81 ms, building the JSON values 2 x 191 ms, comparing them about 250 ms): "Compare bytes (Recommended)", serializing both states with the same serde straight to bytes or a hasher, the JSON check's semantics exactly with no value trees; hand-written JSON rules; a capture-only edit API that makes the check unnecessary; and a maintained graph hash. Ruling: "Compare bytes (Recommended)". D156's merge card was the first reader's misreading: `merge.rs:253` and `:263` are test helpers, and the production `import_edits` builds no graph and returns edits that pass admission one at a time when applied. Put back: "Leave it, add a test (Recommended)", against `import_edits` returning a `Result` and a check in the test helpers. D156's migration ruling is done on the branch (`8988e841b`). Outcome: refines D156.

  Links: area The stack · draws on engine-split D156 · plans engine-split P8 · summary The session edit's replay check compares serialized bytes, and a colliding merge is left to admission with a test.

- **D158. The v2 chained digest is in muniment, and the chain is held in memory, rebuilt at open (Mark, 2026-11-14):** the lane D154 asked for landed on Eidetic main (`7a14603` pins v1 with known-answer vectors before any edit, `1dba523` adds v2) and Mere main (`0d6431224`, pandect's checkpoints carry `journal_digest_version: 2`). v2 is BLAKE3 key derivation under `"muniment journal prefix digest v2"`, `d_0 = H(empty)`, `d_(i+1) = H(d_i || le64(len c_i) || c_i)` over the canonical entries v1 hashes, with no count hashed; its definition is in `crates/muniment/src/journal/chain.rs`. Measured on a loaded machine: exactly 32 B an entry (19.2 MB at 600k entries, Mere's 100k-node scale), an append of 2 to 10 us (the canonical encoding, which v1 also pays; the chain step alone measured 1.1 to 1.3 us on Mere's entries), a lookup of 2 to 8 ns, and a whole build of 0.8 s (flat entries) to 5.1 s (mapped) at 600k. 98 muniment and 207 pandect tests pass, v1 vectors unchanged. One card: "In memory, rebuilt (Recommended)", pandect holding one chain a session built at open, against persisting it beside the journal and caching it inside `Journal`. First reader's readings, listed to Mark: v2 is additive (`Journal::chain_digest`, `DigestChain`), `prefix_digest` staying v1; a v1 checkpoint is read by its v1 digest and rewritten as v2 at the next checkpoint, open writing nothing; Eidetic lands before Mere, with no branch rows. Outcome: refines D154.

  Links: area The stack · draws on engine-split D154 · plans engine-split P8 · summary Muniment's v2 chained digest lands and pandect holds the chain in memory, rebuilt at open.

- **D159. Consumers take the Oxigraph fork through the same patch rows as Mere, and the fork takes upstream's rdf-tests bump (Mark, 2026-11-14):** the forks D155 called for are pushed: `mark-ik/oxigraph` branch `mark-ik/0.5` at `8dad126fa`, each commit a `cherry-pick -x` of upstream's own, every crate's tests at the assessment's counts; `mark-ik/rudof` branch `mark-ik/main` at `9eeed8538`, from the `0.3.39` tag, on the Oxigraph fork with `oxiri` 0.3.1, its SHACL closure at 148 packages against 228 unpatched. Eidetic's `oxiri` row moved first (`373b8b0`), then Mere took the fork in `[patch.crates-io]` (`24645406a`): the ledger moves JSON-LD toRdf to 443/6/18, RDF 1.1 evaluation to 414/0/0 and RDF 1.2 to 87/0/0, and six skips leave `deny.toml`. A patch does not reach consumers. Without it a consumer carries `oxiri` 0.2 and 0.3 and `rand` 0.9 and 0.10 and misses the ledger gains, and its wasm members likely fail (not measured). Two cards. "Patch rows everywhere (Recommended)": Graphshell, Turnstone and Knot add the same ten rows when they take Mere, as Graphshell and Turnstone do for vello; against git rows in Mere's members. Upstream's `d4c8140b9` also moves the `testsuite/rdf-tests` submodule 40 commits: "Take the bump, run suite (Recommended)", anything else the fork's suite then fails coming back as a fork; against keeping 0.5's pointer. First reader's reading, listed to Mark: rudof's wasm `getrandom` rows move to the workspace's 0.4, as F5 read for Mere. Open: whether the forks carry an `UPSTREAM.md`, as `mark-ik/p2panda` does. Outcome: refines D155.

  Links: area The stack · draws on engine-split D155 · plans engine-split P6 · summary Consumers take the Oxigraph fork through Mere's ten patch rows, and the fork takes upstream's rdf-tests bump.

- **D160. The fork ignores the six SPARQL tests the newer rdf-tests adds while their port is sized, and both forks carry an `UPSTREAM.md` (Mark, 2026-11-14):** D159's rdf-tests move (`mark-ik/oxigraph` `c4575594`) passes the four RDF/XML literal tests the fork's own suite failed (363 of 363 RDF/XML results, from 357) and newly fails six SPARQL tests the 0.5 peg parser never handled: `case-insensitive-booleans`, `codepoint-esc-01-bad`, `-03-bad`, `-08` and `-09`, and `select-variable-reuse`, the last already Mere's one SPARQL 1.2 evaluation fail (64/65). Upstream fixes all six (`c29be036`, `3a80a8b9`, `c0f77340`) only on main's rewritten parser, so none cherry-picks. Put back as a fork. "Ignore six, size the port (Recommended)": the six go in the testsuite's ignore lists naming their upstream fixes (`f33a89c4`; the suite then passes whole), and a lane sizes porting them to the 0.5 parser before anything is ported; against porting now, ignoring with no port until Oxigraph 0.6, and dropping the move. And "Yes, both forks (Recommended)" for an `UPSTREAM.md` in each, as `mark-ik/p2panda` has: base, carried commits with their upstream sources, known gaps and how to move the fork (`mark-ik/oxigraph` `518f9290`, `mark-ik/rudof` `9f03f5fe`); against leaving it to the log. Also landed this day: D153 to D157's replay work on Mere main (`db81f7d37` to `a2397efc9`, the history_cost instrument held back), where the session edit fell from 412 to 163 ms at 10k and from 4.3 to 2.05 s at 100k on the ThinkPad, about two-thirds of what remains being snapshot and serialization and one-fifth clones. Outcome: refines D159.

  Links: area The stack · draws on engine-split D159 · plans engine-split P6 · summary The Oxigraph fork ignores six SPARQL tests its parser fails while a port is sized, and both forks carry an UPSTREAM.md.

- **D161. P8's views: a live index refreshed per edit and pinned views rebuilt from the nearest checkpoint; a refresh fits half a frame; an edit at 100k targets 100 ms; a refused import refuses its whole change (Mark, 2026-11-14):** P8 assessment F3 and F6, held for the replay fix (D153), put with its measurements (the ThinkPad, `Code/testing/engine-split/p8_replay/`). F3, what a view cites and holds: pinning by rebuilding from `graph_at` costs 3.7 to 4.1 s at 100k nodes (0.36 to 0.38 s at 10k); keeping a live index fresh costs 1.4 to 6.3 ms an edit at 100k; and `graph_at` replays from the baseline, though the newest checkpoint is 0.19 s from live against 1.9 s. "Live index + pinned rebuild (Recommended)": the live view holds an index refreshed per edit, a pinned or historical view cites (session, cursor) and is built from `graph_at` on demand and kept while pinned, and `graph_at` starts from the nearest checkpoint; against the same without the checkpoint work, rebuilding every view, and a live index only. F6, the frame budget: per D149 what runs at frame rate is applying deltas to the held index. "<= 8 ms (half a frame) (Recommended)" for a refresh after one edit at 100k nodes, which today's 1.4 to 6.3 ms meets; against one 60 Hz frame (16.7 ms), a quarter frame (4 ms) and a relative 5% bound. The session edit, not per frame, takes 163 ms at 10k and 2.05 s at 100k after D157, about two-thirds the replay check's two whole-graph snapshots and their serialization and one-fifth two clones, the edit itself 2 ms: "<= 100 ms at 100k (Recommended)", which needs the check to stop being whole-graph; against 1 s and no target yet. And found by D156's lane: pandect's `apply_now` applies deltas with `let _ =`, so a delta admission refuses during a session-level import is dropped silently while the rest commits: "Refuse the whole change (Recommended)", the caller getting the error naming the handle; against committing the rest with a report, and leaving it. Outcome: refines D157 (the edit target), new for F3, F6 and the import.

  Links: area The stack · draws on engine-split D148, engine-split D149, engine-split D153, engine-split D157 · plans engine-split P8 · summary A live index refreshed per edit, pinned views rebuilt from the nearest checkpoint, an 8 ms refresh budget, a 100 ms edit target at 100k, and a refused import refuses its change.

- **D162. The Oxigraph fork carries the six SPARQL fixes, one commit per upstream fix, escapes through the testsuite flag (Mark, 2026-11-14):** the lane D160 asked for (`Code/testing/engine-split/sparql_port_assessment.md`) measured all six cheap on the 0.5 parser: `case-insensitive-booleans` is two lines (`BooleanLiteral` takes the case-insensitive keyword rule, as upstream `c29be036` does); `select-variable-reuse` is one line in `build_select` (SPARQL 1.2 section 11.4) and takes Mere's SPARQL 1.2 evaluation row from 64/65 to 65/65, measured; and the four codepoint-escape tests fail only because the fork's testsuite enabled spargebra's `standard-unicode-escaping`, which Mere never enables and already passes. Three cards. "All six (Recommended)", against only `select-variable-reuse` and none. "Testsuite flag (Recommended)", one manifest line keeping spargebra's features those of 0.4.8, against deleting the feature as upstream `3a80a8b9` does. "One per upstream fix (Recommended)", against one squashed commit. So `mark-ik/0.5` carries `26d0720c`, `66177af1` and `cd71d9d7`, its testsuite runs with no ignores of the family's, and `UPSTREAM.md` lists them to drop at 0.6. Outcome: refines D160.

  Links: area The stack · draws on engine-split D160 · plans engine-split P6 · summary The Oxigraph fork carries the six SPARQL fixes as three small commits and its testsuite runs with no family ignores.

- **D163. One replay point at the stored checkpoint, an owned `PinnedView`, and whole refusal for the import-shaped paths (Mark, 2026-11-14):** the lane D161 asked for (`Code/testing/engine-split/p8_views/`) landed `graph_at` starting from a replay point held at the stored checkpoint, a graph plus the statement attribution a baseline replay carries to it, used when it lies at or before the cursor and its v2 digest verifies (`422e15b34`), and `apply_now` refusing a change with a refused edit whole, the error naming the edit and the handle (`81b426cb1`). On the ThinkPad at 100k `graph_at` at or after the checkpoint fell from 1.9 s to 0.57 to 0.60 s and a pin from 3.8 s to 2.3 s, 1.7 s of it building the `IndexedDataset`; a refresh after one edit is 1.4 to 6.2 ms against D161's 8 ms; holding the point costs about 1 GB of peak memory at 100k (78 MB at 10k). Four cards. How many points: "One point, as built (Recommended)", mirroring the store's one checkpoint; against K recent points in memory, several stored on disk, and log-spaced points. The pin API, which Mere lacked: "Owned PinnedView (Recommended)", `GraphSession::pin(cursor)` returning an owned view (session, cursor, v2 digest, graph and index) released on drop, the holder deciding how many; against a bounded session registry and a host-side cache. The other paths that dropped a refused delta: "Import-shaped only (Recommended)", `apply_deltas` and the `transact_*` paths refusing whole, `revert` still reverting what it can; against all of them and leaving them. Reopen at 100k (9.85 s: journal load 3.1 s, checkpoint read 3.5 s, attribution prefix replay 1.8 s): "Keep it for now (Recommended)", the larger costs being format work for their own round; against storing attribution beside the checkpoint and skipping the replay when no tail entry consults it. First reader's readings, listed to Mark: the refusal stays `SessionError::Validation` naming the handle, no typed variant; `graph_at` keeps its whole-graph handle check (about 0.4 s at 100k) as a guarantee. Outcome: refines D161.

  Links: area The stack · draws on engine-split D161 · plans engine-split P8 · summary graph_at starts from one replay point at the stored checkpoint, pins are owned PinnedViews, and the import-shaped paths refuse whole.

- **D164. The 100 ms edit is reached by structural sharing with a pointer-diff check (Mark, 2026-11-14):** the assessment D161 asked for (`Code/testing/engine-split/edit_latency_assessment.md`, patches and ThinkPad logs beside it) found the card's "stop being whole-graph" necessary but not sufficient: with no check at all an edit costs 364 to 390 ms at 100k, one deep clone (230 ms) and freeing the old graph (147 ms), so comparing only touched parts, a capture-only API and a maintained hash all miss. A prototype putting graph entries behind `Arc` with copy on write, the check comparing only entries whose pointers moved, measured 57 ms an assert or withdraw at 100k (5.1 ms at 10k) against 2,006 ms, keeping the whole-graph guarantee (869 tests pass; both unjournaled-write tests still refused), Mere only, no consumer edits; sharing the facet store and three index maps whole left a facet set at 229 ms and a node add at 567 ms. Four cards. "Sharing + pointer diff (Recommended)", against capture-only on shared clones (28 ms, the check moving to tests, about 44 closure sites), editing in place with an undo log, and relaxing the target. "Per entry, persistent where needed (Recommended)": every store shared per entry, a persistent map only where a probe shows one is needed (today the handle index, 8.4 ms of the remaining 16 ms clone), a new dependency coming back as a question; per-entry facets change periplus's `FacetStore` in Eidetic first, landed before Mere; against std maps only and persistent maps everywhere. "Per-entry bytes (Recommended)": changed entries compare as their serialized bytes, D157's semantics exactly, pinned by an equivalence test; against raw entries. "Accept, measure in the lane (Recommended)": `to_snapshot_at` was 28 to 33% slower in the prototype, so the lane measures save, checkpoint and publish before and after, a large regression coming back; against sharing only where clones cost. Outcome: refines D161.

  Links: area The stack · draws on engine-split D157, engine-split D161 · plans engine-split P8 · summary Session edits reach 100 ms at 100k through per-entry structural sharing and a pointer-diff check comparing changed entries as bytes.

- **D165. Consumers' Oxigraph patch rows are generated by `house` from Mere's patch table and checked for drift (Mark, 2026-11-14):** carded in the stickleback session ("Linked data platform research brief"), not this plan's round. Measuring D159's rows in Graphshell, Knot and Turnstone found: with them each holds `oxiri` 0.3.1 only and `quick-xml` 0.37 leaves; Graphshell's `mere-view --features query` on wasm32 failed before (getrandom 0.3 with `wasm_js` through rand 0.9 through crates.io oxrdf) and passes after; Turnstone's `graphshell-web` gets past that and stops at an unrelated `cubecl-runtime` 0.12.0-pre.2 import, gated off wasm and previously hidden; Turnstone needs the rows in two manifests (the root and the standalone wasm workspace `ports/graphshell/web`); Knot's graph holds five of the ten crates. Woodshed, Cleromancy and Isocosm also carry `oxiri` 0.2 beside 0.3 through the same five crates, outside D159's three. Measuring also found the fork's `md-5`, `sha1` and `sha2` ranges (`>=0.10,<0.12`) mix majors against a lock that holds sha2 0.10, and spareval does not compile; the bounds are now 0.11 (`mark-ik/oxigraph` `e1526eb2`, one version by D144). Asked how the fork reaches consumers, against "Rows in every consumer, as D159 ruled" and "Mere names the fork by git": "Have `house` write the rows": "As D159, but the rows are generated: `house` reads Mere's patch table and writes the matching rows into each consumer, with a check that fails when they drift. No hand-copied rows; one more thing `house` does. It would be built before the remaining consumers are touched." So Mere's root `[patch.crates-io]` is the source every consumer is checked against, a change to its fork rows failing consumers' `house patches --check` until they regenerate; `house patches` is built in Eidetic before Graphshell, Knot and Turnstone take rows. Outcome: refines D159.

  Links: area The stack · draws on engine-split D144, engine-split D159 · plans engine-split P6 · summary Consumers' Oxigraph patch rows are generated by house from Mere's patch table and checked for drift.

- **D166. The operation path refuses whole, `transact_live` refuses whole and merge-in reports what it drops, a pin builds its index lazily, and a pin's drop cost is the holder's (Mark, 2026-11-14):** the lane D163 asked for (`Code/testing/engine-split/p8_pins/`) built `GraphSession::pin(cursor)` returning an owned `PinnedView` (session, cursor, v2 digest, graph and indexed dataset, released on drop) and made `apply_deltas`, `transact_deltas` and `transact_deltas_published` refuse a change with a refused edit whole, `revert` unchanged; no caller in Mere, Graphshell, Turnstone, Knot or Woodshed relied on partial application. On the ThinkPad at 100k a pin costs 2.28 to 2.36 s, 1.7 to 1.8 s of it building the index, and dropping one 0.415 s on the dropping thread (36 ms at 10k). Four cards. The lane judged `transact_operation_published` import-shaped (deltas built outside the session, the commit of `transact_deltas_published`) and made it refuse whole before the owner's `validate` runs: "Keep it (Recommended)", against dropping that commit. Two paths still dropped a refused delta: `transact_live` (Graphshell's observed commands, whose facet set can refuse) and merge-in, which unlike `revert` reported nothing: "Live refuses; merge reports (Recommended)", `transact_live` refusing whole and merge-in applying what it can and reporting the refused parts as `revert`'s kept parts do; against both refusing whole, only `transact_live`, and leaving both. "Lazily, on first read (Recommended)": `pin` costs the `graph_at` part (about 0.6 s at 100k) and the first `dataset()` read builds the index, as Graphshell's held views do; against building it at pin time and two constructors. "Holder's job, documented (Recommended)": `PinnedView` stays plain, its docs give the drop cost, and a host that cannot wait drops it on a worker; against pandect freeing off-thread and accepting without a note. First reader's readings, listed to Mark: `pin` takes the cursor only and the view carries its session; a cursor past live or with no replay is `CursorOutOfRange`, as fork's is. Outcome: refines D163.

  Links: area The stack · draws on engine-split D161, engine-split D163 · plans engine-split P8 · summary The operation path and transact_live refuse whole, merge-in reports what it drops, pins build their index lazily, and a pin's drop cost is the holder's.

- **D167. Persistent maps (rpds) close the last 35 ms, the five whole-shared or plain stores are ratified, and publication is assessed next (Mark, 2026-11-14):** the lane D164 asked for (`Code/testing/engine-split/edit_sharing/`; Eidetic `periplus-shared`, Mere `edit-sharing`) shared graph entries per entry behind `Arc`, both facet stores per node in periplus, and made the replay check compare only the entries two graphs do not share, as their persisted bytes, falling back to the whole states where the walk cannot vouch. On the ThinkPad every edit kind fell from about 2,000 ms to 130 to 137 ms at 100k (about 183 to 13 ms at 10k); the equivalence test against D157's whole-graph bytes never disagreed and both unjournaled-write tests are still refused, failing with the check off; `to_snapshot_at`, save and checkpoint did not regress. The rest is two whole-graph clones and drops an edit (31.7 ms and 31.0 ms each), mostly five per-entry maps: the handle index, both facet stores, the URL index and the resource-to-surface index. Three cards. "rpds for the five maps (Recommended)", estimated 30 to 40 ms for every edit kind, rpds 1.2.1 adding only archery, the facet stores changing in Eidetic again; against sharing whole containers (55 to 95 ms), freeing off the edit's thread (about 70 ms), and accepting 130 ms. imbl was not offered: it adds rand_core 0.9 beside 0.10 (D144). "Ratify as built (Recommended)": the shown-resource map, import records and navigation history shared whole, membership lifetimes and periplus's id index left plain; against navigation history per entry through hodograph. The lane found publication already quadratic on main (14 s at 10k, about 28 minutes at 100k) and Graphshell's guest authority paying a 537 ms candidate encode per edit at 100k (about 1.6 s with admission claimed): "Assess it next (Recommended)", a measuring lane in Mere finding where publication goes quadratic, the guest encode noted to Graphshell; against recording both for later. First reader's reading, listed to Mark: the lane built Mere against the unlanded Eidetic branch with a lane `CARGO_HOME` patching periplus and muniment, so Eidetic lands first and Mere's commits are rebuilt by a fresh resolve against Eidetic main before landing. Outcome: refines D164.

  Links: area The stack · draws on engine-split D144, engine-split D161, engine-split D164 · plans engine-split P8 · summary Persistent maps close the edit's last 35 ms, five stores stay whole-shared or plain, and quadratic publication is assessed next.

- **D168. The read paths are fixed before the sharing work lands, within 10% of main at 100k (Mark, 2026-11-14):** D167's lane (`Code/testing/engine-split/edit_sharing/`) put periplus's `FacetStore` in an rpds ordered map (Eidetic `694a855`) and Mere's handle, URL and Resource-to-Surface indexes in rpds maps (`3e2d4d336`), every writer through the in-place forms since rpds's `insert` and `remove` return a new map. On the ThinkPad every edit kind at 100k is 29 to 52 ms (132 to 138 ms before rpds, about 2,050 ms on main), the whole-graph clone 7.4 ms against 31.9; tests, the equivalence test and both escape tests with their control pass. The read paths that walk or rebuild the whole graph slowed at 100k: `to_snapshot_at` 344 to 458 ms (+33%), save +20%, checkpoint +21%, `graph_at` +26 to 31%, a pin +12%, reopen +13%, Graphshell's guest encode +28% (7 to 19% at 10k), from one lookup per Resource into the trees and maps rebuilt one insert at a time. D164 had said a large regression comes back. "Fix reads, then land (Recommended)": the lane tries walking the facets in order beside the Resources and building the maps in bulk on load and replay, re-measures, and the work lands together; against landing now with the read work after, and accepting the cost. The bound: "<= 10% (Recommended)" slower than origin/main at 100k for `to_snapshot_at`, save, checkpoint, `graph_at`, pin and reopen; against 5%, 20% and no bound. Outcome: refines D164 and D167.

  Links: area The stack · draws on engine-split D164, engine-split D167 · plans engine-split P8 · summary The sharing work's read paths are brought within 10% of main at 100k before it lands.

- **D169. Merge-in returns `Merged { applied, refused }`, each refusal its edit's position, its part where it has one, and the reason as text (Mark, 2026-11-14):** D166's lane (`Code/testing/engine-split/p8_pins/`) made `transact_live` refuse whole (`1d5f236c9`; its one outside caller, Graphshell's `apply_observed_commands`, is called only by its own tests), built a pin's index on the first `dataset()` read (`74ca320c7`) and documented the drop cost (`79a73fc31`); on the ThinkPad at 100k a pin read only as a graph costs 0.57 to 0.60 s and drops in 0.11 s, an indexed one 2.3 to 2.4 s and 0.42 s. It returned merge-in's report as a fork: `apply_merge` returns `Result<Applied, SessionError>`, `Applied` is Copy and returned everywhere, and Graphshell's one caller ignores the value. Four cards. Where: "New Merged return (Recommended)", like `Reverted`; against a field on `Applied` and a separate accessor. The entry: "Refused { part, reason } (Recommended)", shaped like `DroppedChoice`; against reusing `Kept` with an empty `by` and the refused delta itself. An edit `part_of` gives no part for, such as merge's derivation record: "Optional part + edit position (Recommended)"; against position only and a partless refusal refusing the merge whole. The reason: "Text, as DroppedChoice (Recommended)", the `ContentError` text naming the handle; against a typed `ContentError`. Outcome: refines D166.

  Links: area The stack · draws on engine-split D166 · plans engine-split P8 · summary Merge-in returns Merged with each refused edit's position, optional part and reason text.

- **D170. periplus's `FacetStore` moves to rpds's hash trie to close the cursor before the checkpoint (Mark, 2026-11-14):** D168's lane (`Code/testing/engine-split/edit_sharing/`) walked facets in order beside the Resources and built maps in bulk on load (Mere `a4756eb4c`, `379ba9ff3`; Eidetic `230eb8c`). Against a fresh origin/main run in the same ThinkPad session at 100k: `to_snapshot_at` +4.3%, save -1.3%, checkpoint +1.0%, reopen +7.9%, `graph_at` and pin at or after the checkpoint 46 to 48% and 3.5 to 4.3% faster, edits 29 to 52 ms, refresh 1.4 to 1.7 ms; but at a cursor before the checkpoint `graph_at` +20.7% and pin +13.5%, replaying about 300k entries one write at a time, each walking `FacetStore`'s rpds red-black tree (a benchmark at 100k: random get 54 ms against 15 ms for std `BTreeMap` and rpds's hash trie). At 10k the snapshot paths are also 6 to 18% over, outside the bound's scale. "FacetStore on the hash trie (Recommended)": the same crate, serde bytes, Debug and equality unchanged and pinned by the vector, `FacetStore<Id>` gaining an `Id: Hash` bound (Mere's Uuid, Knot's `String`, periplus's spine id), an ordered walk becoming collect-and-sort; against a whole-node write API (estimated 40 to 60 ms, likely short) and accepting the cursor before the checkpoint over the bound. Outcome: refines D168.

  Links: area The stack · draws on engine-split D168 · plans engine-split P8 · summary FacetStore moves to rpds's hash trie so replay from the baseline meets D168's bound.

- **D171. Publication's two quadratics are fixed, Eidetic's first; held writes are skipped on both paths; preflights go light; the reload check waits for sharing; superseded records are assessed now (Mark, 2026-11-14):** D167's lane (`Code/testing/engine-split/publish_assess/assessment.md`) found two quadratics under a linear floor. In memory, pandect's `prepare_recorded_graph` scans every Resource edge per Resource (`write.rs:133-141`, 97.3% of a 100k publication, n^2.0 to 2.5) and every shown binding per Surface (`:109-115`), `:99-105` the same scan over Surface edges; on disk, muniment's `DirectoryBackend` checks each put against every planned path (Eidetic `directory_backend/transaction.rs:215-228`), O(N^2) for a publication's one batch of 2N+2 files, 210 s at 10k, all compute. Under them every publication encodes and writes the whole graph (about 1.4 ms of fsync a file on the ThinkPad) and reloads it as a check (`write.rs:58-62`, 59% of a prepare at 100k), and several session paths prepare twice. Turnstone's workshop owner is the one production publisher: 7 prepares and a whole-graph directory batch per accepted note, about 5 minutes at 10k. Six cards. "Land alone, now (Recommended)": indexing edges and shown bindings once per prepare (Mere `8d074b7d1`, 1,702 s to 4.96 s at 100k, byte-identical at 1k to 30k with a changed-graph control) lands ahead of the sharing work, the comparison kept as a test; against folding it into the sharing landing and leaving it. "Sorted range, Eidetic first (Recommended)": muniment finds a nested key by sorted range (Eidetic `dffa4bb`, planning 15,455 to 114 ms at 3k, a 10k first publication 210.7 to 29.3 s), its test and broken-on-purpose control kept; against dropping the in-batch check and leaving it. "Skip held writes, both paths (Recommended)": `write_recorded_graph` and `commit_candidate_with` leave out puts the head's catalog names (a 10k republish 218 s to 0.45 s, one facet changed 3 writes of 20,002, a reader opening each), the rule that nothing deletes a record the head names written where a collector would see it; against an incremental prepare after sharing and leaving whole writes. "Light preflight only (Recommended)": `operation_revision` and the first reconcile check refuse unqualified and residency-limited writers without preparing (`4951faa3b`, 1,321 to 867 ms at 10k, the same revision), Turnstone's note 7 prepares to 4; against also memoizing `operation_revision` and leaving it. "Keep; narrow with sharing (Recommended)": the reload check stays whole until per-entry sharing can check only changed entries, as D164 did for the edit; against narrowing it now and moving it to tests. Superseded records are never deleted, one file per changed node per accepted note: "Assess it now", against recording it for later. Mark: "Oh, I thought we were taking a GC Arena approach." First reader found `gc-arena` ruled only for Genet's scripted DOM and named a non-goal in Mere's retained-document brief; offered a mark-sweep from the head, Mark asked "Would 1 really work?" and added "I mean, we don't have to, for the record. Indeed, I recall objections to that, but I just thought I'd bring it up." First reader's answer: readers open only `head` and the catalog it names (`schema.rs:105-107`), so a sweep rooted at the head works if it runs under the writer's exclusion and no reader holds an older catalog, but it is the tracing idea, not the crate, which collects in memory; the assessment sets no approach in advance and compares a head-rooted sweep with deleting superseded records in the publication's own batch. A sentence for Graphshell, not a card: `with_resident_publication` is test-only on main, but turned on it would publish the whole graph per accepted edit into a `DirectoryBackend`. Outcome: refines D167.

  Links: area The stack · draws on engine-split D164, engine-split D167 · plans engine-split P8 · summary Publication's two quadratics are fixed, held writes are skipped, preflights go light, and superseded records are assessed now.

- **D172. `to_snapshot_at` walks the sorted Resource facets beside the ordered Resources (Mark, 2026-11-14):** D170's lane (`Code/testing/engine-split/edit_sharing/`, Eidetic `84c7396`, Mere `2858932e9`) measured against a fresh origin/main run in one ThinkPad session at 100k: `graph_at` mid +5.4%, pin mid +5.0%, save +0.9%, checkpoint +2.3%, reopen +2.3%, the other `graph_at` and pin reads 4 to 39% faster, edits 29 to 80 ms (about 2,030 on main; facet set and node add rose from 42 and 51 ms with one hash-trie lookup per node), refresh at most 1.7 ms; `to_snapshot_at` +10.9% (334.3 to 370.7 ms, ranges not overlapping), its excess one hashed facet lookup per Resource (Resource records 131.8 to 168.8 ms in the reads probe), a sorted collect of the whole trie 17.8 ms. Guest encode is +10.4%, outside the bound. "Sorted walk beside Resources (Recommended)": the facets are collected and sorted once and walked beside the ordered Resources, no new stored state, estimated about +5%, re-measured and landed if inside the bound; against an ordered id index kept beside the trie and accepting +10.9%. Outcome: refines D170.

  Links: area The stack · draws on engine-split D168, engine-split D170 · plans engine-split P8 · summary to_snapshot_at walks sorted Resource facets beside the ordered Resources to meet D168's bound.

- **D173. A publication deletes what it supersedes in its own batch, single-owner stores collect now, readers get no grace, one sweep at open clears old garbage, and the edge index is assessed (Mark, 2026-11-15):** D171's lane (`Code/testing/engine-split/gc_assess/assessment.md`) found every read goes through `head` and the catalog it names (`schema.rs:104-117`), generations stored only as names, a `DirectoryBackend` refusing a second opener in any process (Eidetic `directory_backend.rs:37-39`), and muniment deleting atomically with puts through its redo file. What grows is mostly catalogs, about 203 bytes an entry, one left per publication: about 4 MB per accepted note at 10k. Its prototype (Mere `82169d5ae`, DROPPABLE) deleted, in the publication's own transaction, what the previous head named and the new one does not: at 10k over 50 publications every reader read back, the directory held exactly the head's 20,062 files, the decision cost 50 ms, a reverted digest was rewritten 10 of 10, and a deleted named record failed the reader (control). Written objections: the resident host plan's "Do not collect generations in this milestone" (closed), the graph semantics plan's Phase F keeping collection off "until protected-reader adoption" for IndexedDB's readers, and Genet leaving `gc-arena` the crate for its `mutate` borrows; none against a head-rooted collection on a single-owner store. Five cards. "Delete in the publish batch (Recommended)": `write_recorded_graph` and `commit_candidate_with` delete what the old head named and the new does not, decided from the same head read as D171's skip, built on D171's fixes; against a sweep alone and leaving it. "Single-owner now, shared later (Recommended)": Directory, Memory and redb as they are collect now, Phase F's protected readers staying the precondition for shared backends such as IndexedDB; against building Phase F first and no collection until Phase F. "Delete at once (Recommended)"; against keeping N generations and reader leases. "One sweep at open, once (Recommended)": the owner sweeps garbage written before collection inside its transaction on the first open and records it (3.1 s at 10k after 50 publications); against an on-demand sweep and leaving it. Found, not asked: each stored record carries its edges' snapshot indices (`write.rs` `append_node`), so one statement between existing nodes rewrote 5,134 of 20,002 records at 10k: "Assess it now (Recommended)", against recording it. Outcome: refines D171 and graph-semantics Phase F.

  Links: area The stack · draws on engine-split D171 · plans engine-split P8 · summary A publication deletes what it supersedes in its own batch on single-owner stores, one sweep at open clears old garbage, and the edge index is assessed.

- **D174. The sharing work lands with `to_snapshot_at` about 11% over main at 100k, D172's walk dropped (Mark, 2026-11-15):** D172's lane (`Code/testing/engine-split/edit_sharing/`, Mere `31295bbf8`) walked the sorted Resource facets beside the ordered ids; the reads probe at 100k gave `to_snapshot_at` 432 ms against 436 with lookups, a sorted collect (17.9 ms) and the merge costing what the lookups did, the remaining gap walking per-node facet values each in its own allocation, the sharing that brings edits from about 2,030 ms to 29 to 85 ms. First reader's estimate of about +5% was wrong. Its session ran under GNOME's indexer (load 1.3 to 1.5): `to_snapshot_at` +15.7%; D170's quiet session +10.9%; the other five read paths inside 10% in both. Both branches rebased onto the new mains cleanly with every gate passing. "Accept it, land without D172 (Recommended)": the sharing work lands with `to_snapshot_at` an exception to D168's bound at about +11%, D172's commit dropped as adding code for nothing; against keeping D172's commit, a lane laying facet values out contiguously, and re-measuring on a quiet machine first. Outcome: refines D168 and D172.

  Links: area The stack · draws on engine-split D168, engine-split D170, engine-split D172 · plans engine-split P8 · summary The sharing work lands with to_snapshot_at about 11% over main at 100k as an exception, D172's walk dropped.

- **D175. Records drop the edge index and readers rebuild by pair; old records are read and rewritten; the store stays JSON for now; a backend declares a single owner; the one sweep runs in the first collecting publication (Mark, 2026-11-15):** D173's edge-index lane (`Code/testing/engine-split/edgeidx_assess/assessment.md`, Mere `d46cc77ff`, DROPPABLE) found the snapshot index read only by `read.rs` `admit`, to merge an edge's two copies, check them and restore order, while `to_snapshot_at` already orders edges by content (Surface edges by their JSON bytes, Resource edges by pair, kernel `snapshot/to.rs:112-123`, `:192-205`). At 10k an insert or undo writes 5,809 to 9,578 records with the index and 2 without (15.3 against 4.05 MB, 36.6 against 2.0 s into a directory); over 20 publications at 1k and 10k a reader rebuilt the edge lists and graph byte for byte, two controls failing. "Drop it; rebuild by pair (Recommended)"; against a per-pair ordinal and leaving it. "Read both, rewrite on next publish (Recommended)": catalog version 2, version 1 read with the index ignored, D173 collecting the one-time rewrite (10,000 of 20,012 records at 10k); against refusing version 1 and a per-record framing header. On the codec Mark asked: "Consider which is more standards compliant and consider do we need postcard for data portability? why is it like that is the real question". First reader found no ruling: the store (2026-10-09, `bf34faf8b`) came three days after F3 and is JSON most likely because the kernel's stored types are (facets `serde_json::Value`, edges skipping empty fields, neither decodable by postcard); the standard for graph data is RDF, which Mere already exports (N-Quads, `formats/serialize.rs:36`; JSON-LD, `formats/jsonld.rs:177`), so portability rides on the exports and postcard, positional and schema-bound, is the less portable. "JSON now; measure postcard later (Recommended)": the store joins the postcard framing plan's inventory as an outlier, a later lane measuring what postcard would save; against an F3 exception for good, postcard in this bump and RDF at rest. "After D173's collection lands (Recommended)" for when. D173's lane (`Code/testing/engine-split/collect/`, branch `publish-collect`) moved the head read into the commit transaction and returned two forks: "Backend::single_owner, default false (Recommended)", a defaulted method on muniment's `Backend`, true for Directory, Memory and redb and forwarded through `Box` and `&`, landed in Eidetic first; against its pandect `Ownership` setting (single-owner natively, shared on wasm32) and the same defaulting shared. "In the first publication (Recommended)": the first collecting publication sweeps only the publication's own key families (`nodes/`, `catalog/`, `navigation/`, `pending/`; Graphshell's `host-settings` survives) and records `swept`, a one-time stall on the owner's first edit (about 3.6 s on the ThinkPad at 50k garbage files); against `MereSessions::open`, which would require `Sync` of Graphshell's and Turnstone's hosts, and an explicit owner call. Outcome: refines D173 and data-formats F3.

  Links: area The stack · draws on engine-split D171, engine-split D173 · plans engine-split P8 · summary Records drop the edge index, old records are rewritten on publish, the store stays JSON for now, backends declare a single owner, and the sweep runs in the first publication.

- **D176. Records decode by their catalog's version, a one-sided edge between resident nodes is refused, and downgrades are not supported (Mark, 2026-11-15):** D175's lane (`Code/testing/engine-split/edgeless/`, Mere `5bba8c31f`) dropped the edge index: catalog version 2, version-1 records read with the index ignored, the reader merging an edge's two copies by pair and restoring the snapshot's order. At 10k an insert or undo writes 2 records (5,809 to 9,578 before), about 4.05 MB a publication, nearly all catalog; a fresh reader matched the writer after 20 of 20 publications; pandect 296 and mere-kernel 634 pass, each new test's control failing. Three cards. "Decode by catalog version (Recommended)": a version-1 catalog's records decode only in the old shape and a version-2 catalog's only in the new, a mixed store refused; against an untagged shape read under either version. Found, not asked, an edge listed by only one of two resident endpoints was accepted, as before: "Refuse it (Recommended)"; against keeping it. Found, not asked, an older binary publishing over a version-2 store deletes nothing and the one sweep has run, so its records stay: "Record it; no downgrades (Recommended)"; against re-running the sweep when the catalog version changes. Outcome: refines D175.

  Links: area The stack · draws on engine-split D173, engine-split D175 · plans engine-split P8 · summary Records decode by catalog version, one-sided edges between resident nodes are refused, and downgrades over version 2 are unsupported.

- **D177. The reader's row lookup is indexed now, and the catalog is stored as a content-defined tree as deep as it needs, catalog version 3 (Mark, 2026-11-15):** a lane (`Code/testing/engine-split/catalog_assess/assessment.md`, Mere `df92ae937`, `f328a0285`, DROPPABLE) measured the catalog at 202.5 bytes a row and 99 to 100% of what a publication puts: 4.05 MB at 10k, 40.5 MB at 100k, each deleted again by collection; its encode and hash about 1% of a publication's time, the rest the whole-graph prepare and O(n) key sets. The generation is blake3 of the catalog and `operation_revision` hashes it from a prepare with no store read, so it stays a pure function of graph content (athanor compares it and refuses a mismatch as `Stale`), which rules out a delta log. Found, not asked: `Catalog::row` scans every row (`schema.rs:142-144`) and selection calls it twice a row (`residency.rs:140-148`), 23.6 s of a 32.8 s open at 100k: "Land alone, now (Recommended)", an index built once, a shown-by-Resource map, the footprint taken from the bytes `catalog()` reads; against folding it into the format and leaving it. Rows cut into content-defined chunks under `rows/<digest>`, a root listing them whose digest is still the generation, wrote 145 KB at 10k and 188 KB at 100k, a reader matching the writer and the store holding exactly the head's keys, D171's skip and D173's collection unchanged: "Content-defined chunks, v3 (Recommended)"; against a prolly tree now, compact rows and leaving it. On the chunk target Mark asked: "Why wouldn't we do 3 or 4? Unnecessary complication or future proof? I don't mind 1 as a fallback". First reader's answer: a content-defined tree adds levels as needed (at 128 rows a chunk, 100k rows are three levels and four cover about 268 million), each publication rewriting only the chunks on the path to the root, estimated 70 to 90 KB at 100k against 188 KB measured for one level, at the cost of recursion in the writer, reader and collection's decision. "Tree as deep as needed (Recommended)": the lane builds it and measures it against one level at 10k and 100k, landing it if it clearly beats one level, otherwise one level at 128 rows with a root naming its depth; against one level now and fixed two levels. "Chunk them in v3 too (Recommended)" for the navigation and pending digest lists, one format bump; against leaving them in the root. "Only changed chunks (Recommended)": collection reads only the old head's chunks the new catalog lacks (6.7 ms at 10k, 69 at 100k, against 252 on main); against reading every chunk. "Format now; time work later (Recommended)": publication time stays the whole-graph prepare, D171's deferred incremental prepare; against assessing it first. Every generation shifts once at the upgrade, so a pending athanor acceptance goes `Stale` once. Outcome: refines D171, D173 and D175.

  Links: area The stack · draws on engine-split D171, engine-split D173, engine-split D175, engine-split D176 · plans engine-split P8 · summary The reader's row lookup is indexed now and the catalog becomes a content-defined tree as deep as it needs, version 3.

- **D178. The catalog tree lands, at 64 items a chunk (Mark, 2026-11-15):** D177's lane (`Code/testing/engine-split/catalog_v3/`, Mere `6c3648297`) stored the catalog's five lists (rows by address, navigation entries and visits by digest, navigation owners by identity, pending owners by Resource) as content-defined trees under `chunks/<digest>`, an item closing a chunk at each level below the number of times the target divides its key's hash, so the shape depends only on the keys; the root names each tree's top and depth and its digest is still the generation. Collection reads only the head's chunks the new catalog lacks, at every level. pandect 303 and mere-kernel 634 pass; a fresh reader matched after every publication up to four levels deep, two edit orders gave one generation, and the controls failed as they should. In one session at 128: 56 KB of catalog a publication at 10k (main 4.05 MB) and 63.9 KB at 100k against 128.4 KB for one level (main 40.5 MB), times equal within noise; at 1k and 10k the tree is already one level. "Land the tree (Recommended)"; against one level with a root naming its depth. The target sweep (5 publications each): 32 gave 37.6 and 25.3 KB at 10k and 100k (6,639 chunks), 64 gave 42.8 and 26.6 KB (3,311), 128 gave 55.7 and 63.9 KB (1,642), 256 gave 177.3 and 51.5 KB (785), times unmoved. "64 (Recommended)"; against 128 and 32. Found, not asked: a statement's id and time and a new node's `visit.history` record when they were made, so two edit histories give one graph only when nothing is created. Outcome: refines D177.

  Links: area The stack · draws on engine-split D177 · plans engine-split P8 · summary The catalog's content-defined tree lands at 64 items a chunk.

- **D179. P0's crate lines close with `settings-wit` kept apart; a host binds a view by holding a `PinnedView`; P8 settles the keyframe schema, missed-delta recovery and the Resource digest's encoding; the arrangement probe tests the Surface edit only (Mark, 2026-11-16):** P0's lane (`Code/testing/engine-split/p0_lines/report.md`, read-only at Mere `440aa564b`) gave 113 disposition entries across Mere, Graphshell, Inker, Seiche, Turnstone and Knot with lines, homes and dependents, confirmed the ledger's first rows and all four vendored suite revisions (`rdf-tests` `202a74eb81f4`, `json-ld-api` `55514738d854`, `data-shapes` `9c102cbb5309`, `rdf-canon` `15619df2fda7`), found D27's `backstep` lane merged (`b761e5f06`) and every listed squish ruled or closed but one. "Keep them separate (Recommended)" for `settings-wit` (1,448 lines) and `mere-surface-api` (410, publishable), the publishable types staying free of WIT generation; against a fold behind a `wit` feature. The `block-host` and `authority-host` fold into `app-host` stays ruled (D52, D115) and unbuilt. P8's lane (`Code/testing/engine-split/p8_contract/report.md`, draft on branch `p8-contract`, `4feaf4571`, unpushed) found Graphshell's host building its scene from the live graph (`mere_host.rs:1329-1353`), stamping it with its own `projection_revision` (`:1415-1420`) and refusing stale intents against that counter (`:1578-1582`), with no `PinnedView` anywhere in its host. "Host holds an owned PinnedView (Recommended)": `MereHost` takes and owns a pin and derives the scene's revision from its session, cursor and digest, the holder owning its lifetime and drop (D163, D166); against a narrower resolver adapter. On the cross-process keyframe schema, recovery when a host misses a delta and the canonical quad encoding for a portable Resource digest, which do not block the in-process probes: "Settle them in P8", against deferring all three. "Surface arrangement only (Recommended)": the third probe makes a graph-stored Surface arrangement edit and compares the full Resource-stratum quad set both ways, device-local attention out of scope; against also testing attention. Outcome: refines P8, D147 and D149; closes P0's crate lines.

  Links: area The stack · draws on engine-split D27, engine-split D52, engine-split D147, engine-split D149, engine-split D163, engine-split D166 · plans engine-split P0, engine-split P8 · summary P0's lines close with settings-wit kept apart; hosts bind views by holding a PinnedView; P8 settles the keyframe schema, recovery and digest encoding.

- **D180. SHACL is `mere-shacl` over a public indexed pattern read, the caller naming the graph, returning the report dataset with a typed summary (Mark, 2026-11-16):** P6's lane (`Code/testing/engine-split/p6_shacl/report.md`) resolved query-enabled Mere with and without the `mark-ik/rudof` `shacl` crate (`sparql-constraints`, rudof `9f03f5fe7`) on native and wasm: the duplicate groups are the same in both (`hashbrown` 0.15/0.17, `peg-runtime` from two sources, `syn` 2/3, all already in Mere's graph), no `oxigraph`, `reqwest`, `tokio` or `rustls` enter, and nothing was built or run. Rudof reads through lazy `triples_matching`, while `IndexedDataset` exposes only `quads(View)` over every admitted quad. Four cards: "mere-shacl (Recommended)", against a name from the word pool. "Public indexed pattern read (Recommended)": `IndexedDataset` gains a read-only, `Send + Sync` pattern read over a chosen `View` through its index; against scanning `quads(View)` per pattern. "Caller chooses explicitly (Recommended)": every validation call names its `View`; against the default graph and the union. "Report dataset + typed summary (Recommended)": the standard `sh:ValidationReport` as a dataset, which the suites compare, and a small summary, applying no policy; against rudof's result type as is. First reader's note: the three duplicate groups stand against D144 apart from SHACL. Outcome: applies D143, D150, D151.

  Links: area The stack · draws on engine-split D143, engine-split D144, engine-split D150, engine-split D151 · plans engine-split P6 · summary SHACL is mere-shacl over a public indexed pattern read, the caller naming the graph, returning the report dataset and a typed summary.

- **D181. P8's transport: a versioned CBOR envelope around the projection snapshot, resume else a fresh keyframe, and an RDFC-1.0 digest for Resource content (Mark, 2026-11-18):** D179 asked that P8 settle them; the binding lane (`Code/testing/engine-split/p8_binding/transport_forks.md`, Mere `9b96cd693`, Graphshell `8885bb499`) read chirograph's versioned `ProjectionSnapshot`, `ProjectionDiff` and resume responses, whose projection session is not the engine's session, and scenotime's epochs and diffs. "CBOR envelope around snapshot (Recommended)": the keyframe is a versioned CBOR envelope carrying the engine session, cursor and full v2 digest with the projection epoch and revision, around the existing snapshot, postcard staying inside the stack (F3); against a new engine and scene schema and a serialized Rust snapshot. "Resume, else fresh keyframe (Recommended)": a host resumes from its acknowledged engine identity and epoch, a contiguous retained suffix replays when it verifies and otherwise a fresh keyframe is sent, every base and target checked before applying, the retention bound a number for Mark; against always a keyframe and retaining every delta. "RDFC-1.0 canonical N-Quads (Recommended)": the Resource digest is versioned and domain-separated over the Resource dataset canonicalized by `mere-rdfc`, with an algorithm id and work limits, distinct from D158's journal digest, measured before use on the edit path; against Mere's own sorted encoding and reusing the journal digest. Outcome: refines D149 and D179.

  Links: area The stack · draws on engine-split D149, engine-split D158, engine-split D179 · plans engine-split P8 · summary P8's keyframe is a CBOR envelope around the snapshot, recovery resumes or sends a keyframe, and Resource content hashes RDFC-1.0 N-Quads.

- **D182. A trail round-trips through a workspace-owned RDF event representation (Mark, 2026-11-18):** P7's probe (`Code/testing/engine-split/p7_workspace_pack/report.md`, Mere `b1ff67792`, evidence only, committed without hooks) exported a trail and a frame membership and re-imported them: the frame membership's five quads survived, the link click and its timestamp did not, and fresh import derived node ids from the URL IRIs. "RDF event representation (Recommended)": the workspace pack defines a traversal event's identity, endpoints, trigger and timestamp in RDF with an explicit Surface identity mapping, and import reconstructs the typed payload; event identity, multiplicity, graph scope and provenance return as forks before it is built; against RDF with a versioned workspace sidecar and a lossy export. Outcome: refines P7.

  Links: area The stack · draws on engine-split D44 · plans engine-split P7 · summary A trail round-trips through a workspace-owned RDF event representation with an explicit Surface identity mapping.

- **D183. A SHACL call names both its view and its graph (Mark, 2026-11-18):** the pattern-read lane (`Code/testing/engine-split/p6_shacl_build/indexed-receipt.md`) stopped because D180's View is Live or History in code, and inside either the default graph, one named graph or the union can be validated. "View and graph, both explicit (Recommended)": every validation call names Live or History and a graph selector, with no implicit default; against the union or the default graph by default. Outcome: refines D180.

  Links: area The stack · draws on engine-split D180 · plans engine-split P6 · summary Every SHACL call names its Live or History view and its graph explicitly.

- **D184. The shared milestone validates kept sources only (Mark, 2026-11-19):** B2 makes discovery session-only by default, and a session-only observation needs no journal write (Link-cloud consumer); D183's call names a Live or History view of the journaled dataset, so a page nobody kept is in nothing a SHACL call can name. Four cards. "Kept sources only (Recommended)": validation is offered once the person keeps a source, each kept source its own named graph, a session-only page showing its claims with no validation, D180 and D183 standing as ruled; against "Keep, then validate" (a request to validate admits the source first, so asking writes to the journal), "Bounded source too" (`mere-shacl` also takes one unkept capture's in-memory dataset and returns a transient report, a second input beside view and graph) and leaving it open. Not read in code: whether a kept source is already one named graph in the indexed dataset; if it is not, that returns as a fork before the SHACL lane builds on it. Outcome: applies D180, D183.

  Links: area The stack · draws on engine-split D180, engine-split D183 · plans engine-split P6, engine-split P8 · summary The shared milestone validates kept sources only; a session-only page shows its claims and offers no validation.

- **D185. The shared milestone's first pass calls Mere directly; the pinned projection is its second (Mark, 2026-11-19):** Graphshell's scenes carry its own projection counter and the host binding is P8's open lane (the contract, "Engine to host"), while the link-cloud consumer is already ready only "through both a direct call and a pinned host projection". Three cards. "Direct call first (Recommended)": two done-conditions, first through Turnstone calling Mere directly, then the same page through a pinned host projection once P8's binding lands; against "Pinned projection only" (one done-condition, which cannot pass before the binding) and leaving it open. Outcome: applies D148, D149.

  Links: area The stack · draws on engine-split D148, engine-split D149, engine-split D179 · plans engine-split P8 · summary The shared milestone passes first by a direct call to Mere and second through a pinned host projection.

- **D186. The first pass takes the caller's shapes graph; a pack supplies it second (Mark, 2026-11-19):** packs carry shapes, and the declared-lens plan's L2 landed with no rules or shapes; its L4 has not started. Three cards. "Caller's shapes, then a pack (Recommended)": the first pass hands `mere-shacl` a small shapes graph from the test's own fixture, and a second done-condition loads the same shapes from a pack once L4 lands; against "A pack from the start" (the milestone waits on L4) and leaving it open. Outcome: applies D180.

  Links: area The stack · draws on engine-split D180, declared-lens D13 · plans engine-split P6 · summary The shared milestone's shapes come from the caller's fixture first and from a pack once declared-lens L4 lands.

- **D187. Graphshell's MereHost holds an optional pin (Mark, 2026-11-20):** D179 has the host own a `PinnedView`; Graphshell's `MereHost` owns the live `GraphSession` as the one writer and builds its scene from `self.graph()` (`mere_host.rs:695`, Graphshell `da3a7812`), and the landed SHACL slice (`pinned_shacl.rs`) holds a pin beside its report without touching the host. "MereHost holds an optional pin (Recommended)": `MereHost` keeps an optional `PinnedView`, a call shows it and builds scenes from the pin's graph, another drops it and follows live, the scene builder takes the graph it is given so both paths share it, and the live path is unchanged; against a separate read-only pinned host type and a `MereHost` constructor over a pin. Outcome: applies D179.

  Links: area The stack · draws on engine-split D163, engine-split D179 · plans engine-split P8 · summary Graphshell's MereHost keeps an optional PinnedView and builds its scene from the pin when one is held, live otherwise.

- **D188. A scene carries the engine revision beside its counter (Mark, 2026-11-20):** the host's `projection_revision` moves on journal edits and also on device-local attention (`mere_host_attention.rs:82`, D133), the resident generation and coupling, so the cursor alone would miss changes the scene shows; pandect's `GraphRevision` (session, cursor, v2 digest) already refuses stale SHACL evidence actions. "Engine revision beside counter (Recommended)": the snapshot carries the engine's `GraphRevision` next to its epoch and `u64` counter, the counter stays the view-scoped cache key for host-local changes, an intent is stale when either moved, and `projection_epoch` stays once per host open; against the counter becoming the journal cursor with host-local changes in a separate generation. Outcome: refines D148.

  Links: area The stack · draws on engine-split D133, engine-split D148 · plans engine-split P8 · summary A scene names the engine's GraphRevision beside its own counter, and an intent is stale when either moved.

- **D189. The engine revision rides in the snapshot first; the CBOR envelope comes with recovery (Mark, 2026-11-20):** `SceneSnapshot` is scenotime's wire type (`crates/scenotime/src/snapshot.rs:60`), read by Turnstone, chirograph and `graphshell-client`, and D181's envelope schema, vectors and retention bound are open. "Snapshot field now, envelope with E3 (Recommended)": an optional engine-revision field on `SceneSnapshot` that old readers ignore, the envelope, its vectors and the retention bound arriving with Graphshell's E3 (a missed delta recovered); against building the envelope before E1. Outcome: refines D181.

  Links: area The stack · draws on engine-split D181 · plans engine-split P8 · summary The engine revision is an optional SceneSnapshot field first; the CBOR keyframe envelope lands with missed-delta recovery.

- **D190. The Resource digest hashes sorted N-Quads and refuses blank nodes (Mark, 2026-11-20):** the P8 host lane (`Code/testing/engine-split/p8_host/`, Graphshell branch `p8-pinned-host` `548b0e94`, bench on Mere `6c5c0f816`) found RDFC-1.0 refusing the Resource stratum at every size with `CanonError::TripleTerm`: a quarter of its quads are reifier rows carrying RDF 1.2 triple terms (200,000 of 800,000 at 100k nodes) and none holds a blank node. "Sorted N-Quads, refuse blank nodes (Recommended)": the digest is over the deduplicated, sorted RDF 1.2 N-Quads of every Resource-stratum quad, reifier rows included, versioned and domain-separated, and a dataset holding a blank node is refused, which for a blank-free set is byte-identical to RDFC-1.0's output; a blank node in the stratum returns as its own fork; against RDFC without the triple-term rows, a versioned mapping to RDF 1.1 reification, and waiting for an RDF 1.2 RDFC. Outcome: refines D181.

  Links: area The stack · draws on engine-split D147, engine-split D181 · plans engine-split P8 · summary The Resource digest is over deduplicated sorted RDF 1.2 N-Quads, reifier rows included, refusing a dataset with a blank node.

- **D191. The Resource digest is computed on demand and kept on the pin (Mark, 2026-11-20):** a whole recompute took 0.26 to 0.33 s at 10k nodes and 2.6 to 3.4 s at 100k (collecting the quads 1.4 s of it), 26 to 34 times D161's 100 ms edit target. "On demand, kept on the pin (Recommended)": never per edit; a pin computes it once, lazily, and keeps it, as it keeps its dataset, the asker paying about 3 s at 100k; against incremental per-source digests over a published multiset hash and a budget with a cache. Outcome: applies D161.

  Links: area The stack · draws on engine-split D161, engine-split D166 · plans engine-split P8 · summary The Resource digest is never computed per edit; a pin computes it lazily once and keeps it.

- **D192. Mere exposes the Resource digest; Graphshell reports it (Mark, 2026-11-20):** D148 has the host mint no revision identity and D181 an engine encoding with an algorithm id and work limits. "Mere exposes it (Recommended)": `PinnedView` exposes the digest with its algorithm id and version and Graphshell reports it with the view; against Graphshell computing it from the pin's graph. Outcome: applies D148.

  Links: area The stack · draws on engine-split D148, engine-split D181 · plans engine-split P8 · summary PinnedView exposes the Resource digest with its algorithm id and version; the host only reports it.

- **D193. A stale reply names the engine revision now current (Mark, 2026-11-20):** `IntentResult::Stale` carried an epoch and counter only, so when only the engine moved the reply repeated the counter; a new field touches 17 sites in Graphshell and 2 in Turnstone. "Optional field on Stale (Recommended)": `Stale` gains an optional current engine revision that old readers ignore, the Graphshell sites are updated and Turnstone's two are fixed forward; against naming it only in a re-fetched snapshot until E3 and a host accessor for in-process callers. Outcome: refines D189.

  Links: area The stack · draws on engine-split D188, engine-split D189 · plans engine-split P8 · summary IntentResult::Stale carries an optional current engine revision beside its epoch and counter.

- **D194. The sorted N-Quads serializer lives in `mere::formats::canon`; the digest is `mere-resource-sorted-nquads-blake3` version 1 (Mark, 2026-11-20):** the digest lane (`Code/testing/engine-split/p8_digest/`, Mere branch `p8-resource-digest` `f2b9867ed`) built `sorted_nquads` beside the RDFC wrapper, byte-identical to `mere-rdfc` on blank-free sets without triple terms, and `PinnedView::resource_digest` as BLAKE3 derive-key (D158's construction) under a private domain, pinned by two independent known-answer vectors. "mere::formats::canon (Recommended)": `mere` owns the formats stage and `mere-rdfc` stays RDFC-1.0 alone; against a second entry point in `mere-rdfc`. "Keep as built (Recommended)": algorithm `mere-resource-sorted-nquads-blake3`, version 1, domain `mere resource digest v1`; against an algorithm named for the construction. Outcome: applies D190 and D192.

  Links: area The stack · draws on engine-split D158, engine-split D190, engine-split D192 · plans engine-split P8 · summary Sorted N-Quads live in mere::formats::canon and the Resource digest is mere-resource-sorted-nquads-blake3 v1 under the domain mere resource digest v1.

- **D195. A traversal event is named by a UUID minted when it is recorded (Mark, 2026-11-23):** a traversal is `{timestamp_ms, trigger}` inside its edge's list with no identity of its own, and Graphshell's trail exchange (`55988ecb`) names events by position within one export. "Minted UUID (Recommended)": `Traversal` and `PersistedTraversalRecord` gain an id minted at record time and exported as `urn:uuid:<id>` (RFC 9562), the scheme the exchange already uses for Surfaces; archives written before the field stop reading and are fixed forward. Mark first asked whether it was spec conformant and rkyv compatible, "if not, eh, 1"; it is conformant, and rkyv takes the field without schema evolution. Against a hash of source, target, trigger and timestamp, which collapses identical clicks in one millisecond, and a reifier with no stable identity. Outcome: refines D182.

  Links: area The stack · draws on engine-split D182 · plans engine-split P7 · summary A traversal event carries a UUID minted at record time, exported as urn:uuid.

- **D196. A trail exports each retained traversal and the edge's metrics (Mark, 2026-11-23):** an edge keeps a rolling window of traversals, which can be evicted, beside durable `EdgeMetrics`. "Events + metrics (Recommended)": one event resource per retained traversal and the metrics as aggregate quads, both restored on import, so evicted history still counts; against events only, which loses evicted counts, and metrics only, which loses each click. Outcome: refines D182.

  Links: area The stack · draws on engine-split D182 · plans engine-split P7 · summary A trail exports every retained traversal as an event and the edge's metrics as aggregates; import restores both.

- **D197. Traversal events live in one history graph per workspace, each naming its session (Mark, 2026-11-23):** Mark asked what a graph per session would need and offer over a workspace graph: a session entity, a rule for where a session ends and a session on each traversal, in return for sharing or deleting one session as a unit. "Workspace graph + session tag (Recommended)": one history graph per workspace, apart from durable Surface statements, each event naming its session, so a session is shared or deleted by filter; against a graph per session, which multiplies graphs and needs unions to query across sessions, and a workspace graph with no session. Where a session ends is not yet ruled. Outcome: refines D182.

  Links: area The stack · draws on engine-split D182 · plans engine-split P7 · summary Traversal events go in one history graph per workspace, separate from Surface statements, and each names its session.

- **D198. Each traversal event names the agent that recorded it (Mark, 2026-11-23):** FrameMember exports an RDF-star reifier with attribution and generated and last-asserted times. "Attribution per event (Recommended)": an event names the agent or device that recorded it and its own timestamp stands for generation, about one quad more, so merged history from several devices keeps who recorded what; against FrameMember's full reifier, about four quads per click, and one attribution for the whole graph. Outcome: refines D182.

  Links: area The stack · draws on engine-split D182 · plans engine-split P7 · summary A traversal event carries the attribution of the agent or device that recorded it; its timestamp stands for generation.

- **D199. Graphshell's trail exchange is reworked to D195–D198 (Mark, 2026-11-23):** `graphshell-rdf-trail` (Graphshell `55988ecb`, 2026-11-22) was built before D182's forks returned: positional event ids, events without metrics, one graph per export origin and `prov:wasDerivedFrom` as its only provenance; nothing consumes it. "Rework it to the rulings (Recommended)": the crate and its round-trip tests stay, and identity, metrics, sessions and attribution change to the rulings; against a rewrite and keeping it as built. Outcome: applies D195, D196, D197 and D198.

  Links: area The stack · draws on engine-split D182, engine-split D195, engine-split D196, engine-split D197, engine-split D198 · plans engine-split P7 · summary graphshell-rdf-trail is kept and reworked to minted event ids, metrics, per-workspace history with sessions and per-event attribution.

- **D200. A browsing session ends after a configurable idle gap, 30 minutes by default (Mark, 2026-11-23):** D197 left open where a session ends, and neither Mere nor Graphshell has a session concept today. "Configurable, idle-gap default (Recommended)": a session ends when no traversal is recorded for a set gap, 30 minutes by default, the gap is a setting, and a person can split a session by hand; against launch to exit, one window's life, and sessions only a person starts and ends. Outcome: refines D197.

  Links: area The stack · draws on engine-split D197 · plans engine-split P7 · summary A browsing session ends after a configurable idle gap with no traversal, 30 minutes by default, and can be split by hand.

- **D201. A host retains the last 64 deltas, evicted early past one keyframe's bytes, and replays a suffix with one clone (Mark, 2026-11-23):** D189 left the retention bound to Graphshell's E3. The E3 evidence (`Code/testing/engine-split/e3_retention/`, Graphshell `7809663e`, Mere `8a86b3e`, release, CBOR) measured keyframes of 1.17, 11.7 and 118 MB at 1k, 10k and 100k nodes, built in 27 ms, 1.69 s and 445 s; typical deltas of 0.4 to 1.5 KB at any scale; replay at 7.8 ms and 83 ms per delta at 10k and 100k, because `SceneSnapshot::apply_diff` clones the whole scene each time; and deltas at the edit rate only, since drag and physics never reach the engine. No path retains or sends deltas today. "64 deltas, capped at a keyframe (Recommended)": the last 64 deltas, about 115 KB typically, evicted early when they would hold more bytes than one keyframe, and a fresh keyframe past them; against no retention, a byte budget alone, which can hold more deltas than replay can beat a keyframe with, and a 30-second window. "One clone per suffix (Recommended)": E3 applies a retained suffix with a single clone of the scene, not one per delta. Outcome: refines D189.

  Links: area The stack · draws on engine-split D181, engine-split D189 · plans engine-split P8 · summary A host retains its last 64 deltas, evicted early past one keyframe's encoded bytes, falls back to a keyframe beyond them, and replays a suffix with one clone of the scene.

- **D202. A browsing session sits beside the launch counter, in the kernel graph (Mark, 2026-11-24):** D200 rested on there being no session concept, but the trail lane found one: `Graph::current_session: u64` is a launch counter, installed by Graphshell's `MereHost::with_launch` from the persona setting `session_count`, stamping `last_session_visited` and journaled in navigate deltas, the launch-to-exit boundary D200 declined. "Idle-gap sessions beside launches (Recommended)": the launch counter keeps what it stamps, and the idle-gap session is a second concept with its own name; its state lives in the kernel `Graph`, set when a traversal is recorded and carried by the journal; the gap is a Graphshell `PersonaSettings` field, 30 minutes by default; a session is a UUID v4 exported as `urn:uuid`; a manual split is an unjournaled kernel call that closes the current session, so the next recorded event carries it; against the session replacing the launch counter and renaming the counter to a launch first. Outcome: refines D200.

  Links: area The stack · draws on engine-split D197, engine-split D200 · plans engine-split P7 · summary The idle-gap session is a UUID kept in the kernel graph beside the launch counter, its gap a persona setting and its manual split an unjournaled call.

- **D203. A traversal's attribution is the graph's write author, person-level (Mark, 2026-11-24):** D198's attribution was built from `Graph::write_author().asserter_iri()`, the identity attribution assertions and FrameMember's reifier carry; it names a person, and `Author::person(persona).via(app)` keeps the app out of the IRI, so one person's devices are not told apart; the stack's only device identity, dramatis `personae::carry::DeviceId`, is outside Mere. "Keep person-level (Recommended)": against adding a device IRI. Outcome: refines D198.

  Links: area The stack · draws on engine-split D198 · plans engine-split P7 · summary A traversal event is attributed to the graph's write author, a person-level IRI; devices are not distinguished.

- **D204. A resource's tag labels come from its own outgoing edges (Mark, 2026-11-24):** the keyframe lane (`Code/testing/engine-split/kf_perf/`) found `Graph::resource_tag_labels` scanning every Resource edge per call, O(n·E), paid twice per keyframe (served_layout's spiral score and the host's build) and again by Sets views. "Walk the node's own edges (Recommended)": look the resource up and walk its outgoing edges only, O(degree), the same label set and API (Mere `37b06156d`, tested equal to the old scan with a control); against a bulk per-graph tags map and sharing one scan per keyframe. With Graphshell's indexed interner the 100k-node keyframe went from 607 s to 3.06 s, byte-identical. Outcome: applies D161.

  Links: area The stack · draws on engine-split D161 · plans engine-split P8 · summary resource_tag_labels walks the resource's own outgoing edges, O(degree), with the same labels and API.

- **D205. Host builds keep a node's instance slot within an epoch; the retention bound is re-measured on real deltas (Mark, 2026-11-24):** D201 rested on deltas of 0.4 to 1.5 KB, but those were shaped by hand in the E3 evidence probe; the E3 lane (Graphshell `e3/recovery`, `Code/testing/engine-split/e3_retention/numbers_e3_build.tsv`) diffed real `MereHost` builds and found the newest node built first, so a one-node edit shifts every older node's slot and a delta is 37% of a keyframe (544 KB of 1.50 MB at 1k nodes, 55.6 of 151 MB at 100k), leaving the byte cap binding at two deltas. "Slot-stable builds (Recommended)": a node keeps its instance within an epoch, new nodes append, removed ones tombstone and visual order goes through `item_order`; the 64-delta bound is checked again on the deltas that produces; against keeping the builds, which makes recovery almost always a keyframe, and an epoch per structural edit. Outcome: refines D201.

  Links: area The stack · draws on engine-split D201 · plans engine-split P8 · summary MereHost keeps each node's instance slot within an epoch so deltas stay small; D201's bound is re-measured on real deltas.

- **D206. Hosts serve keyframes only until placement keeps edits local (Mark, 2026-11-24):** with D205's slot-stable builds a one-node edit still rewrites every node, because the served phyllotaxis places nodes by recency rank and a new node pushes every other one outward; deltas measured 630 KB of a 1.50 MB keyframe at 1k nodes and 64.3 of 152 MB at 100k (about 42%), so D201's byte cap binds at two deltas and its count of 64 is moot (`Code/testing/engine-split/e3_retention/numbers_e3_build.tsv`, rows v3). "Drop retention until placement changes": recovery keeps E3's identity checks and its resume, but a gap is answered with a fresh keyframe and no deltas are retained; against landing retention as built and asking the layout question first. Retention returns when placement moves only what an edit touches. Outcome: refines D201 and D205.

  Links: area The stack · draws on engine-split D201, engine-split D205 · plans engine-split P8 · summary A host keeps E3's identity checks and resume but answers every gap with a keyframe, retaining no deltas, until placement makes deltas local.

- **D207. P8 builds D181's CBOR keyframe envelope before it closes (Mark, 2026-11-24):** since D181, D189 put the engine revision on `SceneSnapshot`, Graphshell's engine-binding D5 put base and target engine identities on every `SceneDiff` and `ResumeRequest`, and D206 made recovery keyframe-only, all over the NDJSON wire; the envelope's schema and vectors were still unwritten. Asked whether to retire it, with CBOR arriving when a carrier first crosses a trust boundary, Mark: "ugh. 1 is poison, i can tell from "when an x first y"; that's no plan, that's limbo. 2". "Build the envelope now": the versioned CBOR envelope around the projection snapshot, its schema and interoperability vectors, land before P8 closes and ahead of the kernel move; against retiring it and building it for remote-peer carriers only after P8. Outcome: applies D181.

  Links: area The stack · draws on engine-split D181, engine-split D189, engine-split D206 · plans engine-split P8 · summary P8 builds the versioned CBOR keyframe envelope, with its schema and vectors, before it closes.

- **D208. A blake3 binding ties the envelope's identity to its scene (Mark, 2026-11-24):** D181 asked that a client verify identity and scene as a single produced keyframe, and the engine's own digests are blake3 (pandect `addressable_graph/tree.rs:49`, `graph_placement.rs:183`). "blake3 over canonical bytes (Recommended)": a domain-separated blake3 over the canonical encoding of the version, the engine revision, the projection epoch and revision, and the scene, carried in the envelope. The decoder recomputes it and refuses a mismatch, the identity is required, and signing stays with each carrier. Against required fields with no digest, leaving hashing to the carriers. Outcome: refines D181.

  Links: area The stack · draws on engine-split D181, engine-split D207 · plans engine-split P8 · summary The envelope carries a domain-separated blake3 over its canonical identity and scene bytes; decoding recomputes it and refuses a mismatch.

- **D209. cbor-core is the family's one CBOR codec (Mark, 2026-11-24):** asked to pick a codec for the envelope, Mark: "Are you saying replace ciborium in the stack with cbor-core, or are you suggesting the continuance of a hodgepodge". When p2panda 0.7.1 moved off ciborium it chose `cbor-core` (CBOR::Core: canonical encoding, strict decoding, opt-in normalization), and stickleback reaches it through `p2panda_core::cbor`. Direct ciborium rows were graphshell 5 (`graphshell-endpoint`'s WIT payload, `vector-sheet`, and `block-adapter`, `block-host` and its guest), woodshed 5 (hocket's `.hock` manifests among them), and one each in eidetic-core, dramatis `sporran` and turnstone's graphshell port. "Adopt: cbor-core only (Recommended)": every direct ciborium row moves to cbor-core, and stored files ciborium wrote are read once through cbor-core's normalization and rewritten canonically. ciborium stays only inside coset (COSE, whose API exposes ciborium values) and in graph-kernel's dev-only codec race. Against reevaluating. Outcome: refines the data-formats brief's CBOR rule (§1), which now names the codec.

  Links: area The stack · draws on engine-split D181, engine-split D207 · summary Our own code encodes and decodes CBOR only through cbor-core; ciborium survives only inside coset and the dev-only codec race.

- **D210. The projection wire has one encoding, the CBOR envelope (Mark, 2026-11-24):** the scene crossed in three encodings, serde JSON over stdio (NDJSON), lenient ciborium CBOR over the WIT door (`graphshell-endpoint/src/wit/payload.rs:21`) and Rust values in-process. Every reader is Rust (Graphshell, Turnstone, the wasm client), and none is JavaScript. Mark asked: "Is this a flyer or a concrete change that will obviate the alternative? This needs to be settled not churned." "Adopt: CBOR envelope only (Recommended)": keyframes, diffs and resume messages travel in D207's envelope on every carrier (stdio, the WIT door, IPC), and NDJSON and the ciborium WIT payload are removed, not kept beside it. The scene is serde-encoded as text-keyed CBOR through cbor-core (D209), with a CDDL schema as the authority and checked-in vectors that fail on any drift, so a Rust rename is a deliberate schema bump. Tests reading JSON fixtures move to the vectors. At 100k nodes it is 118 MB against JSON's 149. Debugging reads cbor-core's diagnostic notation. Against reevaluating. Outcome: refines D181 and D207 (from a keyframe envelope to the whole wire).

  Links: area The stack · draws on engine-split D181, engine-split D207, engine-split D208, engine-split D209 · plans engine-split P8 · summary Keyframes, diffs and resume messages cross every carrier only in the versioned CBOR envelope, pinned by a CDDL schema and vectors; NDJSON and the WIT ciborium payload are removed.

D211 to D216 rule the forks of the D146 assessment (`Code/testing/engine-split/d146_assessment.md`, read-only, Mere `9b9dd9a38`, Graphshell `ab16d9d7`). Two of its forks were not asked because rulings already settle them. Its F1: the engine owns the journal and the resource store, the surface `Graph` moves to Graphshell, and pandect is generic over an engine-side replay, snapshot and apply trait (plan:116, D148). Its F3: D141's re-exports retire in each consumer's flip commit (D141).

- **D211. The surface half lands as `incipit-graph` (Mark, 2026-11-24):** 14 manifests name both incipit and the kernel, and Cargo takes one package under one name only. "Separate crate incipit-graph (Recommended)": a new crate at `host/crates/incipit/graph`, taken as `kernel = { package = "incipit-graph", git = graphshell.git, branch = "main" }` so `kernel::` imports stay. The `mere-kernel` name retires from the family. Against folding into the incipit package (about 1,420 import rewrites) and another name. Outcome: applies D8 and D146.

  Links: area The stack · draws on engine-split D8, engine-split D146 · plans engine-split P8 · summary The kernel's surface half becomes Graphshell's incipit-graph, taken by renamed rows so imports stay; mere-kernel retires.

- **D212. Traversals are surface (Mark, 2026-11-24):** `Traversal`, with D195 to D203's id, `recorded_by` and `browsing_session`, sits in the engine (`edge_data.rs:42`) because `EdgePayload` names it, while its recording, the session clock and arrangement are kernel `Graph` state. "Surface (Recommended)": traversals, the browsing session and arrangement move with `Graph`, their types leave the engine through L7, and the engine sees a trail only as exported RDF (D196), like any other dataset. Against keeping traversal records as engine provenance. Outcome: applies D146.

  Links: area The stack · draws on engine-split D146, engine-split D196, engine-split D202 · plans engine-split P8 · summary Traversals, browsing sessions and arrangement are workspace state that moves with Graph; the engine meets a trail only as exported RDF.

- **D213. `predicate_declarations.rs` stays in the engine as an L7 pack (Mark, 2026-11-24):** its header records predicate declarations "as ordinary resource metadata", and declared-lens L7 left it in the kernel "until P8 moves it". "Engine, as an L7 pack (Recommended)": it stays in Mere and becomes pack data under L7. Against moving it with `Graph`. Outcome: applies D146 and declared-lens L7.

  Links: area The stack · draws on engine-split D146 · plans engine-split P8 · summary Predicate declarations are Resource metadata: they stay in Mere and become pack data under L7.

- **D214. The kernel's nine unused host modules are deleted before the move (Mark, 2026-11-24):** async_host, async_request, content, host_event, host_toolkit, intents, overlay, signal_router and verso_address, 2,037 lines, have no users in Graphshell, Turnstone, Cleromancy, Knot or Distillery. Their type names appear nowhere there either, and the positive control `kernel::rdf` was found. "Delete before the move (Recommended)": deleted in Mere in their own commit, before the move. Against moving them. Outcome: applies D146.

  Links: area The stack · draws on engine-split D146 · plans engine-split P8 · summary Nine unused kernel host-vocabulary modules are deleted in Mere before the move.

- **D215. L7 is the lane after the move, and P8 closes on it (Mark, 2026-11-24):** D146 had L7 "ride on" the move. The move relocates about 48k lines, while L7 changes stored data. "Next lane, P8 waits for it (Recommended)": the move changes no stored data, as its tests show, and L7 runs as the very next lane, with P8 closing only once it has landed. Against landing both together. Outcome: refines D146.

  Links: area The stack · draws on engine-split D146 · plans engine-split P8 · summary The kernel move changes no stored data; L7 follows as the next lane and P8 closes only when it lands.

- **D216. mere-facts is rewritten onto resources (Mark, 2026-11-24):** `mere-facts` (782 lines) turns dramatis birth facts and subject associations into graph content, and is the one Mere crate besides pandect naming the kernel: it adds surface nodes at a `PortablePoint` (lib.rs:18). Graphshell host and Cleromancy take it. "Rewrite onto resources (Recommended)": it stays in Mere and emits Resource assertions only, and placing a node becomes the host's job when it shows the resource. Against moving it to Graphshell or to dramatis. Outcome: applies D146.

  Links: area The stack · draws on engine-split D146 · plans engine-split P8 · summary mere-facts stays in Mere and emits only Resource assertions; node placement is the host's.

D217 to D224 rule the envelope lane's forks (Graphshell `p8/cbor-envelope` `a90f7262`, Turnstone `021295ee`, unmerged). The envelope is in `chirograph/src/envelope.rs`, because the presentation sidecar every keyframe carries is a chirograph type. Its schema is `chirograph/wire/projection.cddl` and its vectors are `wire/vectors/`. A local rename of `sceno::Region::confidence` failed both vectors. Two built choices follow precedent and were not asked: the blake3 key-derivation context "graphshell projection envelope v1" (pandect's "mere resource digest v1", `graph_session_pin.rs:25`), and the payload embedded as a CBOR byte string, so the header verifies without decoding the scene (17 ms at 100k).

- **D217. The engine identity stays required, and "no engine" is declared (Mark, 2026-11-25):** only MereHost stamps an engine revision (`mere_host.rs:1503`), while about 45 producers (settings, resident status and devices, the identity endpoint, query_host, coop, canary, the endpoint catalog, the testkit, Turnstone's transfer endpoint) have no engine, and D208 as written would cut them off. "Required, with a declared 'no engine' (Recommended)": `engine` is an engine revision or an explicit no-engine marker, the binding covers either, and an omitted field is refused. Against each producer supplying its own identity, and against enveloping only engine keyframes. Outcome: refines D208.

  Links: area The stack · draws on engine-split D208, engine-split D210 · plans engine-split P8 · summary The envelope's engine field is required and is either an engine revision or a declared no-engine marker; omission is refused.

- **D218. The WIT door's resume takes a payload (Mark, 2026-11-25):** `resume: func(epoch: u64, revision: u64)` (`world.wit:206`, in graphshell-endpoint and host script) has no engine revision. "resume takes a payload (Recommended)": `resume: func(request: payload)` carries the request as cbor-core bytes, like every other door call, and the guests are rebuilt. Against adding an engine-revision parameter. Outcome: applies D210.

  Links: area The stack · draws on engine-split D210 · plans engine-split P8 · summary The WIT door's resume carries its request as a cbor-core payload.

- **D219. Resume replies that carry scenes travel in envelopes; the rest go plain (Mark, 2026-11-25):** the request and `Current` carry no scene, while `Diffs` carries several. "Scenes enveloped, rest plain (Recommended)": a Snapshot reply is a keyframe envelope, Diffs is a sequence of diff envelopes each bound alone, and the request and `Current` travel as plain canonical cbor-core. Against a resume envelope kind and against enveloping everything. Outcome: refines D210.

  Links: area The stack · draws on engine-split D210 · plans engine-split P8 · summary Snapshot and Diffs replies travel as keyframe and diff envelopes; resume requests and Current acknowledgements are plain canonical cbor-core.

- **D220. JSON at the native-messaging edge only (Mark, 2026-11-25):** the browser extension's `bridge.js` reads the snapshot's `session` and `presentation` as JSON over WebExtensions native messaging, which browsers fix as JSON (`browser_carrier.rs:14`). D210's "no reader is JavaScript" was wrong. Compared with moving that reading into wasm (a wasm-bindgen build, `wasm-unsafe-eval` in both manifests, about 120 lines into Rust, envelope bytes still base64 inside JSON), Mark chose "1: JSON at the native edge (Recommended)": the native host opens and verifies the envelope and gives the extension JSON, and `serde_json` stays only in `browser_carrier`. Against base64 envelopes checked in JavaScript and against the wasm move. Outcome: refines D210 with its one named exception.

  Links: area The stack · draws on engine-split D210 · plans engine-split P8 · summary The WebExtensions native-messaging hop is D210's one JSON exception; the native host verifies the envelope first.

- **D221. The binding covers the whole payload (Mark, 2026-11-25):** as built, the blake3 binding covers the scene, the presentation sidecar (73.9 of 118 MB at 100k), cache policy, session and protocol version. "Whole payload (Recommended)". Against the scene only. Outcome: refines D208.

  Links: area The stack · draws on engine-split D208 · plans engine-split P8 · summary The envelope's blake3 binding covers every byte of the payload, sidecar included.

- **D222. A test validates the vectors against the CDDL (Mark, 2026-11-25):** the only Rust validator, `cddl` 0.10.7, decodes through ciborium internally. "cddl dev-dep, test validates (Recommended)": a dev-dependency and a test validating both vectors. D209's exceptions become dev-only tools, and production code uses only cbor-core. Against keeping the schema as a document checked by hand. Outcome: refines D209.

  Links: area The stack · draws on engine-split D209, engine-split D210 · plans engine-split P8 · summary A dev-only cddl test validates the vectors; ciborium may appear only inside coset and dev-only tools.

- **D223. The envelope's cost at 100k is accepted and recorded (Mark, 2026-11-25):** on a synthetic 100k keyframe (104,870,460 bytes against JSON's 141,565,570) sealing takes 2.1 s and opening 2.0 to 2.2 s, with about 2.3 GB at peak. JSON took 0.23 s to encode and 0.49 s to decode, and E3's ciborium 0.36 s and 1.09 s. About 1.0 s of the seal is cbor-core's serde path building a value tree; the header alone verifies in 17 ms. "Accept, record the numbers (Recommended)". Against a streaming canonical encoder of our own, which would reverse D209. Outcome: applies D209.

  Links: area The stack · draws on engine-split D206, engine-split D209 · plans engine-split P8 · summary The envelope's 100k seal and open cost (about 2 s each, 2.3 GB peak) is accepted as the price of one codec.

- **D224. Payload decoding refuses unknown fields (Mark, 2026-11-25):** the schema forbids them, but serde ignored them, as the JSON wire did. "Refuse them (Recommended)": wire types are `deny_unknown_fields`, with a refusal test and a positive control, and a new field is a schema and version bump. Against ignoring them. Outcome: applies D210.

  Links: area The stack · draws on engine-split D210 · plans engine-split P8 · summary Envelope payloads refuse unknown fields; a new field is a schema and version bump.

- **D225. The resident's app door carries the CBOR wire item (Mark, 2026-11-25):** the lane found one carrier outside the rulings. `graphshell-door`'s AppBrokerClient and mere-resident's `app_broker` are Rust at both ends and carry live snapshots for mere-overmap and Turnstone's resident worker. They speak armillary's `ostiary` frames, a 32-bit length prefix around one JSON message, shared with the browser door "so one resident reads one framing", and no outside party dictates JSON there. "CBOR body for the app door (Recommended)": ostiary keeps its one length-prefixed frame, the app door's body becomes the canonical CBOR wire item carrying the envelope, and the browser door keeps JSON. Against base64 inside the JSON frame (about 157 MB at 100k) and against a second JSON exception. Outcome: applies D210.

  Links: area The stack · draws on engine-split D210, engine-split D220 · plans engine-split P8 · summary The resident's app door keeps ostiary's length-prefixed frame with a canonical CBOR body carrying the envelope; only the browser door stays JSON.

D226 to D229 rule the app-door lane's forks (armillary `p8/app-door-cbor` `530a0c7`, Graphshell `5e17db27`, unmerged; Turnstone needed no change). D225 supersedes armillary's djinn-slimming D9 where it kept custody, MCP and overmap "on the JSON wire". A misdialed JSON client on the app door now fails as a malformed frame with no typed refusal, which follows from D225.

- **D226. The lane ports the three JSON-faking harnesses and everything lands together (Mark, 2026-11-25):** knot-editor `mere_overlay/tests.rs`, dramatis castellan-client `custody_client/connection_tests.rs` and Mere's `support/fixtures/custody-projection/portable` fake the resident with JSON frames and break against armillary's CBOR app door. "Lane ports all three, lands together (Recommended)": in order, armillary, Graphshell, then the three ports, so nothing stays red. Against landing first and porting as a follow-up. Outcome: applies D225.

  Links: area The stack · draws on engine-split D225 · plans engine-split P8 · summary The app door lands with its three JSON-faking harnesses ported in the same sequence.

- **D227. The app door's CBOR frame bound is 256 MiB (Mark, 2026-11-25):** both doors shared a 1 MiB bound set by Chrome's 1 MB native-host-to-browser cap, which refused even a 1k-node keyframe (about 1.17 MB) on the app door. A 100k keyframe is about 118 MB. "256 MiB (Recommended)": about 2x headroom at 100k, the allocation exposure bounded by Djinn's admission of first-party applications. The browser door keeps 1 MiB. Against 128 MiB and chunked keyframes under 1 MiB. Outcome: new.

  Links: area The stack · draws on engine-split D225 · plans engine-split P8 · summary App-door CBOR frames are bounded at 256 MiB; the browser door keeps 1 MiB.

- **D228. BlobRequest moves to CBOR; PortableCardV1 stays JSON (Mark, 2026-11-25):** `BlobRequest` inside intent payloads is Rust at both ends (graphshell-door `blob_door`, mere-resident `resident_blob_door`). The browser extension reads `PortableCardV1` bytes (`bridge.js` parses them as JSON). "BlobRequest to CBOR, cards stay JSON (Recommended)": BlobRequest becomes cbor-core, and cards fall under D220's native-messaging edge. Against leaving both and moving both. Outcome: applies D209 and D220.

  Links: area The stack · draws on engine-split D209, engine-split D220 · plans engine-split P8 · summary BlobRequest payloads are cbor-core; PortableCardV1 stays JSON because the browser reads it.

- **D229. CBOR frames wipe only their body, and that is documented (Mark, 2026-11-25):** ostiary wipes every frame body buffer, but cbor-core first builds an in-memory value tree that is not wiped. JSON wrote straight into the wiped buffer. No app-door wire field is marked secret, so the wipe is defense in depth. "Accept, documented (Recommended)": ostiary's README and this record say that on CBOR frames only the body is wiped, revisited if a secret-bearing field joins the app door. Against holding for a review. Outcome: applies D209 and D223.

  Links: area The stack · draws on engine-split D209, engine-split D223, engine-split D225 · plans engine-split P8 · summary On CBOR frames ostiary wipes the body but not cbor-core's value tree; accepted while no app-door field is secret.

- **D230. Mere-route intent payloads move to cbor-core (Mark, 2026-11-25):** after D225 and D228, `SessionsActionV1`, `ApplyEditsV1` and their sibling intent payloads still crossed the app door as JSON inside the CBOR frame, decoded as JSON by the resident (`resident_mere.rs:1603`, `:2044`). Their callers are Rust in Graphshell (mere-overmap, mere-resident), Cleromancy, Knot and Turnstone, about 30 production sites, and no outside party reads them. "Move to cbor-core (Recommended)": every mere-route intent payload becomes canonical, strictly decoded cbor-core in one lane, landed resident first and callers in the same sequence, which leaves `PortableCardV1` as the app door's only JSON. Against leaving them as an application format. Outcome: applies D209 and D228.

  Links: area The stack · draws on engine-split D209, engine-split D225, engine-split D228 · plans engine-split P8 · summary Mere-route intent payloads are canonical cbor-core; on the app door only PortableCardV1 stays JSON.

- **D231. The door owns the encoding: every app-door intent payload is cbor-core, and resources keep their codecs (Mark, 2026-11-25):** D230's question claimed that moving the mere route would leave `PortableCardV1` as the app door's only JSON. The D230 lane found that wrong. Identity (`TransferAcceptIntentV1` and its confirmations), reservoir `EnsureMereV1`, site publish and chunk, graphshell-host coop, canary, `live_endpoint` and MereHost's `OpenAddressV1` also cross as JSON intent payloads, and resources carry declared codecs of their own (`SessionGraphV1`, `PendingMergeV1`, the catalog card, saved views, `BlobLedger`, `PortableCardV1`). "All intent payloads; resources keep codecs (Recommended)": every app-door intent payload becomes canonical cbor-core. The browser door and the MCP bridge translate to JSON at their edges from the same Rust types. A resource's bytes are content named by its declared codec, not door encoding, and do not change. Against the mere route only, and against giving resources CBOR codecs too. Outcome: refines D230.

  Links: area The stack · draws on engine-split D220, engine-split D228, engine-split D230 · plans engine-split P8 · summary Every app-door intent payload is canonical cbor-core and edges translate to JSON from the same types; resource bytes keep their declared codecs.

- **D232. The MCP bridge translates agents' JSON by type (Mark, 2026-11-25):** `graphshell-mcp` (Turnstone, `tools.rs:139-143`) forwards an agent's payload as JSON bytes, and MCP is JSON-RPC by protocol. In a binary format `uuid` accepts only 16 raw bytes (uuid 1.29.3 `serde_support.rs:89-98`), so a blind conversion would refuse every SessionId-bearing payload. "Typed translation at the bridge (Recommended)": the bridge maps each known intent to its Rust type, parses the agent's JSON into it, re-encodes canonical CBOR and refuses unknown intents, and `mere_actions` keeps describing JSON. Against blind conversion and against a JSON path in the resident. Outcome: applies D220 and D231.

  Links: area The stack · draws on engine-split D220, engine-split D231 · plans engine-split P8 · summary Agents' JSON payloads are parsed into their Rust types at the MCP bridge and re-encoded as CBOR; unknown intents are refused.

- **D233. Payload schema names keep their versions across the encoding change (Mark, 2026-11-25):** in CBOR a SessionId is 16 bytes, not a uuid string, so bytes change shape while the Rust types do not. "Keep v1 (Recommended)": a schema name names the type's shape, the door owns the encoding, and D224's bump covers changes to a type. Against bumping every name to v2. Outcome: refines D224.

  Links: area The stack · draws on engine-split D224, engine-split D231 · plans engine-split P8 · summary Payload schema names version the type's shape, not the door's encoding; the move to CBOR keeps them at v1.

- **D234. D231 takes in Distillery and Isocosm (Mark, 2026-11-25):** the generic `graphshell-client` `invoke` and chirograph `compose_payload` build every endpoint's payload, so moving them to CBOR breaks each JSON decoder they reach. Those are Distillery's inference route (eight decoders, `inference.rs:1929-1990`) and Isocosm's endpoints (mesocosm-runtime, cosmograph-host, `graph_world`, isocosm-native), beside the Knot, Cleromancy, Turnstone and dramatis-surface endpoint intents the lane had already moved. "Yes, into this lane (Recommended)": both move under D231, landing after Graphshell and dramatis (back to back) with Turnstone, Cleromancy and Knot, each built against the branches first. Against keeping the generic client on JSON, which would give a payload a different codec depending on who built it. Outcome: applies D231.

  Links: area The stack · draws on engine-split D231 · plans engine-split P8 · summary D231's intent payload move covers every endpoint the generic client reaches, Distillery and Isocosm included, landed in one sequence.

- **D235. Isocosm's line-codec consumer moves onto the envelope in the D231 lane, and all seven repos land together (Mark, 2026-11-25):** Isocosm main has been red since Graphshell `1fc18a9e` removed `chirograph::line` under D210. `isocosm-genet/src/family_guest.rs` still uses it and `graphshell_client::pump::LinePump` (:27, :203, :209, :293), and nothing checked Isocosm's build before that landing. The lane's Isocosm port can't commit past a hook that fails on that file, and landing the other six first would also break Isocosm's endpoints, which still decode JSON. "Lane ports it, all 7 land": the lane moves `family_guest.rs` onto the envelope carrier, and Graphshell, dramatis, Turnstone, Cleromancy, Knot, Distillery and Isocosm land in one sequence. Against landing six and leaving Isocosm to a later lane. Outcome: applies D210 and D234.

  Links: area The stack · draws on engine-split D210, engine-split D234 · plans engine-split P8 · summary The consumer D210's landing broke is ported in the same lane, and no landing leaves a main redder than it found it.

- **D236. Wherever JSON enters, typed per-intent translation applies, from people as well as agents (Mark, 2026-11-25):** Isocosm's VTT table sends JSON that a person types into a text field. The lane converted it generically (JSON value to CBOR, `isocosm-genet/src/family_view.rs:118`), which works for strings and numbers but refuses a uuid or bytes field. "Typed, like D232": the table maps each intent to its Rust type, parses the typed JSON into it and re-encodes canonical CBOR, done in the D231 lane. Against keeping the generic conversion. Outcome: refines D232.

  Links: area The stack · draws on engine-split D232 · plans engine-split P8 · summary JSON from a person or an agent is parsed into the intent's Rust type before it becomes CBOR, never converted blind.

- **D237. Isocosm's game takes a typed input at the door (Mark, 2026-11-25):** `vtt.apply` handed the app-door payload to `submit_game_access`, which reads it as JSON (`isocosm-native/src/native/game.rs:376`) and never keeps the bytes. Under D231 the door sends CBOR, so a valid `vtt.apply` would be refused. Internal callers (seats, roster, statements, storylets, adventure) build JSON only to have it parsed straight back. "Typed entry point (Recommended)": a new `submit_game_input(&Input)` is what the byte functions call once they've parsed their JSON. The endpoint decodes the CBOR into `Input` and calls it directly, and internal callers stay as they are. Against re-encoding JSON at the endpoint, and against moving the game's input bytes to CBOR everywhere. Outcome: applies D231.

  Links: area The stack · draws on engine-split D231 · plans engine-split P8 · summary The door decodes CBOR into the game's typed input; the game's internal JSON byte path is untouched and the door carries no JSON.

- **D238. A typed JSON table lives beside the types it parses (Mark, 2026-11-25):** D236's VTT table can't share D232's, which covers mere-route intents and lives in Turnstone. "isocosm-native (Recommended)": `vtt_payload(intent, json)` goes beside the decoders that own the operation types, `isocosm-genet`'s `family_view.rs` calls it and refuses unknown intents. Against placing it in `isocosm-genet`, which would import every type. Outcome: refines D236.

  Links: area The stack · draws on engine-split D236 · plans engine-split P8 · summary Each typed JSON-to-CBOR table sits with the crate that owns the intent types, so the mapping cannot drift from them.

- **D239. Bytes ciborium stored get a clean break, not a normalising read (Mark, 2026-11-25):** the D209 lane found that ciborium wrote struct fields in declaration order and cbor-core sorts map keys. Lengths, widths and tags all match. eidetic packs came out byte-identical across 2000 random bodies and every fixture, and `FIXTURE_BLAKE3` still holds. Sporran's records do not: insigne's signatures stay valid, but every `CarryRef` over a certificate, epoch record or revocation ledger moves (one epoch record goes from `d8c66fe1…` to `5e750dfc…`), and stored `.cert`/`.cbor` files and issued pairing QR codes fail strict decoding. The lane had read pre-D209 `.hock` manifests through a lenient fallback with no expiry. For sporran, "Clean break": cbor-core, old records and QR codes are refused, and devices re-pair. For manifests, "Clean break": strict only, and pre-D209 manifests are refused. Against normalising once and re-deriving refs, against a ciborium exception in sporran, and against the lenient fallback or a rewrite on load. Outcome: refines D209, whose read-once normalisation of stored files leaves the doctrine.

  Links: area The stack · draws on engine-split D209 · plans engine-split P8 · summary Stored bytes ciborium wrote are refused by strict cbor-core; no normalising reader or migration is kept.

- **D240. The hocket hand-off signs canonical bytes at format v3 (Mark, 2026-11-25):** hocket-project's hand-off carries an Ed25519 signature over ciborium's bytes of `UnsignedHandoff`, so signing cbor-core's sorted bytes breaks every existing `.handoff`. "Bump to v3, drop v2 (Recommended)": `FORMAT_VERSION` 3, salt `hocket/handoff/v3/`, the signature covers canonical cbor-core bytes, v2 envelopes are refused, and ciborium leaves woodshed. Against verifying v2 over raw bytes and against a ciborium exception. Outcome: applies D239.

  Links: area The stack · draws on engine-split D239 · plans engine-split P8 · summary Hand-offs sign canonical CBOR at v3; v2 envelopes are refused.

- **D241. pandect is generic over an engine trait beside `RdfSource` (Mark, 2026-11-25):** The kernel-move lane measured pandect's 29 kernel-naming src files: 41 `impl Graph` methods, 14 lifecycle, 8 resource-side and 19 surface-reading, with the surface reads clustered in about 5.9k lines (`addressable_graph`, `personal_sync`, `access`, `live_graph`, `furnace`, `image_store`, `memory_levels`). `mere::RdfSource` (`engine/src/projection.rs:116`) is already implemented by both the kernel `Graph` and `ResourceGraph`. "Engine trait, ~24 methods (Recommended)": a trait in the `mere` crate covering snapshot, replay, apply, revert, the session clock, facets, the resource store, held state and fork, with associated `Delta`, `Edit`, `Snapshot`, `Held` and `Part` types. The surface-reading modules stay concrete on the kernel `Graph`, and their home is ruled before Mere drops graph-kernel. Against a second surface trait, and against moving the readers with `Graph` now. Outcome: applies D146 and the D146 assessment's F1 (a).

  Links: area The stack · draws on engine-split D146 · plans engine-split P8 · summary pandect becomes generic over a ~24-method engine trait; its surface-reading modules stay concrete until their home is ruled.

- **D242. The journal carries an engine envelope: resource deltas, and surface deltas the engine doesn't name (Mark, 2026-11-25):** `CapturedDelta` has 50 variants (`capture.rs:54-296`). Two are pure engine data (`ReplaySetResourceRecordById`, `ReplaySetResourceEdgesByIds`), and `ReplaySetShownResourceById` is the surface-to-resource binding D8 gives the workspace. Every stored and wire form tags variants by name: pandect's journal is JSON (`graph_session.rs:1650`), muniment's digest writes the variant name, and the wire is CBOR. "Engine envelope (Recommended)": the engine owns `ResourceDelta` and `JournalDelta<S> = Resource | Surface(S)`, with serde dispatching by variant name so journal, digest and wire bytes stay identical, one journal and one cursor. The kernel enum stays intact in step 1 and converts into the envelope. Against moving all 50 variants into the engine. The lane also found that assertions between two surfaces live on surface edges, not in the resource store (`assertion_write.rs:503-519`); D147's probe and L7 take that as given. Outcome: applies D148 and D212.

  Links: area The stack · draws on engine-split D148, engine-split D212 · plans engine-split P8 · summary One journal holds JournalDelta<S>: the engine's ResourceDelta, or a surface delta it doesn't name, with bytes unchanged.

- **D243. The resource half becomes an engine recorded store (Mark, 2026-11-25):** The resource-side `impl Graph` code is 5,556 lines. About 1,600 touch no surface state and about 3,900 mix in `NodeKey` and the surface join (`assertion_write`, `handle_index`, `resource_content`). "Engine recorded store (Recommended)": `mere::model` gains a recorded store of `ResourceGraph`, the handle index and a recorder emitting `ResourceDelta`. The resource arms go there, the join arms move with `Graph`, which holds the store and delegates to it, all in Mere in step 1. Against a store in pandect, and against deferring the split. Outcome: applies D146.

  Links: area The stack · draws on engine-split D146 · plans engine-split P8 · summary Resource-side Graph code becomes a recorded store in mere::model that Graph holds and delegates to.

- **D244. pandect takes the graph as a type parameter, defaulted until graph-kernel drops (Mark, 2026-11-25):** A type parameter threads `G` through 13 pandect pub types (`GraphSession`, `MereSessions`, `PendingMerge` and others), which consumers name on about 176 lines in 44 files. A trait object would need type-erased deltas and snapshots and downcasts at about 150 consumer edit closures. "Type param, default (Recommended)": `G = kernel::graph::Graph` through steps 1 to 3 in the HashMap pattern, consumers name `G` through one alias per crate root in their flip commits, and Mere drops the default with graph-kernel. Against a trait object and against no default. Outcome: applies D241.

  Links: area The stack · draws on engine-split D241 · plans engine-split P8 · summary pandect is generic with a defaulted graph type parameter so step 1 is additive; consumers name it before the default goes.

- **D245. Probe 1 runs on a minimal test surface (Mark, 2026-11-25):** `pandect/tests/p8_reopen.rs` adds surface nodes and asserts between them on the kernel `Graph`. "Minimal test surface (Recommended)": a dev-only implementation in pandect's test support, a surface-to-resource id map with a small delta and assertions through the engine store, proving that surface and resource deltas share one journal, cursor and digest with no kernel. Against running on the kernel until it drops, and against a resource-only implementation. Outcome: applies D241 and D242.

  Links: area The stack · draws on engine-split D241, engine-split D242 · plans engine-split P8 · summary Probe 1 runs on a dev-only minimal surface in pandect, with no kernel.

- **D246. Personal-facts records stored as node facets get a clean break (Mark, 2026-11-25):** Under D216, `mere-facts` writes resource facets, so sessions holding facts as surface-node facets would go unread and be refused by the new `validate`. "Clean break (Recommended)": as D239 ruled, old node-facet records are refused and no legacy reader is kept. D215's "the move changes no stored data" holds for the move itself; this is D216's own change. Against reading both forms, and against migrating on open. Outcome: applies D239 and refines the reading of D215.

  Links: area The stack · draws on engine-split D215, engine-split D216, engine-split D239 · plans engine-split P8 · summary Old node-facet personal facts are refused; D215 covers the move, not D216's rewrite.

- **D247. Personal facts are resource facets now and become RDF statements with L7 (Mark, 2026-11-25):** Resource facets are JSON in the resource `FacetStore` (`engine/src/model/resource_graph.rs:40`), which `RdfSource for ResourceGraph` never exports (`projection.rs:255`, edges only). So facets are out of SPARQL, SHACL, export and D147's digest. Statements would be resource edges with a dramatis predicate vocabulary. "Facets now, RDF with L7 (Recommended)": the move lane writes facets through the `page_claims.rs` path, and L7 gives the dramatis facts a declared vocabulary and moves them to RDF statements. Against statements now, and against facets permanently. Outcome: refines D216.

  Links: area The stack · draws on engine-split D216 · plans engine-split P8 · summary mere-facts writes resource facets in the move; L7 makes the facts RDF statements under a declared vocabulary.

- **D248. The personal-facts rewrite lands with Graphshell's tamper test, in the consumer-flip lane (Mark, 2026-11-25):** Under D246 and D247 facts place no surface node, so mere-resident's `personal_facts_two_apps_share_exact_revisions_and_refuse_tampering` (`resident_mere.rs:4207`), which forges a `ReplaySetNodeFacetById` on a record's node, replays as a silent no-op and is Accepted where it expected Rejected. "Land with Graphshell test fix (Recommended)": the facts commit lands with a mere-resident test update in the consumer-flip lane. The tamper becomes a `ReplaySetResourceRecordById` carrying altered facts, which `validate` rejects, and the node-facet forgery stays as a no-op case. Mere's step 1 lands without it. Against the kernel refusing replays on missing nodes, and against keeping a bare node per record. Outcome: applies D246 and D247.

  Links: area The stack · draws on engine-split D246, engine-split D247 · plans engine-split P8 · summary The facts rewrite waits for the consumer flip, landing with Graphshell's tamper test rewritten onto resource records.

- **D249. The journal is engine-generic over the graph's delta type (Mark, 2026-11-25):** With pandect's default `G = kernel::graph::Graph` (D244), journal entries must stay the kernel's `AttributedDelta`: Turnstone matches them as `CapturedDelta` (`ports/graphshell/src/product.rs:2331`) and Graphshell cartography builds `GraphJournal::new()` and calls `record` and `replay` itself (`fold_and_source_time.rs:326`). "Engine journal over G::Delta (Recommended)": an engine journal stores `Attributed<G::Delta>`; the kernel's delta is `CapturedDelta` and a new host's is `JournalDelta<S>`; the kernel's `GraphJournal` becomes an alias, and its `migrated_*` methods move to an extension trait used only by kernel tests. Against a per-host journal as an associated type, and against envelope entries for all hosts now. Outcome: applies D148, D242 and D244.

  Links: area The stack · draws on engine-split D148, engine-split D242, engine-split D244 · plans engine-split P8 · summary One engine journal type is generic over the graph's delta; the kernel's GraphJournal is its alias, so no consumer changes.

- **D250. The recorded store returns the deltas it makes, and the host records them (Mark, 2026-11-25):** `set_resource_record` (`resource.rs:59-140`) mixes the binding check, the revision bump and frozen-link validation into the store write. "Store returns deltas (Recommended)": store writes validate, apply and return the `ResourceDelta`s they made, and the host records them in its one journal with its surface deltas, so one cursor and one recorder stay with the host. Against a store holding its own forwarding recorder. Outcome: refines D243.

  Links: area The stack · draws on engine-split D243 · plans engine-split P8 · summary Store writes are pure and return their ResourceDeltas; only the host records, on one cursor.

- **D251. Replay carries host state as a sixth associated type, and replay points are engine-generic (Mark, 2026-11-25):** Every `GraphJournal` replay method threads the kernel's `ReplayAttribution` through the journal prefix, and D161's `ReplayPoint` stores it between calls; pandect resumes from one in `open` (`graph_session.rs:1024-1051`) and `graph_at`/`hold_replay_point`. Once `GraphJournal` is an alias of a mere type the kernel cannot keep inherent methods on it, and none of D241's five associated types holds that state. No consumer uses the replay-point API; pandect does. "Carry type + ReplayPoint<G> (Recommended)": the trait gains `type Carry: Clone` (the kernel's is `ReplayAttribution`), mere gets `ReplayPoint<G> { cursor, graph, carry }` with a kernel alias, and `ReplayRefused` moves to mere, so every host keeps D161's checkpoint reopen. Against an opaque point type with four trait methods, and against kernel-only replay points. Outcome: refines D241 and D249.

  Links: area The stack · draws on engine-split D161, engine-split D241, engine-split D249 · plans engine-split P8 · summary The engine trait gains a Carry type and mere owns a generic ReplayPoint, so every host keeps checkpoint reopen.

- **D252. Generic open shares one core; the kernel installs the legacy translation as a private hook (Mark, 2026-11-25):** pandect's `open` validates and replays a `LegacyTranslationReceipt` for `LegacySurfaceV1` sessions (`graph_session.rs:918-1038`), and `graph_at` (`:1956`) and undo (`:1818`) read it; it is kernel types throughout and only kernel sessions can hold one. "Shared core, private hook (Recommended)": one open path, the kernel-specialised `open` installs the translation hook, and any other host's `open_with` refuses a stored receipt as `Corrupt`. No public API is added and kernel behaviour is unchanged. Against a private `LegacyHost` trait every host implements, and against a second, legacy-free open path. Outcome: applies D241 and D244.

  Links: area The stack · draws on engine-split D241, engine-split D244 · plans engine-split P8 · summary One generic open; legacy translation is a kernel-only private hook, refused as Corrupt elsewhere.

  *Overridden 2026-12-03 by graphshell:long-runs D78 (Mark, "D70 wins; give the session up"): the translation hook and its reader are gone, and open refuses a stored `legacy-translation.json`, or a `legacy-surface-v1` placement, by name and leaves it as it is.*

- **D253. Undo goes generic in step 1; merge stays on the kernel graph until it moves (Mark, 2026-11-25):** The trait's `Part` reaches five pub types D244 didn't list: undo's `Kept` and `Reverted` (`graph_session.rs:299`, `:308`) and merge's `MergeConflict`, `Refused` and `DroppedChoice` (`graph_session_merge.rs`), and merge also needs `part_edits`, `part_of`, `part_value`, `part_node` and `recreate_node_edits`. "Undo generic, merge later (Recommended)": `Kept` and `Reverted` take `G` (15 types in all), merge stays concrete on the kernel `Graph` in step 1, and `PendingMerge`'s `G` is a placeholder until merge moves, which is ruled with the surface-reading modules' home before Mere drops graph-kernel. Against all five and merge now, and against undo and merge both kernel-only. Outcome: refines D244.

  Links: area The stack · draws on engine-split D241, engine-split D244 · plans engine-split P8 · summary Undo's Kept and Reverted take G now; merge and its Part types stay on the kernel graph until ruled with the surface readers.

- **D254. ProductCodicilV3 stays on the kernel snapshot until the consumer flips (Mark, 2026-11-25):** Its only graph-dependent field is `graph: GraphSnapshot`, which would become `G::Snapshot`. Rust cannot infer `G` from an associated-type field and a default parameter does not take part in inference, so Turnstone's bare literals (`let mut codicil = ProductCodicilV3 { .. }`, `ports/graphshell/src/product.rs` 1469, 2133, 2244, 2287, 2407) fail with E0283; the lane reproduced this in a 10-line rustc test. Graphshell's one literal (`transfer_staging.rs:309`) is typed by context and compiles. No other of the 15 types has a consumer literal. "Stays concrete for now (Recommended)": 12 of D244's 13 types plus `Kept` and `Reverted` take `G` in step 1, and `ProductCodicilV3` takes `G` in the consumer flips with the per-crate alias. Against parameterising it by the snapshot type, and against threading `G` and editing Turnstone's literals in step 1. Outcome: refines D244 and D253.

  Links: area The stack · draws on engine-split D244, engine-split D253 · plans engine-split P8 · summary ProductCodicilV3 stays concrete in step 1 because Turnstone's bare literals can't infer G; it takes G in the flips.

- **D255. incipit-graph carries its own copy of the lens probe's fixtures (Mark, 2026-11-26):** The kernel arrived in Graphshell with history (D106's method: 265 commits, about +1.1 MiB packed). Its one reach outside the crate is the declared-lens L3 probe `examples/lens_dispatch.rs:49-50`, which `include_str!`s `workspace.toml` and `workspace_lens.toml` from Mere's `engine/src/profile/fixtures/`. Mere's engine tests read the same two files (`profile/tests/support.rs:19-20`). At `host/crates/incipit/graph` that path is gone, so the example, `check --all-targets` and the clippy hook fail. "Copy fixtures into the crate (Recommended)": the two files are copied byte for byte into `examples/fixtures/` and the include paths change, so the probe keeps running in Graphshell, at the cost of a copy that can drift from the engine's. Against leaving the example in Mere to retire with graph-kernel, and against Mere exporting the fixtures. Outcome: applies D211.

  Links: area The stack · draws on engine-split D106, engine-split D211 · plans engine-split P8 · summary The lens_dispatch probe moves with incipit-graph and carries a byte copy of its two engine fixtures.

- **D256. pandect's surface half is copied into Graphshell's `incipit-session` before the flips (Mark, 2026-11-26):** A read-only assessment (`Code/testing/engine-split/lane3_pandect_concrete_assessment.md`) found that once a consumer's `kernel` row names incipit-graph, about 4.7k non-test pandect lines still bound to mere-kernel's `Graph` stop compiling for it. These are `addressable_graph` 2,248, `live_graph` 376, `furnace` 320, `snapshot_merge` 336, and the surface parts of `access`, `memory_levels`, `image_store`, codicil redaction and compose and `fork_component`. They read nodes, urls, tags, visits and `GraphSnapshot` fields. A second surface trait covering them would be 40+ methods plus 2–3 view types, and pandect taking incipit-graph by git closes a mere.git↔graphshell.git cycle that the cycle-breaks plan forbids. So D241's ruling on their home is needed before lane 3, not lane 4. "New Graphshell crate, copied (Recommended)": a crate beside incipit-graph that takes incipit-graph and pandect, landed additively as step 2b, while pandect keeps its mere-kernel copies until lane 4 deletes them. No repo edge is added. Consumer imports move: Graphshell about 55, Turnstone about 19, Cleromancy about 24. Asked its name: "incipit-session (Recommended)", at `host/crates/incipit/session`. Against folding it into graphshell-host and mere-resident, and against a second surface trait. Outcome: refines D241 and the landing order (D146 assessment §4).

  Links: area The stack · draws on engine-split D8, engine-split D146, engine-split D241 · plans engine-split P8 · summary pandect's surface readers are copied into Graphshell's incipit-session as step 2b, before the consumer flips; lane 4 deletes pandect's copies.

- **D257. pandect's transaction, operation and constructor families go generic through a publication hook (Mark, 2026-11-26):** Inherent `GraphSession` methods cannot be defined outside pandect, and consumers call them often: `MereSessions::new` at 36 sites, `transact_view` 11 in Graphshell, `operation_*` 7 in Turnstone and 4 in Distillery, `page_claims` 4 in Graphshell and 6 in Turnstone. "Hook + _with twins + resource write (Recommended)": the publishing path of `transact_change_with` and `commit_candidate_with` takes a host publication hook in place of `prepare_resident_publication`; `begin_recorded`, `new_recorded` and `open_codicil_*` get `_with` twins; `SessionGraph` gains one recorded resource-record write, for `page_claims` and `mere-facts`. About 1,650 lines touched and 400 changed, with no surface method. Against making pandect's internals pub for Graphshell extension traits. Outcome: refines D241 and D244.

  Links: area The stack · draws on engine-split D241, engine-split D244 · plans engine-split P8 · summary pandect's transactions, operations and constructors go generic in place via a publication hook, _with twins and one engine resource write.

- **D258. Merge stays in pandect, generic over a grown `SessionGraph` (Mark, 2026-11-26):** Merge (`graph_session_merge.rs`, 911 lines plus 1,991 test lines) is one of pandect's jobs (plan:116), and D253 left it on the kernel graph. Kept kernel-only, it breaks Graphshell's `merge_in` and `apply_merge` (about 9 calls) and Knot's merge types (6 uses) at the flip. "Grow SessionGraph ~8 methods (Recommended)": D253's `part_edits`, `part_of`, `part_value`, `part_node` and `recreate_node_edits`, plus node by id, node iteration and `persisted_edges_between`, join the engine trait, and merge stays in Mere. This grows the existing trait, not a second one. Against copying merge into incipit-session. Outcome: refines D253.

  Links: area The stack · draws on engine-split D241, engine-split D253 · plans engine-split P8 · summary SessionGraph grows about eight methods so merge goes generic and stays in pandect.

- **D259. Personal sync keeps its protocol in pandect and folds through the host (Mark, 2026-11-26):** About 550 of `personal_sync`'s 2,157 non-test lines build a graph (`materialize` 1315–1484, `apply_event` 1486–1672, the assertions index), and the rest is protocol that doesn't touch the graph. Graphshell uses it 21 times and Cleromancy 16. "Protocol stays, host fold (Recommended)": pandect keeps the protocol and `materialize` takes a host-supplied fold, whose incipit version lives in incipit-session. Against moving the whole module. Outcome: applies D256.

  Links: area The stack · draws on engine-split D256 · plans engine-split P8 · summary pandect keeps the personal-sync protocol; materialize takes a host fold, incipit's in incipit-session.

- **D260. The legacy translation hook is installable, so old sessions still open after the flip (Mark, 2026-11-26):** Under D252 only mere-kernel's specialised `open` installs the hook, so after the flip a stored `LegacySurfaceV1` receipt would be refused as `Corrupt`. "Installable hook, keep reading (Recommended)": the hook becomes installable from outside pandect, with `LegacyTranslationReceipt<G>` generic (its read path needs trait methods plus the snapshot's `assertion_schema`), and incipit-session installs incipit's hook. That keeps D252's "kernel behaviour unchanged", with the kernel being what moves. Against a clean break. Outcome: refines D252.

  Links: area The stack · draws on engine-split D252 · plans engine-split P8 · summary The legacy translation hook becomes installable; incipit-session installs it so receipt-bearing sessions open after the flip.

  *Overridden 2026-12-03 by graphshell:long-runs D78 (Mark, "D70 wins; give the session up"): no hook is installable any more and incipit-session installs none; a receipt-bearing session is refused by name.*

- **D261. mere-facts goes generic over `SessionGraph` and stays in Mere (Mark, 2026-11-26):** The held rewrite (`9f03eafdf`, D248) still takes `&mut kernel::graph::Graph` in nine functions (`save_birth`, `births`, `contacts`, `associations`, `save_association`, `validate`, `validate_for_persona`, ...), with about 15 Graphshell call sites. "Generic over SessionGraph (Recommended)": through D257's resource-record write it stays beside the engine as D216 ruled. The held commit is rebuilt on that, and it still lands with Graphshell's tamper test in its flip (D248). Against moving its graph half to Graphshell. Outcome: applies D216 and D257.

  Links: area The stack · draws on engine-split D216, engine-split D248, engine-split D257 · plans engine-split P8 · summary mere-facts becomes generic over SessionGraph via the engine resource write; it stays in Mere and lands with the Graphshell flip.

- **D262. Consumers take the `_with` constructors at the flip, and lane 4 renames them back (Mark, 2026-11-26):** The specialised constructors (`MereSessions::new`, `open`, `begin`, ...) build mere-kernel graphs, so in their flip commits consumers move to the generic `_with` twins, about 80 call sites. "Rename back in lane 4", over the recommended permanent `_with` names: when the default type and the specialised constructors go, lane 4 renames `_with` back to the plain names, a second rewrite of the same sites, so the final API reads `new`, `open` and `begin`. Outcome: refines D244.

  Links: area The stack · draws on engine-split D244 · plans engine-split P8 · summary Consumers use _with constructors from the flip; lane 4 renames them back to new/open/begin.

- **D263. Lane 3 lands root by root only if the red window is short (Mark, 2026-11-26):** `MereHost` returns the kernel `Graph` and `GraphSession<B>` (`mere_host.rs:731`, `760`, `865`), and Turnstone's `ports/graphshell` names `MereHost` 120 times, so Turnstone is red from Graphshell's flip until its own. Offered one push of every root's commit (recommended) or root by root accepting a red window. Answer: "If you can do it without taking hours, 2. Otherwise it has to be 1." So every root's flip is built and verified in worktrees before any lands, and they are then pushed root by root in order, back to back. If they cannot land within minutes of each other, they go as one push. Outcome: refines the D146 assessment §4 step 3.

  Links: area The stack · draws on engine-split D146 · plans engine-split P8 · summary All flips are prepared and verified first, then pushed root by root back to back; if the red window would run to hours, one push.

- **D264. Merge goes generic over a sub-trait, `MergeGraph: SessionGraph` (Mark, 2026-11-26):** Step 1b found D258 cannot be additive: Graphshell's `incipit-graph` implements `SessionGraph` with the kernel's code (`session_graph.rs`), so any new required method stops Graphshell's host from building against Mere's head. Generic merge also needs about 15 methods, not 8: D258's eight, plus `CopiedFrom` reads, the edge-set and `MergedFrom` delta constructors, `remap_ids`, touched classification, part kinds and an unattributed scratch replay (merge uses `replay()`, not `replay_as`). "Sub-trait MergeGraph (Recommended)": merge takes `G: MergeGraph`, a trait in mere extending `SessionGraph`; the kernel implements it in Mere, `incipit-graph` in step 2b. Against provided methods that refuse by default behind a `MERGES` flag, and against required methods landed with a paired Graphshell commit. D258's "not a second trait" was aimed at a surface trait and does not cover this. Outcome: refines D258.

  Links: area The stack · draws on engine-split D258 · plans engine-split P8 · summary Merge takes G: MergeGraph, a sub-trait of SessionGraph; the kernel implements it now, incipit-graph in step 2b.

- **D265. Codicil schema ids come from an installed hook (Mark, 2026-11-26):** `TypedPayload` for `GraphCodicil` names the kernel's schema ids (`mere.graph-snapshot/v4`, profiled v4, the v3, v2 and v1 adapters). After the flip incipit must read the same ids or old codicils stop opening, and the orphan rule keeps `incipit-session` from implementing `TypedPayload` for pandect's type. Graphshell calls `open_codicil_*` and `graph_codicil` at 4 sites, all in `resident_mere.rs`. "Installed schema hook (Recommended)": the ids come from a hook installed like the publication and legacy hooks, and the kernel's and incipit's both name v4. Against one blanket impl over every `G` with the kernel's ids, and against leaving codicils kernel-only until `incipit-session`. Outcome: refines D257.

  Links: area The stack · draws on engine-split D257, engine-split D254 · plans engine-split P8 · summary GraphCodicil's schema ids come from an installed hook; kernel and incipit both name v4.

- **D266. eidetic gains a runtime-schema typed save, load and list for the codicil hook (Mark, 2026-11-26):** D265's hook cannot be carried as a value as ruled: eidetic's `TypedPayload::schema_ref()` is static (`eidetic-core/src/typed.rs:53`), and `save_typed_sealed`, `load_typed_sealed` and `list_typed` all read `T::schema_ref()`. The generic save also needs the host's redaction, since `RedactionPolicy::apply` edits surface fields, and compose stays on the kernel graph (`merge_graph_codicils` uses the surface's `snapshot_merge`). "Value hook + eidetic runtime form (Recommended)": eidetic gains a save, load and list that take the schema at runtime, `save_typed_sealed` calls it so nothing is duplicated, and pandect's installed hook supplies the ids and the redaction. The eidetic commit lands first. Against a type-level hook on a host marker type, against pandect copying the typed save, and against a global registry. Outcome: refines D265.

  Links: area The stack · draws on engine-split D265 · plans engine-split P8 · summary eidetic's typed layer takes a runtime schema; pandect's codicil hook supplies ids and redaction through it.

- **D267. Consumers keep the plain constructor names through incipit-session's extension traits (Mark, 2026-11-26):** Step 2b found D262's premise does not hold: `MereSessions::new_with` installs no hooks, so moving callers to `_with` would silently drop publication, legacy and codicil. incipit-session's `IncipitSessions` and `IncipitSession` traits give `new`, `open`, `begin`, `begin_recorded`, `open_codicil_checked`, `open_codicil_from_checked`, `open_resident_graph`, `resident_store`, `publish_resident_checkpoint` and `transact_live` over incipit-graph with every incipit hook installed, and resolve over the kernel's inherent methods because those apply only to the kernel graph. "Keep plain names (Recommended)": lane 3 changes aliases and imports only, and lane 4 has nothing to rename back. Against distinct trait names, about 80 rewritten sites, renamed back in lane 4. Outcome: replaces D262.

  Links: area The stack · draws on engine-split D262, engine-split D256 · plans engine-split P8 · summary Consumers keep MereSessions::new and the rest through incipit-session's extension traits; no rename in lane 3 or lane 4.

- **D268. Step 2b's smaller forks take the recommendations (Mark, 2026-11-26):** Under Mark's "i'll accept the recommendations unless there are significant forks". (1) pandect gains `GraphSession::backend()` and `MereSessions::backend()`, an additive Mere commit, so incipit-session's `resident_store`, `publish_resident_checkpoint` and `open_resident_graph` keep pandect's signatures; against passing the store as a first argument at about five Graphshell host sites. (2) incipit-session's compose records pandect's tooling string, so a compose over incipit names the same manifest as the kernel's; against its own string. (3) `.projection()` is inherent on `PersonalGraphReplica` and cannot be shadowed, so callers write `.projection_with(&IncipitFold)`: about 9 Graphshell, 3 Turnstone and 11 Cleromancy sites in lane 3; against an incipit free function. Outcome: applies D256, D259.

  Links: area The stack · draws on engine-split D256, engine-split D259 · plans engine-split P8 · summary pandect hands out its backend, compose keeps pandect's tooling string, and callers write projection_with(&IncipitFold).

- **D269. Legacy qualification is dropped, not ported (Mark, 2026-11-27):** Lane 3 found pandect's `qualify_legacy` family, which upgrades a stored `LegacySurfaceV1` session to recorded placement and writes its translation receipt, is defined only for the kernel graph, with kernel types in the stored placement. Its one caller outside Mere is graphshell-host's `MereHost::open_legacy_session_with_content_context`, whose only caller is its own test. D260 made reading a receipt installable, not making one. Old sessions keep opening after the flip: unqualified ones as unqualified, receipt-bearing ones through D260's hook. "Drop qualification (Recommended)": Graphshell's lane 3 commit removes the method and its test, and lane 4 removes the family with pandect's kernel copies. Against a generic qualification hook in pandect with incipit's implementation, about step 1b's size, and against keeping the one method on mere-kernel, which would break "no consumer holds a mere-kernel type" and block lane 4. Outcome: refines D260.

  Links: area The stack · draws on engine-split D260, engine-split D252 · plans engine-split P8 · summary Legacy qualification goes with the kernel; stored legacy sessions keep opening, and nothing upgrades one any more.

  *Overridden in its last clause 2026-12-03 by graphshell:long-runs D78 (Mark, "D70 wins; give the session up"): stored legacy sessions no longer open. Unqualified ones still do; receipt-bearing ones are refused by name.*

- **D270. Knot and Cleromancy take the constant_time_eq skip too (Mark, 2026-11-27):** Both mains already failed `cargo deny check bans` on constant_time_eq 0.4.2 beside 0.6.2 (held by castellan through totp-rs and by iroh-blobs 0.103.1 through murm's mere-transport), so their hooks refused every commit, and their flips could not land beside the other four roots. "Add the skip to both (Recommended)": the same stopgap skip as Mere, Graphshell, Turnstone and Distillery, its own commit in each ahead of the flip, retired with the patch-only forks (Graphshell mod projects D58, upstream ledger item 16). Against holding all six roots until D58's bumps land. Outcome: applies the bans ruling of step 2b.

  Links: area The stack · draws on engine-split D263 · plans engine-split P8 · summary Knot and Cleromancy carry the constant_time_eq 0.4.2 stopgap skip so their flips can land.

- **D271. Lane 3's smaller forks take the recommendations (Mark, 2026-11-27):** Under Mark's "i'll accept the recommendations unless there are significant forks". (1) Mere gains `decode_profiled_codicil_with`, which checks the selection against the snapshot's serialized ids; pandect's kernel-only `materialize_snapshot`, `profiled_codicil_graph` and `decode_profiled_codicil` reach Turnstone through per-root shim functions over their `_with` twins, not a turbofish at 29 call sites. (2) mere-view's `linked-data` row is renamed `mere`, because Cargo refuses one package under two names, and the workspace's `linked-data` row goes; graphshell-host's `pinned-shacl` feature takes the kernel. (3) D254's count was short: once `ProfiledProductCodicil` takes `G`, Graphshell's `transfer_staging` literal fails with E0283 too, so the alias commits come first in Graphshell and Turnstone, and Mere's push leaves them red until theirs, inside D263's back-to-back window. (4) athanor is typed on the kernel and Turnstone takes it, so the order is Mere, Graphshell, Distillery, Turnstone, Knot, Cleromancy. Outcome: applies D244, D254, D263.

  Links: area The stack · draws on engine-split D244, engine-split D254, engine-split D263 · plans engine-split P8 · summary Turnstone shims pandect's kernel-only helpers, mere-view's row is renamed mere, and roots land Mere, Graphshell, Distillery, Turnstone, Knot, Cleromancy.

- **D272. pandect's kernel-graph tests port onto the test Surface (Mark, 2026-11-27):** Lane 4 could not commit the graph-kernel deletion: pandect's and mere-facts' tests (336 on main) build kernel graphs, and the clippy hook builds every target. 122 have name-for-name copies in incipit-session, 36 need no graph, 11 already run on D245's dev-only `Surface` (748 lines in `pandect/tests/support`), and 18 test qualification, which D269 drops. That leaves 40 whose code is now Graphshell's and 109 of pandect's own core, sync and facts. "Port onto Surface (Recommended)": the `Surface` becomes Mere's shared test graph; lane 4b ports the 109 onto it (about 6k test lines), copies the 40 into incipit-graph and incipit-session, deletes the 18, and then the deletion lands. Against keeping the kernel as an unpublished dev-only crate (against D211, and two surface graphs drifting), deleting the 169 (pandect keeps about 47 of 321), and moving them into Graphshell (most use pandect internals). A dev-dependency on incipit-graph is ruled out by the cycle-breaks plan. Outcome: applies D211 and D245.

  Links: area The stack · draws on engine-split D211, engine-split D245, engine-split D269 · plans engine-split P8 · summary pandect's tests that used the kernel as their graph move onto the dev-only Surface, so no kernel survives even as a test crate.

- **D273. Lane 4's smaller forks take the recommendations (Mark, 2026-11-27):** Under Mark's "i'll accept the recommendations unless there are significant forks". (1) pandect gains a generic `MereSessions::pick`, the half of a component fork that never reads the graph; the kernel's `fork_component` called it, so what it writes is unchanged, and incipit-session's `fork_component` is built on it, with `offer_for` copied into incipit-session. (2) The frozen kernel-written stores in incipit-session's tests are every key and value as postcard behind a version header, not muniment's directory store, which refuses codicil `blob:` keys; re-save comparisons take the kernel's `timestamp_secs` and skip the digest and content address over it, because a re-save dates its snapshot by the wall clock. (3) The engine takes the legacy content origins, `merge_resource_properties` and `wall_clock_now` unchanged (`model::legacy`, `resource_rules`, `clock`), because `placement.json` and `legacy-translation.json` store and hash them; pandect keeps no local copies. (4) No drift needed porting: the 24 differing files' 41 hunks are all incipit-graph's own, and the kernel's `predicate_declarations.rs` half lives on in incipit-graph, so D213 loses nothing. Outcome: applies D213, D256, D269.

  Links: area The stack · draws on engine-split D213, engine-split D256, engine-split D269 · plans engine-split P8 · summary pandect picks a component part over any graph, the engine holds the stored legacy shapes, and kernel-written stores are frozen as postcard fixtures.

  *Overridden in part 2026-12-03 by graphshell:long-runs D78 (Mark, "Shapes current files still store or hash stay"): of (3), `LegacyContentContext` went with the receipt reader; `LegacyResourceOriginResolution` stays because `placement.json` still writes its empty list, and the content origins stay because pandect's merge rules merge them. The engine's old edge readers (long-runs C-M3) went later under long-runs D82, D85 and D86: a pre-L7 text predicate, a family sidecar or an assertion with no asserter is refused by name, and `PersistedEdge` keeps its four sidecar slots only to refuse them.*

- **D274. Lane 4b's smaller forks take the recommendations (Mark, 2026-11-27):** Under Mark's "i'll accept the recommendations unless there are significant forks". (1) The shared Surface is a new unpublished crate, `mere-test-surface` at `crates/graph/test-surface` (`publish = false`, dev-dependency only), because mere-facts depends only on `mere` and the crate, depending on no pandect, serves pandect's lib tests without duplicating its types; pandect's publication and codicil hooks and the sync fold stay in `pandect/tests/support`. (2) Four tests move to Graphshell, not onto the Surface, because what they test is Graphshell's now: `transact_live_refuses_a_change_whole`, `the_replay_check_compares_equal_across_a_second_tick`, `p1_sync_legacy_retraction_keeps_exact_claims_in_both_stores` (a unit test in incipit-session's `src`, so `retract_legacy` stays private) and `a_product_codicil_written_before_the_change_re_encodes_unchanged` (its fixture holds a kernel snapshot). (3) The Surface grows only as far as the ported tests need: a projected quad per surface, statement handles across resource pairs and surface facets, D251's attribution carry, pending links as held state, copied-from derivations, recorded surface facets, a retired edit with no live form, snapshot record checks, and a statement API for every relation family. (4) Kernel-specific halves of ported tests are dropped by name in the test map, the generic halves kept; with no receipt constructor after D269, the receipt collision check has no Mere test, and incipit-session's frozen receipts cover receipt reading. (5) The lane's `prettyplease@0.2.37` skip in Graphshell's `deny.toml` is not taken: bindgen 0.73.2 accepts prettyplease 0.3, so a fresh resolve holds one version and bans pass on main's `deny.toml`; the duplicate was a stale resolve (D137). Outcome: applies D137, D269, D272.

  Links: area The stack · draws on engine-split D137, engine-split D269, engine-split D272 · plans engine-split P8 · summary The shared test graph is the unpublished mere-test-surface crate, four tests follow their code to Graphshell, and the stale prettyplease skip is dropped.

- **D275. One quad index records asserted and derived membership (Mark, 2026-11-29):**
  “Use one index with asserted and derived markers.” The [F-M4 receipt](../../../support/receipts/p6-derived-storage-20261129.md)
  records the Cargo-built 100k-node benchmark and its withdrawal and duplicate controls. The
  one-index arm had lower two-hop and full-scan medians at both derivation densities on the loaded
  host. The full-scan advantage repeated on the second optimized build. A quad can have both
  markers and appears once in the combined read. Withdrawing its last rule support clears its
  derived membership. The asserted marker controls asserted-only reads and exports. Derived facts
  keep their local, rebuildable status under lessons D25. The production implementation still has
  to carry these semantics through the indexed views and data export. Outcome: resolves D143 F-M4
  and extends quad-index D5.

  Links: area The stack · draws on engine-split D143, quad-index D5, quad-index D6, linked-data-platform-lessons D25 · plans engine-split P6 · summary One quad index carries independent asserted and derived markers, and the combined read yields each quad once.

- **D276. A journal pin replays its original rule time and generated identifiers (Mark, 2026-12-01):**
  “Replay the original time and generated IDs for that pin.” Pandect retains the clock and generation
  seed for the first successful evaluation that needs them at a given session, cursor and journal
  digest. A reopened pin uses the same inputs. Different generator calls within one solution still
  produce distinct UUIDs. A one-off evaluation takes a fresh context. The derived facts stay local
  and rebuildable under D275.

  Links: area The stack · draws on engine-split D143, engine-split D275, linked-data-platform-lessons D25 · plans engine-split P6 · summary A reopened journal pin reuses its original clock and generated identifiers for rule evaluation.

- **D277. Our own rule evaluator stays, and must do as well as the library (Mark, 2026-12-22):**
  Lessons D29 picked differential-dataflow; the evaluator that landed on 2026-12-01 is a
  fixed-point loop of our own, which passes the 75 W3C evaluation cases and starts over after each
  edit. On whether P6 can close on it: "I'm okay with closing P6 on ours". On the library: "We can
  keep it if we can do as well or better than the library by just implementing some of the obvious
  and clear methodologies that they blaze that trail", since adapting the library "would be a
  vendored fork". The bar is the library on the same data, rules and machine: edit time, full run
  and memory. That work has its own plan and does not hold P6. Outcome: replaces the choice of
  library in lessons D29.

  Links: area The stack · draws on engine-split D143, engine-split D275 · amends linked-data-platform-lessons D29 · plans engine-split P6 · summary The engine keeps its own rule evaluator, held to differential-dataflow's edit time, full run and memory; P6 closes on it.

## Open questions

- **Closed 2026-11-09 (Mark: "Close all five").** F7 is closed by D19: tinct is in the
  contract root, and merging it into tabard would reverse that. F9 is closed by D12: both crates
  are in Eidetic and both names stay. F18 is closed by D14: the lens registry is deleted, the
  physics presets go with the canvas, and the pack sense stays with the declared-lens plan. F19
  is closed by D26: diagnostics is a host library, and engine stages return typed results as
  data. F20 is closed by D14: scheme routing stays with `mere-fetch`. Also settled this day: F2
  (D42), F8 and F13 (D39), F16 (D40), F21 (D43), F22 (D45), F23 (D47), F24 (D44), P1 F3 (D34),
  P2's forks (D48, D49) and the Eidetic F4 (D50).

- **P0 forks F1 to F25** are listed with their evidence in the receipt file's audit section.
  The four that change assigned moves are ruled: F1 by D13 (folded into P3), F4 by D27, F5 by D28,
  F17 by D14 and D26; the rest follow in later rounds. F2 is the
  engine's own: `linked-data/src/statements.rs` makes the engine depend on `inker`, which a
  2026-07-10 ruling placed there so Inker stayed kernel-free; under the split it belongs with
  Inker's emitted statements or the host's intake adapter.
- **P2 forks (Seiche lane).** `state-witness` (settled by D12; Seiche takes it from eidetic.git): seiche's dev-edge back into Mere is a
  mere/seiche cycle under cycle-breaks D6, and Isocosm consumes it directly; Seiche takes it
  from `mere.git`, or it and `mere-framing` move to Seiche, or the replay examples move to
  the host as consumer tests. `nisus` into `conatus` behind a voxel feature would free the
  name, but Mesocosm takes nisus separately to stay free of a physics backend.
  `graph-kernel`'s numen edge: field truth stays with the engine half (Mere names Seiche) or
  goes with the workspace half to Graphshell.
- **P1 forks (Inker lane; evidence in its P1 block and the receipt file).** F1 reader styles:
  the lanes own their own `ReadingPreferences` and `ReadingAnchor` and each host converts
  Tabard's at the edge (recommended), or the types move to the lanes with Tabard re-exporting,
  or they go to `inker`. F2 `knot-editor-host`: `KnotEditor` wraps Cambium's `TextInput` and
  three consumers import it; home is Knot's `knot-document` (recommended), `cambium` behind a
  feature, a host crate, or a buffer trait; the lexers go to Illume either way. F3 Fleece's
  `structured-data` feature turns JSON-LD blocks into graph contributions with no consumer:
  to the engine (recommended), the host, or retired; Inker cannot depend on `mere-rdf` until
  P5 without a cycle. F4 `script-rhai`'s `command` module builds `hest` invocations: to the host
  (recommended), or `hest` ruled a contract leaf Inker may name. F5 (settled: Inker carries its own) `document-canvas`'s text
  test reads Cambium's bundled Roboto font with no licence file: Inker carries its own with a
  licence, or the family gets one home for test assets. Also: the repository's pre-commit
  clippy fails on main before any P1 change (Knot's locked `knot-composition` still uses
  `scenomise::backdrops`, moved out by cycle-breaks D17): commit with the hook skipped, or
  repin Knot first.
- **Eidetic squish (read-only audit, 2026-11-07, in the receipt file).** Candidates by names
  freed per line: `mere-proofs` into `muniment` (161 lines; gemot's proofs-only manifests need
  a feature); `hagiograph` with `impresa` (both zero-dependency isocosm organs); `eidetic-search`
  into `eidetic` behind a feature; `servitor` into `chartulary`. Fork F4 there is the one that
  matters for the engine: about 7,700 lines of `eidetic-core` (57%) are Mere-product code
  (`browsing`, `import`, `models`, `records`, `content_store`, `deleted`, `clip_profile`,
  `image_content`) that stay, move to a Mere-side owner, or split at the adapter leaving a
  lean `eidetic` of schema, codicil, typed, seal, retention and pack. C5's domain interface is
  a `domain` module in `stickleback` (policy and authority hooks exist; grammar and fold traits
  do not); D10's pack header splits out of `PackManifest` in `eidetic::pack`. No new crate
  either way.
- **D12 and D19 consumers.** Mere's side is done (Progress, 2026-11-07): the three crates are
  deleted, `pictograph` and `seiche` take `state-witness` from eidetic.git, the root `framing`
  row is gone, `tinct` and `tincture` come from graphshell.git and the `tinct` patch row is
  dropped. Outside Mere, done by 2026-11-08: Isocosm (`753d9702`) repinned `state-witness` to
  eidetic.git at `shared/isometer/crates/isometer-core/Cargo.toml:21` and
  `shared/cosmograph/Cargo.toml:31`; the five tinct consumers repointed their own `tinct` row to
  graphshell.git in the relock that moved their mere.git past this change (Cleromancy `e79576b`,
  Isocosm `753d9702`, Knot `189487c1`, Woodshed `648ae565` across its root, redshank and hocket
  rows; mer3ly `47599d6` had no row and only relocked). Still open: Turnstone's `tinct` redirect,
  which leaves now that Woodshed has repinned (in flight). Seiche's replay example takes the witness from eidetic.git
  (Seiche `a6b8641`), and with Mere's copies deleted (P2's cut) the mere/seiche cycle is gone. Audit fork F9 (merge framing into the witness)
  would be clean in code but not in metadata: framing publishes at 0.0.2 as the data-formats
  rule's universal header, the witness does not publish; both names stay.
- **P1 forks F4 and F6: settled by D19.** `tinct` is in the Graphshell contract root and Mere
  takes it from there; the lanes may take it now.
- **P1 fork F6, the smolweb palette (new, 2026-11-07, now settled by D19; kept for the record).** `SmolwebTheme::Site` derives each site's
  palette through Tinct at construction and on every colour-mode change, and `ModeProfile` is
  Tinct's type in the lanes' public API (Turnstone names it 12 times). Options: the lanes own
  the theme, the palette and a two-flag colour mode and the host supplies the per-site palette
  through a resolver carried by `Site` (recommended, the shape of D16); rule Tinct, a
  serde-only colour library, a leaf Inker may name and move the palette over it; or move Tinct
  to Inker.
- **Host follow-ups under D16 and D17 (recorded by the P1 lane, with file paths in its P1
  block).** Turnstone converts at 13 boundary calls in `content_pool.rs`,
  `shell_effect_control_content.rs` and `reader_observe.rs` and keeps persisting Tabard's
  anchor; the Graphshell port converts at 5 sites in `retained_content.rs`. Done on
  2026-11-07: Knot's `knot-document` holds `KnotEditor` in `retained` (Knot `a58ba28`) and
  the port imports it from there. Open: Turnstone's `src/knot_authoring.rs` and its
  `knot-editor-host` row; with that, `knot-editor-host` has no consumer and retires from
  Inker. `tabard-workshop` was converted by the lane already.
- **After P1's cut (2026-11-07).** Knot at `2c703c4` named `script-rhai`, `illume`, `inker`,
  `knot-editor-host` and `nematic` from `mere.git`; Knot `a58ba28` takes them from
  `inker.git`, and Mere's five redirect rows left with its relock (Progress, 2026-11-07).
  Knot still names `seiche` through `mere.git` (its `Cargo.toml` 79), so the two Seiche
  redirects stay. Turnstone repins its own Inker rows to `inker.git`. Inker
  names `cambium` (and through it the Cambium family) and `mere-rdf` from `mere.git`, which
  every consumer must redirect to one source; the host's half of F2 ends that edge. Active
  Mere documents still carry 28 code-font paths into the moved crates in 16 documents (the
  doc audit's `missing_known_root_paths`, 428 before the cut and 434 after); Markdown links
  were repointed, these were not. `graft-engine` and `weld-engine` have no Mere consumer,
  so they left the lock with `welding` 0.15.0; their two workspace rows stay for the
  hosts that inherit them. `.cargo/config.toml.example` lines 71 and 72 still describe
  `knot-editor-host` as a workspace member.
- **After P2's cut (2026-11-07).** Rows that name the spatial crates through `mere.git` and
  repoint to `git = "https://github.com/merely-made/seiche.git", branch = "main"`, checked
  against each repository's current tree: Isocosm `eponym/Cargo.toml` 54 (`conatus`), 55
  (`modulus`), 57 (`tenant`); `mesocosm/Cargo.toml` 29 (`tenant`), 37 (`nisus`), 46
  (`conatus`); `shared/isometer/crates/isometer-lens/Cargo.toml` 26 (`modulus`), 44
  (`conatus`); `mesocosm/crates/probes/parry-ground/Cargo.toml` 17 (`conatus`); and, to
  eidetic.git under D12, `state-witness` at `shared/isometer/crates/isometer-core/Cargo.toml` 21
  and `shared/cosmograph/Cargo.toml` 31. Cleromancy `Cargo.toml` 74 and `core/Cargo.toml` 40
  (`seiche`, serde, no defaults); Knot `Cargo.toml` 79 (`seiche` 0.0.6, serde, no defaults);
  Murm `apps/signalman-desktop/Cargo.toml` 67 (`seiche`); mer3ly
  `crates/repo-graph/Cargo.toml` 27 (`seiche`, now `branch = "main"`, no longer the
  `www.github.com` rev pin P2's block records). Isocosm's `.cargo/tabletop-local.toml` 62 and 63
  overlay `numen` and `seiche` onto Mere's deleted paths. Done 2026-11-08: Cleromancy (`e79576b`),
  Knot (`189487c1`), Murm (`df3e293`) and mer3ly (`47599d6`) repinned these rows, and Mere's
  `numen` redirect left, then its `seiche` row once Mere relocked Cleromancy to `d9fc819` the
  same day; nothing is pending here.
  Active Mere documents still carry 21 code-font lines into `crates/conatus/` in 10 documents;
  the one Markdown link was repointed.
- **Knot repin (D15) on the branch.** Four of nine tests in `knot-editor`'s
  `composition_retention` fail on Windows with `CheckpointStorage("legacy checkpoint storage
  replacement is supported only on Unix")`, from the `#[cfg(not(unix))]` arm in
  `checkpoint_migration.rs:328-331` added in `16a4b48` on 2026-10-22; pre-existing by code
  evidence, not rerun on the old lock. Settle on a Unix machine or with the old lock.
- **wgpu-* squish (read-only audit, 2026-11-07, in the receipt file).** The library crates are one
  intention each; the squish is demos and a rename: finish the `grafting-servo` rename (the
  directory and lib name still say `servo-wgpu-interop-adapter`; Turnstone's `shell/servo.rs`
  names the lib); fold wgpu-scry's `demo-linux6`, `demo-wpe` and `demo-scrying-winit` into
  `demo-linux` as bins with `required-features` (frees three names); fold the three
  `demo-weld-*` crates (two names; the Windows cdylib complicates it); dedupe three
  byte-identical `keyutils.rs` files into `demo-support` (662 lines, no name). Forks there:
  `scrying::native_frame` and `welding::native_frame` each re-declare grafting's
  `InteropBackend`, `NativeFrame` and sync types (about 3.5k duplicated lines, differing
  `DmaBufPlane` shapes), and scrying and welding share `NavigationEvent`, `Cookie`,
  `CursorShape`, `DragInput` and `KeyEvent`: shared vocabulary, not a repository merge (D7).
- **Misfin's home (C).** Settled by D33: it stays in the errand repository, which D32 keeps.
- **Pandect's traced parts (P4).** Owners for settings, view sidecars, worker declarations and
  the furnace paths, found in P0.
- **The derived layer's engine (P6).** Lessons D29 gates differential-dataflow on a wasm
  probe; if it fails, the fixpoint loop over `spareval` is the fallback.
- **Which Oxigraph pieces, if any, need a fork** for SPARQL 1.2 or the dataset trait (P5).
- **The frame-cost budget** the P5 measurement is judged against; the dynamics grammar's
  settle and frame figures are the nearest existing numbers.
- **Doctrine wording.** Stack 3 is reworded minimally under D1; Surfaces 1 to 4 name
  "a product" and "a host" and need no change. The stance doc rewrite waits for P5.
- **Resolved 2026-12-01. Turnstone scores the JSON-LD HTML manifest (P6).** Turnstone supplies
  Genet's parsed document and Fleece's embedded scripts. The strict HTML processor and the
  kept-page evidence reader share this extraction. Kept pages retain each source block's order
  and diagnostics. [Manifest results](../testing/2026-11-09_conformance_ledger.md#rows)
- **The finding-to-evidence read (shared milestone, 2026-11-19).** Whether a validation result's
  focus node and path resolve to assertions and evidence rows through the link-cloud resource read as
  it stands, or need a read of their own. No plan carried this before the milestone was written.

## Findings

- 2026-11-07: Mere holds 62 non-probe crates in 20 families and 10 ports (`Cargo.toml`,
  `crates/*/`, `ports/`); `crates/crawl` and `crates/import` are empty. `Code/crates` holds 16
  forks, none of which belong in the engine; `wpt` is the model for vendoring the W3C suites.
- 2026-11-07: cycle-breaks D8 and D9 (2026-11-06) had made the revived Graphshell repository
  the protocol-only bottom layer; both independent layouts of the same day put the host there.
  Put to Mark; D2 resolves it.
- 2026-11-07: `pandect` carries three jobs (reservoir, graph-domain lifecycle, sessions and
  sidecars); `mere-fetch` carries persona cookies, a Pandect dependency and Inker engine-flip
  state (`crates/system/fetch/Cargo.toml`); the `mere` facade mixes navigation, trail and
  roster with visual and workbench APIs (`crates/mere/src/lib.rs`); `mere-registry` holds
  eight registries of different owners. These are P0's named seams.
- 2026-11-07: `seiche` is kernel-free by its own description; `pictograph` and
  `mere-cartography` depend on the workspace kernel; Isocosm's Eponym and Mesocosm consume
  `conatus` without the graph. This is D5's evidence.
- 2026-11-07: host-side crates measured (lines of Rust under `src`, in-tree dependents across
  Mere, Turnstone, Knot, Woodshed, Cleromancy and Isocosm manifests; counts include a stale
  `.claude/worktrees` checkout and are upper bounds): `mere-kernel` 51.2k/9, `pandect` 27.1k/19,
  `mere-registry` 11.4k/3, `mere` facade 6.9k/18, `mere-forme` 6.7k/2, `mandrake` 6.2k/21,
  `mere-view` 6.1k/10, `mere-cartography` 5.4k/3, `platen` 4.8k/9, `mere-overmap` 4.1k/12,
  `sprigging` 3.0k/33, `mere-chrome` 2.7k/3, `ux-events` 2.1k/2, `uxtree` 1.6k/10,
  `settings-wit` 1.4k/4, `mere-curation` 0.6k/7, `incipit` 0.3k/5, `backstep` 0.3k/19,
  `persona-picker` 0.3k/5. Reading for P0: the projection pipeline has four names for one
  flow (curation, forme, cartography, platen); forme's arrangement authority and curation's
  subgraph specs are workspace truth, which is incipit's job, and cartography's contracts have
  one implementer, pictograph. Platen and uxtree are single-job and stay whole.
- 2026-11-07, P0 audit (receipt file, spot-checked): `pandect` is about 6% reservoir service,
  61% revision lifecycle (3.2k of it tests) and 32% sessions, sidecars, settings and furnace;
  replication is not in it but in the resident's `personal_sync`. `pandect` depends on
  `tabard`. `mere-fetch` has no RDF resolution policy today, only a caller-supplied accept
  argument, so the engine's loader trait is new work with `crawler.rs` as its first
  implementer. `ux-events`, `document-host` and `gazette-ledger` have no dependents. The
  `https-blobs` and `iroh-blobs` features are never enabled. `mere-comms` is already out of
  the tree, pinned from murm.git (cycle-breaks D4 landed). `crates/crawl` and `crates/import`
  are referenced by nothing live. `quint-shaders` no longer exists (folded into
  `conatus::resident` on 2026-08-31); the spatial set is six crates.
- 2026-11-07: of the names P0 would free, `mere-cartography` has no bare form to reclaim:
  `cartography` on crates.io is a stranger's map library (0.12.0, 7.4k downloads). A proposed
  rename of Eidetic's `chartulary` to it was dropped on that finding (Mark: "Oh, meh then.").
  `stemma`, named with chartulary and scholia as the substrate's three, is also a stranger's.
- 2026-11-07: the 2026-06-18 benchmark measured a `Vec<Quad>` proxy at about 11x memory, 19x
  load and 18x mutation against petgraph truth with an identical hot path, because both used
  the same runtime index. The measurement, not the arena, carries forward.
- 2026-11-09, P3 slice 1 (branch `es/p3-slice1` in Mere, Graphshell, Eidetic, Turnstone, Knot and
  Isocosm; D35 to D40; receipts in the receipt file): the slice closes. Nothing staying in Mere names
  what left, and the Mere lock only loses packages: 125 removed, none added, no version moved.
  `pelt-core` did not close, because `ports/graphshell` names it (optional, `retained-content`), so it
  stays. The five host crates (34,127 lines) run 296 tests in Graphshell's `host/`, the same count
  and results as in Mere at `e9e9b0aec`, including one failure that already fails there:
  `tabard-workshop`'s `release_accessibility_focus_click_and_numeric_value_keep_separate_authority`.
  Three of the crates read fixtures owned by crates that stay in Mere: Pelt's `examples/`, a Cambium
  example font and a Scenomise map. They were copied with history to the same subpaths under `host/`,
  so no test changed. Under D35 the checker drops `murm/apps/signalman-desktop`'s D17 isolation as
  stale, because that root is now its own node. Counting path rows as well would surface Murm's root
  and `native/` workspaces naming each other by path, so the checker counts git rows only.
- 2026-11-09: D56 landed. `mere-alembic` (3 source files, 682 lines plus lib.rs, README) is folded into `mere-athanor` as `athanor::alembic::{workshop, workshop_surface, workshop_native}`; the crate, its workspace row and its patch row are gone and the name is free. Athanor's existing `workshop` feature now also carries Alembic's records (every consumer already enabled it through `workshop-destination`); `workshop-surface` and `workshop-native` are new athanor features with Alembic's deps. Tests 45 before (41 athanor, 4 alembic), 45 after. The relock removed only `mere-alembic`. D54 is held: `QueryViewSpec::members` calls `mere::subgraph::try_derive_members`, which evaluates SPARQL through `linked-data/query`, so query_view does use SPARQL and cannot leave `mere` behind without `subgraph`'s derivation (fork with Mark).
- 2026-11-09, P4 stage 1 (D3, D9; F1 "Generic over author"): `catchment` exists in `crates/system/catchment` with `pandect::reservoir` (split into `catalog`, `paths`, `store`), `retained_text` (its sealing backend split out as `sealed`) and `shared_root`, 1,099 lines of source and 529 of tests. Pandect depends on catchment and re-exports every old name; `ReservoirStore<B>` and `MereApplicationAccess` are aliases that fix the access author to the journal's `Author`, so stored bytes and every consumer are unchanged. `cargo tree -p catchment` holds no Mere graph or host crate; Eidetic's `chartulary` and `petgraph` arrive through `eidetic` and `sporran`. `catchment/tests/non_graph_domain.rs` opens a `music` mere and a Knot-style operation store through the reservoir. Replication stays in the resident's `personal_sync`. `slot_guard` stays in pandect (F6, open). D47's store half is already `eidetic::image_content`; pandect's `image_store` is the `ImageRef` adapter and the legacy migration.
- 2026-11-09, P4 D60 ids (F4, Mark: "catchment"): `GraphId` and `SessionId` moved from `incipit` to `catchment::ids` with their three tests; incipit re-exports them and so now depends on catchment, so its default feature carries catchment's store dependencies rather than serde and uuid alone. Pandect names the ids from catchment in seven files. Its remaining incipit edge is curation folds only, both through `ViewIntent` and so waiting on F3: `live_view.rs` (`FOLD_RECORD_VERSION` in `LiveViewRecord::validate`, `FoldId` and `FoldRecord` in a test) and `view_intent_store.rs` (`FoldRecord`, and `FoldId`, `FoldStandIn` and `FOLD_RECORD_VERSION` in tests).
- 2026-11-09, D75 gated (Mark: "Gate catchment"): the ids move had made incipit's default resolve 168 packages through catchment. catchment's default is now the ids alone (serde, uuid with v4); the reservoir service and its dependencies (eidetic, muniment, personae, sporran, dirs, async-trait, serde_json, uuid v5) sit behind `store`, which pandect enables. `cargo tree -p incipit -e normal` is 12 packages, the 11 it had before the move plus catchment. incipit packages with catchment's versioned row, but cannot publish until catchment does; catchment cannot publish while the workspace eidetic row enables `product`, which crates.io's eidetic 0.0.3 lacks.
- 2026-11-09, D84: `slot_guard` (170 lines, three tests) moved from pandect to catchment behind `store`; pandect re-exports the module so the four Graphshell port files are unchanged.
- 2026-11-09, P4 D43/D77: `GraphSessionManifest`'s `active_workers`, `engine_profile` and `policy` are one opaque `#[serde(default)] extension` map that pandect round-trips without reading (`extension_get`/`extension_set`). A hand-written `Deserialize` folds the three legacy top-level keys into it under the same names and drops their old defaults (`LEGACY_HOST_KEYS`), so pre-split files read and are written back without top-level host keys. `WorkerKind`, `SessionPolicy` and the session service runner are `mere_resident::session_workers` (keys `active_workers`, `policy`); `engine_profile_store` and `EngineProfileBinding` are `fetch::engine_profile` behind a default `engine-profiles` feature (key `engine_profile`). Pandect keeps `PERSONAS_DIR` and `SESSIONS_DIR` at its root. No consumer outside Mere named any of the moved items.
- 2026-11-09: D54 landed with its fork ruled (Mark: "Move subgraph now"). The premise "uses none" of SPARQL was wrong: `QueryViewSpec::members` calls `subgraph::try_derive_members`, which evaluates SPARQL. `mere::subgraph` (1,783 lines counting its classifier, saved and test files, not the 556 the ruling quoted for `subgraph.rs` alone) and `query_view` (1,619) moved into `mere-view` as `subgraph` (feature `subgraph`, which turns on incipit `arrangement` so the default cone stays free of taffy and petgraph) and `query` (feature `query`, which implies `subgraph` and carries `linked-data/query`; `query-editor` implies it). `mere-view` drops `mere`; the `mere` crate's `query` feature is gone. No consumer outside mere-view and the Graphshell port named either module (Turnstone, Cleromancy, Knot, Woodshed grepped), so no re-export is left in `mere`. The port's `query-views` feature now names `mere-view/query`. Not part of this change: `mere-view`'s `presentation_editor_host` test does not compile under `--all-features` (missing `read_only`), as on origin/main.
- 2026-11-09, P4 D79 (landed before D78, which waited on F7): `ApplicationSettings.theme` is `Option<pandect::StoredTheme>` (id, mode key, `FontStacks` in written order), serialized with the bytes `tabard::ThemeChoice` wrote; two fixtures generated by the pre-D79 store (`pandect/tests/fixtures/application_settings_theme_*.json`, pinned `eol=lf`) round-trip byte for byte. `settings_store`'s legacy migration keeps the mode key as written. pandect no longer depends on tabard. Turnstone converts at its edge.
- 2026-11-09, P4 D44/D78/D86: the session's view log carries `pandect::ViewState { schema, value }`, opaque to pandect, still written in the journal's batch and through `set_view_now`; entries written before the split are a bare object and read as `mere.view-intent/v1`, which is incipit's `VIEW_INTENT_SCHEMA`. `ViewIntent` and its sidecar (`view_intent_store`, 602 lines, its line-ceiling exception retired) are `incipit::view` behind a `view` feature (sceno, hest, serde_json, muniment; kernel as a dev-dependency for the relation-tag test). `live_view` is `graphshell_host::live_view` behind `live-view`. Consumers repointed: mere-overmap, graphshell-mere, the graphshell port's MereHost (which encodes and decodes at its edge), the resident; Cleromancy and Turnstone follow. `cargo tree -p pandect -e normal` names no incipit, tabard or sceno; `hest` remains only through `mere-kernel`'s own edge.
- 2026-11-09, P4 D45/D47 prepared, not moved: `pandect/src/retention/` holds the Eidetic-bound half and names no kernel or pandect type (`mod.rs` 29 lines, `levels.rs` 279: `MemoryRecord`, `MemoryLevel`, `EvictionPolicy`, `evictable_short_term`, `census`; `forgetting.rs` 94: `ForgetProposal`, `apply_forgetting`; `retirement.rs` 134: `RetirementProposal`, `propose_retirement`, `apply_retirement`). `memory_levels` (294) is now the graph adapter that reads nodes into `MemoryRecord`s, and the furnace keeps `propose_forgetting`, image GC and consolidation, re-exporting the moved names. D47's store half already lives in Eidetic as `eidetic::image_content` (save, load, delete, list by digest); pandect's `image_store` is the `ImageRef` adapter, the orphan check is the furnace's, and `migrate_legacy_images` waits for the legacy snapshot adapter. Moving `retention/` into Eidetic is the Eidetic lane's.
- 2026-11-09, P4 D45/D87 moved: `pandect/src/retention/` is `eidetic::memory::{levels, forgetting, retirement}` (Eidetic 8e903bf, `memory` feature = `content_store` + `deleted`, part of `product`, README row added); `eidetic::retention` is untouched. The 8 moved tests run in Eidetic by default and with `--no-default-features --features memory`. pandect keeps `pub use eidetic::memory as retention`, so `pandect::retention::*` is unchanged, and `memory_levels` and `furnace` re-export from Eidetic. Mere's eidetic row already carries `product`. D47's remaining half (`migrate_legacy_images`) still waits for the legacy snapshot adapter.

## Progress

- 2026-11-07: plan opened; D1 to D5 recorded; nothing moved.
- 2026-11-07: D6 (seiche) and D7 (consolidations) recorded; phase C added.
- 2026-11-07: D8 (incipit) and D9 (catchment) recorded.
- 2026-11-07: D10 (squish, free names first) recorded; P0's default disposition is merge.
- 2026-11-07: Mark approved the plan, parallel lanes and non-Fable subagents. Opened: P1 (Inker)
  and P2 (Seiche) as worktree lanes on Opus, each stopping before any repository is created;
  P0's crate lines for the remaining crates as a read-only audit on Sonnet. Three tasks, the cap.
- 2026-11-07: P1 lane (worktree): P0 lines for the twelve Inker crates; Fleece's `crawl-graph`
  intake cut (generic session in Fleece, single-hop lowering to `mere-fetch`'s `fleece-crawl`);
  script-rhai's Scenograph test moved to `scenograph`; standalone Inker workspace checks and
  tests green with four fork-held edges (F1 to F4) and one file edge (F5); Mere, Knot and
  Turnstone check green. Reader styles (F1) and the `knot-editor-host` split (F2) wait on
  Mark. Nothing moved.
- 2026-11-07: P0 audit landed in the receipt file; its confirmations, corrections and forks are
  in P0 and Open. Eidetic's squish audit opened in the freed slot. P2's lane reported green
  (branch `worktree-agent-a3b1be946717468ea`, commit `07b40d612`); its plan lines are merged
  here and its forks are in Open.
- 2026-11-07: P1 lane reported: Fleece's `crawl-graph` cut to a generic `CrawlSession` with the
  HTTP lowering in `mere-fetch` behind `fleece-crawl`; `script-rhai`'s scenograph test moved
  to scenograph as a consumer test; the 12 Inker crates check and test standalone (761 pass,
  one 100 ms deadline test flaky under a concurrent build); Knot and Turnstone check against
  the post-move shape. Steps 3 and 4 came back as forks F1 and F2. Staged on
  `worktree-agent-a61f20e98db5486a2`, uncommitted behind the failing clippy hook. Turnstone's
  `--workspace` check pulled the CEF distribution into that worktree's `target/`, an
  unintended download to delete with the worktree.
- 2026-11-07: Eidetic squish audit landed in the receipt file; D11 to D14 recorded.
- 2026-11-07: the whole dirty tree committed on main as `0adc6b1dc` (D11); hooks passed, clippy
  skipped with no Rust staged. The two lanes' `target/` directories (4.1 GB and the CEF
  download) and the throwaway Turnstone and Knot check copies deleted; `seiche-ws` and
  `inker-p1-standalone` kept for the repository population. D15 to D18 recorded;
  the `gh repo create` calls for inker and seiche were refused by the harness and wait on Mark. Next lanes: Knot repin (D15),
  state-witness and mere-framing to Eidetic (D12), P1's F1 cut on its branch.
- 2026-11-07: D12 lane landed in Eidetic: branch `receive/state-witness-framing` at `58cfafe` in
  `Code/worktrees/eidetic-witness-framing`, copied from Mere `0adc6b1dc` with all 11 file hashes
  matching, manifests byte-identical, 18 lock lines added, check and clippy green, 37 tests
  pass; not merged, not pushed. Consumer steps are in Open. The wgpu-* squish audit opened in
  the freed slot.
- 2026-11-07: Mark created `merely-made/inker` and `merely-made/seiche`, empty, from the M4.
- 2026-11-07: the Eidetic lane had branched from a local main 64 commits behind origin; the push
  was refused. The branch was rebased onto origin/main (`71188bb`), the lock regenerated on
  origin's with the same 18 added lines, and the gates rerun before the push.
- 2026-11-07: Knot repin lane (D15) done on `repin/backdrops` at `2c703c4` in
  `Code/worktrees/knot-editor-repin-backdrops`, branched from origin's main (local main was 11
  behind): `sceno-backdrops` taken from graphshell.git per cycle-breaks D8, D9 and D17; five
  source files, four manifests, mere.git moved to `3b354929` and graphshell.git to `40e8c8df`
  in the lock, other families held at their old revisions; check, clippy and the composition,
  readings and desktop tests green; the Windows `composition_retention` failures are in Open.
  Not pushed. Mere relocks with `cargo update -p knot-editor` once it is on Knot's main
  (`support/family-promotion/source-Cargo.lock` holds six more lines if it follows).
- 2026-11-07: P1 lane under D16 and D17: `mere-lanes` owns `ReadingPreferences`, `ReadingAnchor`
  and reader styles (`reading_style.rs`, no serde; hosts persist and convert);
  `MarkdownLexer` and `full_pack` moved to `illume` behind a `markdown` feature with their
  tests; `knot-editor-host` re-exports them and says it is retiring; `tabard-workshop`
  converted. Standalone Inker: check green, 765 tests pass, 0 fail. Remaining edges:
  `knot-editor-host -> cambium` (until Knot takes the editor), `mere-lanes -> tabard` (F6,
  palette only), `mere-fleece -> mere-rdf` optional (F3), `script-rhai -> hest` (F4), the
  Roboto font (F5). 32 entries staged on `worktree-agent-a61f20e98db5486a2`, uncommitted
  until D15 lands and Mere relocks. The wgpu-* audit landed in the receipt file.
- 2026-11-07: Eidetic main pushed at `71188bb` (D12 landed); Knot main pushed at `2c703c4` (D15
  landed, fast-forward from origin's main); Mere main merged with origin's four viewer commits
  (no Rust on this side, nothing to gate) and pushed at `9e790a152`, so the plan is upstream.
  Mere's relock to Knot started. D19 and D20 recorded; a lane opened to move `tinct` into
  the Graphshell contract root.
- 2026-11-07: tinct lane landed: `merely-made/graphshell` cloned to `Code/repos/graphshell`;
  branch `receive/tinct` at `d80316db` in `Code/worktrees/graphshell-tinct`, an exact copy from
  Mere `9e790a152` (five of six blobs identical, the manifest inheriting workspace serde and
  repository), one lock entry added, workspace check and 308 tests green, README's History
  table updated; not pushed. Consumer row once on main: `tinct = { git =
  "https://github.com/merely-made/graphshell.git", branch = "main" }` (`tincture = { package =
  "tinct", ... }` for registry and pictograph). Mere then drops the member, the patch row and
  repoints two workspace rows; five outside repositories repoint their own row.
- 2026-11-07: Mere's relock to Knot `2c703c43`: `cargo update -p knot-editor` kept refreshing
  every other `branch = "main"` family source it touched (genet, eidetic, dramatis, gemot,
  bole, murm in turn), so the lock was restored and the eight Knot entries moved by hand, cargo
  then adding the one `sceno-backdrops` dependency line offline; `--locked` metadata is
  consistent and the clippy gate is running. D21 recorded, reverting D20 on the build-surface
  evidence.
- 2026-11-07: tinct pushed to graphshell main (`d80316db`). The relock committed on main. D22
  recorded; Stack 9 written with the eighth slot.
- 2026-11-07: D23 recorded. The Mere consumer-cuts lane (tinct, state-witness, framing out of
  Mere) first landed in a Graphshell worktree by a working-directory slip and did nothing;
  relaunched from Mere. P1 continuing on the palette over tinct.
- 2026-11-07: P2 lane (worktree, nothing moved): P0 lines for the spatial crates; the
  standalone workspace checks and tests green (372 passed, 11 ignored); the binding replay
  holds its recorded figures; canvas, Eponym and Mesocosm check against it. Stopped at the
  forks under P2, `state-witness` first.
- 2026-11-07: D12 and D19 donor side landed on a worktree branch: Mere deleted
  `state-witness`, `mere-framing` and `tinct` (each content-identical to Eidetic `71188bb` and
  Graphshell `d80316db`; tinct's manifest differs only in its comment and workspace serde) and
  their member, `framing` and patch rows; `pictograph` and `seiche` take the witness from
  eidetic.git, `tinct` and `tincture` come from graphshell.git. The lock was edited by hand:
  eidetic.git moved `6b4ec49` to `71188bb` (10 entries, plus the two moved crates) and
  graphshell.git `40e8c8d` to `d80316d` (10, plus tinct); upstream between those revisions only
  added the moved crates, nothing else moved, `--locked` metadata is consistent.
  `ports/graphshell/web/Cargo.lock` moved graphshell.git the same way (8, plus tinct);
  `support/family-promotion/source-*` are the 2026-10-19 checkpoint and stay. Workspace check,
  the pictograph, seiche, tabard and registry tests (460 passed, 12 ignored) and clippy green.
  Outside consumers are in Open.


- 2026-11-07: P1 lane rebased onto main `4b99ce9f2` (D15 landed). F6 settled by D19: the
  smolweb palette moved into `mere-lanes` over Graphshell's `tinct`, so the lanes no longer
  depend on Tabard; Mere's graphshell.git rows moved together to `d80316db`; F4 settled by D19
  (no change). Standalone Inker checks and tests green (769). Inker's edges into Mere are
  `knot-editor-host -> cambium` (until Knot takes the editor) and `mere-fleece -> mere-rdf`
  optional (F3), plus the Roboto font (F5). Mere checks green except the Graphshell port's
  five D16 sites, which hold the commit (the hook checks the whole workspace).
- 2026-11-07: P1 lane: the Graphshell port converts at its five D16 sites
  (`retained_content.rs`, two local anchor helpers and an inline preferences copy; no manifest
  change, persisted anchors still Tabard's); `cargo check -p graphshell --all-targets` green,
  the 19 reading and retained-content lib tests pass. Committed on the lane branch with the
  clippy hook run; not pushed.
- 2026-11-07: both code lanes merged into main through the hooks and pushed (`1ace7b211`): the
  consumer cuts (`209ebe6ff`, as `4bc6a2244`) and P1 (`9ae4df0f8`, as `c14a3c8ef`), each merge
  checked clean of conflicts except one Progress block kept from both sides. Three lane
  worktrees and their branches removed. Another session landed, in the same hour, a genet relock
  (`d634ee0c485`), a `seiche-model` split (the rapier-free model re-exported under the old paths)
  and the graphshell host plan's T7; the Seiche population must take `seiche-model` with the six
  crates. The Inker history lane is running (filter-repo on the twelve paths); its first push
  waits on Mark.
- 2026-11-07: Inker populated with history: `git clone --no-local` of Mere `f8c06097e`, filter-repo on
  the twelve crate paths and three design areas (477 commits kept, tree identical for 270
  files), root files added (workspace manifest from the proved standalone, lock reduced from
  1849 to 891 packages, toolchain, licences, README naming D21), the Roboto test font carried
  with its Apache-2.0 text (F5 closed for Inker); check green, 769 tests with P1's features,
  clippy warnings only; pushed to `merely-made/inker` main at `3109942` on Mark's word. Mark
  ruled the canonical DOC_POLICY core plus an Inker addendum and a DOC_README (a lane is
  writing them) and D24. The Mere donor lane for the twelve directories opened.
- 2026-11-07: P1 cut in Mere (worktree branch, not pushed). Deleted the twelve Inker crate
  directories and `inker_docs`, `nematic_docs`, `verso_docs` (blobs compared against
  `inker.git` `3109942`: identical but for the Roboto path in `document-canvas`'s text test);
  the root members, the twelve `[workspace.dependencies]` rows now `inker.git` with
  `branch = "main"`, nine `mere.git` patch rows dropped and five re-added as `inker.git`
  redirects for Knot. Lock edited by hand, one `cargo fetch` of `inker.git`: ten packages
  moved from path to `inker.git#3109942`, `graft-engine`, `weld-engine` and `welding` left
  (no consumer), no other source moved. The web workspace's two rows moved the same way
  (seven packages) with eight Cambium-family path redirects. The port's three portable-clip
  fixtures are copied to `ports/graphshell/tests/fixtures/portable_clip/` (Mark's ruling
  of 2026-11-07). `line-ceiling.toml` lost six Inker rows; `LICENSES.md`, DOC_README, DOC_POLICY
  and `moved_out.json` record the move; `support/family-promotion/source-*` is the
  2026-10-19 checkpoint and stays. The first check found a second file edge: `uxtree`'s
  probe test reads two Micron navigation probes from `nematic`; they are copied to
  `crates/forme/uxtree/tests/fixtures/micron/` under the same ruling. Gates (locked, offline,
  debug info off): workspace check green; `graphshell` lib 330 passed, 7 ignored, and the
  `retained_content_fixture` example builds; the `uxtree` probe test passes; clippy green
  (0 errors); the web workspace checks green.
- 2026-11-07: P1 complete on both sides. The donor cut (`bdd8f7ee7`) merged into main as `cd8490fa2`
  through the hooks and pushed: 289 files, 63,710 lines left Mere; Mere's rows name `inker.git`;
  five `mere.git` patch redirects stay until Knot repins; the port and uxtree carry their own
  fixtures (D24 applied twice). Inker main is `436c841` with its DOC_POLICY and DOC_README. The
  empty `crates/crawl` and `crates/import` directories removed. Opened next: Seiche population
  with history (seven crates, `seiche-model` included), Knot's repin to `inker.git` with the
  editor move (D17), Turnstone's repin with its D16 boundary conversions.
- 2026-11-07: Seiche populated with history at `Code/worktrees/seiche-history`: clone of Mere `4fa1686da`,
  filter-repo on the seven crate paths and the conatus README (159 commits kept, trees
  hash-identical, 197 files), root files as Inker's, no patch table needed (the `cubek-matmul`
  patch is Mere's own path and not carried), lock reduced 1847 to 859 packages; check, all-features
  check and clippy green, 372 tests pass (seiche-model's 9 split from seiche's 215), binding replay
  byte-identical to the recorded trace; main `a545239`, not yet pushed. Mark ruled: push after a
  second commit fixing the seven `repository` fields and the conatus README's links, and D25.
  Knot's lane committed `6f2ac20` (rows to inker.git, editor into `knot_document::retained`, 61
  and 78 knot-document tests, six Windows `cfg(not(unix))` failures apart); Mark ruled the lane
  repins Mere to current main so the lock holds one source per package, keeps the `retained`
  path, and the stale `.cargo/scope-navigation-local.toml` overlay in Knot's checkout is deleted.
- 2026-11-07: Seiche pushed to `merely-made/seiche` main `a6b8641` (161 commits; second commit set the
  seven `repository` fields, fixed the conatus README's links and founded `seiche_docs` with the
  conatus engine plan and the conatus/Nexus alignment brief under D25; the field system extraction
  note stays in Mere, it spans the kernel and the host). Mere's donor lane for the seven crates
  opened. Knot main `a58ba28`: Inker from `inker.git`, the editor as `knot_document::retained::KnotEditor`
  (D17), Mere repinned to current main with one source per package, the stale local overlay
  deleted. Turnstone main `841c8117`: nine rows to `inker.git`, D16 conversions in
  `src/shell/reading_edge.rs`, Knot's lock moved to `2c703c4`, five Inker and one tinct redirect
  rows in its mere.git patch table until Knot and Woodshed repin; one CEF download happened through
  the repository's own verify script and was deleted with the build directory. Both pushed on
  Mark's word; lane worktrees and branches removed. Free disk 481 GB after cleanup; Mark handles the
  rest himself. Next: Mere relocks to Knot `a58ba28` and drops its five redirects and the port's
  `knot-editor-host` use (after the Seiche donor merge); Turnstone's `knot_authoring` moves to
  `knot-document`; then `knot-editor-host` retires from Inker.
- 2026-11-07: P2 cut in Mere (worktree branch, not pushed). Deleted `crates/conatus/` (the seven
  crates and its README, trees as Seiche `a545239` took them) and D25's two documents; the
  member rows and the `seiche-model`, `nisus`, `modulus` and `conatus` workspace rows (no Mere
  consumer) are gone, `seiche` and `numen` name `seiche.git` on `branch = "main"`, and the two
  `mere.git` patch rows became `seiche.git` redirects for Knot and Cleromancy. The physics dev
  opt-level table stays: all six packages remain in both graphs. Lock edited by hand, one
  `cargo fetch` of `seiche.git`: `seiche`, `seiche-model`, `numen` and `conatus` moved from path
  to `seiche.git#a6b8641`; `nisus`, `modulus`, `tenant`, the kiss3d fork, `rapier3d` and 13
  registry packages only they reached left (1843 to 1823); no other source moved. The web
  workspace moved the same four and needed no patch rows (1139 packages either way).
  `LICENSES.md`, DOC_README, DOC_POLICY, `moved_out.json` and the seiche-replay README record
  the move; `line-ceiling.toml` named no moved file. Gates (locked, offline, debug info off):
  workspace check green; `pictograph` and `mere-kernel` tests 553 passed, 3 ignored, and
  `pictograph` with `canvas,gpu` 676 passed, 19 ignored; clippy 0 errors; the web workspace
  checks green. Outside repins are in Open (After P2's cut).
- 2026-11-07: P2 complete on both sides. The Seiche donor cut (`44f1dc0cb`) merged into main as
  `18e612dff` through the hooks and pushed: `crates/conatus` gone (197 files, 49k lines), `seiche` and
  `numen` from `seiche.git` `a6b8641` with two `mere.git` redirects for Knot and Cleromancy, twenty
  packages left the lock, pictograph and the kernel green (553 and 676 tests), the two D25 documents
  deleted with DOC_README pointers. An untracked `quint-shaders` remnant directory removed. Still
  owed by consumers: Isocosm (conatus, modulus, tenant, nisus rows and state-witness), Cleromancy,
  Knot, Murm's signalman-desktop and mer3ly repoint `seiche` rows to `seiche.git`; Isocosm's
  `.cargo/tabletop-local.toml` overlays numen and seiche onto deleted paths.
- 2026-11-07: Turnstone main `6c4d278b`: `KnotEditor` from `knot_document::retained` at Knot `a58ba28`,
  `knot-document` with its `engine` feature, the `knot-editor-host` row and the five Inker redirect
  rows gone (clean resolve, no unused patch); the `tinct` redirect stays while Woodshed names it
  through `mere.git`. Mere's matching cut opened (relock to Knot `a58ba28`, drop the five redirects,
  port's `block_editing` onto `knot-document`). Outside repins opened for Isocosm (conatus family
  to `seiche.git`, state-witness to `eidetic.git`, tinct to `graphshell.git`) and Cleromancy (seiche,
  tinct).


- 2026-11-07: Mere relocked to Knot `a58ba28` (worktree branch, not pushed). The eight `knot-editor.git`
  lock entries moved together from `2c703c4` by hand, one `cargo fetch`; no other source moved.
  Cargo printed no unused-patch warning for the five Inker redirects (their targets sit in the graph
  under their own source, so Cargo counts them used), but Knot `a58ba28` names none of the five
  through `mere.git`; removed, the graph resolves `--locked` unchanged. The Graphshell port takes
  `KnotEditor` from `knot_document::retained` (`block_editing.rs:14`; manifest 56 and 219 name
  `knot-document`), and the root `knot-editor-host` rows left with the package (1823 to 1822). The
  web workspace: `knot-document` replaces `knot-editor-host`, with a `mere-edit` path redirect
  beside its Cambium ones (1139 to 1141, `mere-edit` and `windows-sys` 0.59 added). Gates
  (locked, offline, debug info off): workspace check green; `graphshell` with `editable-blocks`
  green, `block_editing` 42 passed; clippy 0 errors; the web workspace checks green for wasm.
  `knot-editor-host` has no consumer left in Mere; after Turnstone's `knot_authoring` moves it
  retires from Inker.
- 2026-11-07: D17 complete everywhere. Mere's relock lane (`030633e0a`) merged as `a2c1cf8a5` and pushed
  with origin's catalog work as `462686e66`: Knot at `a58ba28`, the five Inker redirects gone, the port
  on `knot_document::retained`, the web workspace relocked with a `mere-edit` path redirect. Inker main
  `174ae7b` retires `knot-editor-host` and drops the unused Cambium row (627 tests, 0 failed); Inker's
  one remaining edge into Mere is Fleece's optional `mere-rdf` (F3). Two lessons for the receipts: the
  Seiche donor merge unlocked `sha2` to 0.11 beside `md-5` 0.10 and broke the full web build, which
  another session fixed in `eec6050c7` (the donor gates checked the web workspace, they did not build
  it); and the main checkout's shared `target/` was being rewritten by another session's cargo, so the
  merge gates now run in an isolated build directory with `CARGO_BUILD_JOBS=4`, after a fresh-directory
  check showed the earlier "can't find crate" errors were a parallel-build race, not code. Other
  sessions are already developing Seiche (`d6f44d8`, `seiche-model` catalog tables).
- 2026-11-07: outside repins landed on Mark's word. Isocosm main `753d9702`: twelve rows to `seiche.git`,
  `eidetic.git` and `graphshell.git`, nine locks moved (Mere to current main as well, since the old pins
  named the moved crates through `mere.git`), all nine workspaces green with all features, 1,036 tests,
  plus a one-line fix for the world-graph viewer's `prepare_presentation` hook that was already
  broken on main; its untracked `.cargo/tabletop-local.toml` overlay still names deleted Mere paths.
  Cleromancy main `e79576b`: `seiche` and `tinct` rows, two `seiche.git` redirects for Knot, Mere at
  current main, `with_resident_defaults` in the worker and one example (Mere `022560ff1` moved the
  divination registration; cycle-breaks P3 moves it into Cleromancy); core 60 tests green, root 147
  pass with two failures identical on unmodified main (an authored-layout aria state, a missing notes
  route fixture). Still owed: Knot's `seiche` row (then Mere's and Cleromancy's two redirects leave),
  Murm's signalman-desktop and mer3ly `seiche` rows, Woodshed's `tinct` rows (then Turnstone's tinct
  redirect leaves). Rust compiles hit out-of-memory three times while other sessions built; the
  machine is at its limit with every session running.
- 2026-11-07: P0 squish lane (branch `p0/squish`, worktree `worktrees/mere-p0-squish`, not merged).
  `mere-curation` merged into `incipit` as `incipit::curation` (585 lines and their tests moved, the
  crate's manifest deleted; five consumers repathed, pictograph by import paths only). incipit went to
  0.2.2, not 0.3.0: the external distillery repo takes incipit `^0.2` through the crates-io patch, and
  0.3.0 put a second incipit in the lock. `persona-picker` merged into `cambium` as
  `cambium::persona_picker` (256 lines and tests moved) behind a new optional `persona-picker` feature,
  so cambium's other consumers do not build the personae identity stack (about 160 crates); no cycle,
  since neither dramatis nor personae reaches cambium. Names freed: `mere-curation` (on crates.io only
  once its 0.1.1 publish is yanked or left) and `persona-picker`. D14 is held at a fork: `mod_loader`
  emits through `diagnostics` (`emit_event`, `DiagnosticEvent`, eight `CHANNEL_MOD_*` constants; its
  tests use `diagnostic_channel`, `scoped_thread_sender`, `IngressLimits`), diagnostics is 4,346 lines
  and not 956, and Turnstone names `mere-registry` with only the `diagnostics` feature, so moving
  diagnostics into the resident would make document-host and Turnstone depend on a port.
  `mere-registry` is not yet freed. Before the branch reaches main: Knot, Turnstone and Woodshed name
  `mere-curation`, and Woodshed and Dramatis name `persona-picker`, from `mere.git` main.
- 2026-11-08: P0 registries lane (branch `p0/registries`, worktree `worktrees/mere-p0-registries`, not
  merged). D14 carried out in its amended form. Deleted from `mere-registry`: `input`, `knowledge`,
  `layout`, `lens` and `protocol` with their features (4,192 lines of Rust plus the 162-line UDC seed
  under `assets/knowledge`); default features are now `["diagnostics"]`; manifest dependencies dropped:
  hest, http, inker, inventory, kernel, nucleo, parking_lot, petgraph, serde, serde_json, tabard,
  tincture, toml, tower, and the dev-dependencies serde_json and tempfile. `mod_loader` (2,385 lines,
  tests included) moved into `document-host` as `document_host::mod_loader`, its only consumer; the
  `mod-loader` and `test-utils` features are gone (no consumer in the tree; the test-only helpers are
  now `cfg(test)`). document-host takes `registry` with `diagnostics` because the loader emits through
  it. `mere-registry` is kept under its name as the diagnostics and observations crate rather than
  freed: moving diagnostics into the resident would make document-host and Turnstone depend on a port,
  and Turnstone and the resident name the crate today, so trimming in place costs them nothing.

- 2026-11-08: P2's consumers repinned and pushed: Murm `df3e293`, mer3ly `47599d6`, Knot `189487c1`
  and Woodshed `648ae565`. Each takes `seiche` from `seiche.git`, `tinct` from `graphshell.git`,
  curation as `incipit::curation` and the persona picker as cambium's `persona-picker` feature, with
  a Mere relock to `1aa838c2` wherever its lock pinned a pre-split Mere. Mere relocked Knot from
  `a58ba28` to `189487c1` (eight root entries and one web entry, by hand, one `cargo fetch`, no other
  source moved) and dropped the `numen` redirect row; the lock holds one `seiche`, one `numen`, one
  `incipit` and no `mere-curation`. The `seiche` row stays: `mere-resident` locks Cleromancy
  `671e9bc4`, whose `cleromancy-core` names `seiche` through `mere.git` (Cleromancy repinned it in
  `e79576b`). Later the same day: Cleromancy `d9fc819` (Mere relocked to `52047e58`, Knot to
  `189487c1`, both redirect rows gone), Turnstone `f3a455d3`, `c24b5e0d`, `b12348d9` (Mere, Knot and
  Woodshed relocked, curation repathed, its `seiche`, `numen` and `tinct` redirects gone) and
  Dramatis `772cce49` (app workspace relocked 154 Mere commits, the picker as cambium's feature)
  pushed; Mere then relocked Cleromancy to `d9fc819` and dropped its last redirect row, `seiche`.
  No family consumer names a moved crate through `mere.git` any more, and no `[patch]` redirect
  for one remains in Mere, Turnstone or Cleromancy. Pre-existing failures unchanged: Knot's three
  `site_generation` tests (same at `a58ba28`), Turnstone's 46 "Access is denied", Cleromancy's two.
- 2026-11-08: P0 forme lane (branch `p0/forme-incipit`, worktree `worktrees/mere-forme-incipit`, not
  merged). D28 carried out: `mere-forme` (6,692 lines of Rust, tests included) moved into `incipit` as
  `incipit::forme` behind a new `arrangement` feature carrying `serde_json`, `taffy` and `petgraph`
  (forme's never-enabled `petgraph` feature folded in, since every consumer already builds petgraph 0.8
  through the kernel; its `store` feature is now `arrangement-store`); incipit's default stays ids and
  curation on serde and uuid, and it is 0.2.3. forme's kernel dev-dependency is gone (its one use was
  an unused import), so incipit gains no kernel edge, dev or normal; a topology test that had lost its
  `#[test]` attribute runs again. Repathed: the `mere` facade (`mere::forme` re-exports
  `incipit::forme`), `mere-chrome`, `platen` and `pictograph`; no other repository names the crate.
  Both locks change only by the removal and incipit's new edges. Name freed: `mere-forme` (on
  crates.io only once its 0.2.0 publish, `publish = true` in its manifest, is yanked or left).


- 2026-11-08: D27 carried out (branch `p0/backstep`, worktree `worktrees/mere-backstep`, not merged).
  `backstep` 0.2.0 (0.1.0 is the published version; this one is not), still dependency-free, now
  holds three jobs: snapshot undo, a text `Clipboard` trait (`read_text`, `write_text`, errors
  `Unavailable`, `Refused`, `Empty`; `NoClipboard` refuses) and `backstep::nav::History`, chrome's
  linear back/forward (71 lines and its five tests moved; `NavTarget`, `classify`, `resolve_href`
  and the query encoding stay in chrome, which takes `backstep` and re-exports the type as
  `chrome::nav::History`, so Turnstone's uses still resolve; the lock gains only that edge).
  Bound: Cambium's `TextInput::apply_clipboard` with Ctrl/Cmd+C/X/V as `ClipboardCommand`. Left
  as forks, the shape being no synchronous call: rootstock's egui embedding (Copy and Cut need
  the document's selected text, which Genet's `document-session-api` does not expose; Paste
  already arrives as text), rootstock's iced embedding (iced's clipboard is request-shaped:
  `Event::Clipboard` carries `Read` and `Written` results of earlier requests), chrome's frame
  model (writes travel back through host ports) and the Graphshell web share (a browser promise
  inside a user gesture). Knot's `backstep = "0.1.0"` requirement needs 0.2.0 when it next repins.
- 2026-11-08: D27's fork F2 carried out, "request and completion pair" (branch
  `p0/clipboard-requests`, worktree `worktrees/mere-clipboard-requests`, not merged). `backstep` 0.2.0
  (still unpublished, still dependency-free) gains `ClipboardRequest { Read, Write(String) }` and
  `ClipboardEvent { Read(Result<String, ClipboardError>), Written(Result<(), ClipboardError>) }`, with
  `ClipboardRequest::fail` (the answer that refuses a request) and `ClipboardRequest::serve` (carry a
  request through a call-shaped `Clipboard`); the sync trait stays. Bound: rootstock's iced embedding
  (iced's `Event::Clipboard` maps to `ClipboardEvent`, answers to other widgets' requests are ignored by
  a pending count, a Paste's text arrives as `SessionInput::Text`, other answers as the new
  `OwnerInput::Clipboard`; Copy and Cut write a selection the host supplies and refuse `Unavailable`
  without one, until Genet's selection query lands) and the Graphshell web share (`web_share::clipboard`
  takes the request inside the gesture and completes with `Written`; the status line now names the
  `ClipboardError` rather than the browser's message). Half-bound: chrome's frame model accepts
  `Written` answers in `FrameHostInput::clipboard_completions` and re-exports the pair, but no host
  port exists in any repository to carry `ClipboardRequest::Write` out, so that leg is a fork. Left:
  rootstock's egui embedding (Copy and Cut wait on the same selection query). Locks gain only the
  `backstep` edges (rootstock, `graphshell-web`).
- 2026-11-08: D29 carried out (branch `p0/frame-model-hest`, worktree `worktrees/mere-frame-model-hest`,
  not merged). `mere-chrome` takes `hest` (already a workspace row; the lock gains only that edge, at
  graphshell `d80316db`). `FrameHostInput::clipboard_completions` and the backstep pair's re-export
  are gone; `FrameHostInput::outcomes: Vec<(String, hest::Outcome)>` carries the host's terminal
  results keyed by invocation id in arrival order, and the new `FrameStep { view_model, invocations }`
  is the runtime's per-frame output, the invocations beside the view model rather than in it. No
  runtime in Mere, Graphshell or Turnstone constructs `FrameViewModel` or consumes `FrameHostInput`
  (`GraphshellRuntime` survives only in doc comments), so `FrameStep` is the declared exit, like the
  input it answers. The new `chrome::effects` declares `clipboard:write_text` (`namespace:name`, as
  hest's catalogue and rootstock's `window:*` ids are written; outside the shared catalogue until a
  second host offers it) under argument schema `chrome.effects/v1`, the text as plain UTF-8 bytes:
  the schema id is the version header, and one string gains nothing from postcard, which chrome does
  not otherwise take. `read_clipboard_write_text` is the host's decode, refusing a foreign id, schema
  or effect. hest's `Invocation::id` is the command id, not a per-call id, so two writes in flight are
  told apart only by issue order. backstep is untouched; no in-repo constructor used the removed field.
- 2026-11-08: rootstock's egui embedding binds Copy and Cut (branch `p0/egui-clipboard`, worktree
  `worktrees/mere-egui-clipboard`, not merged). `Input::clipboard_command` maps egui's `Event::Copy`
  and `Event::Cut`; `Input::clipboard(command, selection, &mut dyn backstep::Clipboard)` writes the
  selection, which the owner reads from the session's `selected_text()` and passes in (the input
  never holds the session; `None` refuses `Unavailable`, as iced does), through `EguiClipboard`, a
  call-shaped `Clipboard` over egui's `CopyText` output command (egui answers no write, so a queued
  write is `Ok`; it serves no reads, its paste already arriving as `Event::Paste`). A Cut whose
  write succeeded also yields an unmodified Delete press and release, which Genet's livery and
  scripted sessions apply to a focused control's non-collapsed range; a document range is copied
  and stays. Left: the Genet relock to fe752369 (`document-session-api` 0.1.2 with
  `selected_text`; bole by `rev = ddf4e31`) is a fork, because webcue 0.1.2 from crates.io pins
  `document-session-api = "=0.1.1"`, the git patch then misses it, and inker's `cue.rs` mixes the
  two copies (seven E0308); until webcue moves, owners have no `selected_text()` to call.
- 2026-11-08: audit of this plan, the doctrine and the cycle-breaks plan against the `main` of all 35 `merely-made`
  repositories (Mere `fc15139f7`; the checker's output is in the cycle-breaks plan, "The P0 result"). Corrected
  in place as stale fact, no decision changed: the Status block (two blocks, one saying nothing had moved);
  `mere-framing` and `state-witness` listed as staying in Mere after D12 moved them; the Seiche crate list
  (`quint-shaders` gone, `seiche-model` missing, one sentence duplicated); Inker's crate count (eleven, since
  `knot-editor-host` retired); `mere-comms`, `chirograph` and the empty `crates/crawl` and `crates/import`
  written as future; the Graphshell leaves that already live in its contract root; the P1 repin marked done; the
  `smolweb` repository name (`errand`); DOC_README's family table rows for Inker, Nematic, Fleece, Mesh, Intel
  and the persona picker. Contradictions that need a ruling were reported to Mark with evidence, not edited.

- 2026-11-08: D30's retirement carried out (branch `p0/chrome-retire`, worktree
  `worktrees/mere-chrome-retire`, not merged; `df0141622`). `frame_model`, `effects` and `host_intent`
  are deleted (1,023 lines); chrome drops `hest` and `incipit`, and the lock only those two edges. The
  audit of what remains is in the receipts: no module has two consumers; `routing` has one
  (ux-events, `ToolSurfaceReturnTarget` alone, not `toolbar` as D30's evidence says); Turnstone's
  `nav::History` is backstep's; `authorities`, `omnibar`, `suggest`, `toolbar` and the rest of `nav`
  have none, Turnstone carrying its own omnibar and address normalising. `mere-chrome` 0.0.1 is not on
  crates.io. Dispositions are pending Mark's ruling.
- 2026-11-08: D31 carried out (branch `p0/chrome-dissolve`, worktree `worktrees/mere-chrome-dissolve`,
  not merged). `routing` (`ToolSurfaceReturnTarget` and its three tests) moved into `ux-events` as
  `ux_events::routing` with history; `crates/shell/chrome` *(historical citation)* <!-- doc-audit: historical-path -->
  is deleted with `authorities`, `omnibar`, `suggest`, `toolbar` and `nav` (`History` was backstep's
  re-export; the classifier had no importer). The member and workspace rows go; the lock loses
  `mere-chrome` and ux-events' edge to it, and ux-events gains `serde_json` as a dev-dependency for the
  moved tests. Doc comments naming the retired frame-model types in the kernel and ux-events are
  reworded. `mere-chrome` is freed. Turnstone still names `mere-chrome` for `chrome::nav::History`
  at four sites; its lock pins an older Mere, so nothing breaks until a Turnstone lane swaps them for
  `backstep::nav::History`.

- 2026-11-11: U4, the cutover (D102, D104, D106, D113, D114, D117 to D121), taken from mere.git
  `325b0083b`. Left, with history: the host toolkit's 34 crates (`graphshell-door` and
  `block-adapter` among them) and their non-members for Graphshell's `host/` at the same subpaths
  (graphshell.git `893818f6c` on base `53584e76`; 2,047 commits with former paths, without
  `mere-moot`'s receipts, which stay in this history under D122); `pictograph` for emblem's
  `crates/pictograph` (emblem.git `e577e8498` on base `4630fab`; its current files' 46 commits;
  emblem tracks its lock); `athanor` for Distillery's nested root `crates/athanor`
  (distillery.git `8908f7e4a` on base `a3041eb`; 16 commits with former paths). The reference
  app (`ports/graphshell`, `graphshell-mcp`), its four frame-receipt scripts and
  `support/{graphshell-coop, browser-history-intake, instrument, link-model}` leave for
  Turnstone, which imports them from `325b0083b` when it relocks last (D121). Deleted under D119:
  `crates/probes/{pack-distribution, wing-three-paths}`,
  `support/fixtures/custody-projection/{host, offer, projection, provider}`,
  `support/family-promotion/native-id-consumer` and `support/patches/{burn-cubecl,
  cubecl-runtime, cubecl-wgpu}`. To their subjects' repositories (D121), copied at
  `325b0083b`: `crates/probes/murm-direct-phy` for Murm's `testing/`,
  `ports/muniment-opfs-probe` for Eidetic's `crates/`. The backdrop study's records stay in
  this history (D120); its ten JSON files went with the canvas (D119). The workspace keeps the
  five crates; the lock went from 1,664 to 651 packages, removals only; 133 line-ceiling
  exceptions left with their files, the query clippy hook checks `mere-rdf` alone, and the
  arXiv corpus rule left `.gitattributes`. Staying documents' path citations into the crates
  that left are U6's.
- 2026-11-11: U5, the consumers (D121, D123, D124), all pushed as fast-forwards. One relock
  commit each, no crates.io version moved in any lock, no bridge rows: Murm `fba8d83a` (6 rows,
  signalman-desktop), Cleromancy `28801b73` (25 rows, 8 canvas lines to `mere-cartography`),
  Knot `165dae81` (20 rows, 13 lines), Woodshed `8b726b69` (31 rows in 4 lock roots, 13 lines),
  mer3ly `7952bad5` (18 rows), Isocosm `50accf72` (32 rows in 7 lock roots, 3 lines; rebased
  onto a moving main and landed on the fast gates under D124). Inker's main names nothing from
  mere.git and took no commit. Genet and Distillery are locked at the revisions Graphshell's
  host lock records. Turnstone went last, `2672b635` on base `fd57dd3f`: the reference app at
  `ports/graphshell` and `crates/graphshell/graphshell-mcp` with 612 new commits and no receipts
  directory in its history, the five code-read receipts as test fixtures, Moot's half at
  `ports/graphshell/examples/capsule-library`, three documents, the support harnesses, the three
  carried patch rows, and Graphshell's hook set; 297 and 320 lib tests and 585 test attributes
  match the dry run, and its lock takes only the five engine crates from mere.git. A second
  commit per repo removed patch rows that were already unused, each proved by an unchanged lock
  (Cleromancy `c7ca8ed0`, Knot `ef69aef0`, Woodshed `f96b878a`, Murm `111bdf9d`, mer3ly
  `f5d6f06e`, Isocosm `413489b9`; Turnstone's 26 in `2672b635`). The family cycle checker, run
  with `--remote` over 35 repositories and 94 lock roots at these heads, exits 0; it warns of a
  resolved cycle inside three locks (Cleromancy, Graphshell `host/`, Turnstone) where athanor and
  the resident meet in one graph. Failing identically before and after, not fixed: Turnstone's
  48 Windows lib tests, Knot's 18, Cleromancy's `granted_ambient` and `authority_corpus`,
  Isocosm's `family_network`, mer3ly's favicon test. Not verified: anything headed, Linux or
  macOS, Mesocosm's long tests on the final base. Evidence: `Code/testing/engine-split/`
  `slice4_u4_final.md`, `slice5_u5.md`, `slice5_app.md`. U6 remains.
- 2026-11-12: U6, the close (D125 to D131), and **P3 done**. Mere's residue: 254 path citations
  repointed in 40 documents, README and `LICENSES.md` (`1aa026a39`); 35 dead ignore and attribute
  rows dropped (`ae1ed8ff8`); the probes convention dropped (`e96579125`). Scripts that served
  departed crates (D125, D127): `check-physics-engine-off.sh` and the toolkit half of
  `check_port_boundaries.py` to Graphshell's `host/scripts` (`4c91721ef`; Graphshell `d6a53eb7`,
  `587c7d2a`), its app half to Turnstone (`3618fa25`), `cross-repo-smoke.ps1` and
  `dr_c_receipts.py` deleted (`4b0acb7f1`); the four frame-receipt scripts went from Turnstone to
  Graphshell's `host/scripts` (Turnstone `b4961fdb`, Graphshell `21c9d70b`, D126). Mere's patch
  table holds no row for a moved crate; its line-ceiling file keeps 18 exceptions, none naming a
  missing file; its `[[exclude]] support/patches/` and `.prekignore`'s `/support/patches/`, which
  named the directory D119 deleted, are dropped (2026-11-12). Licences followed their content (D126 to D128): Graphshell's
  `LICENSES.md` with four rows (`558cfa70`) and its part of the 2026-08-27 derivatives paragraph
  (`e1dbf762`), the rows gone from Mere (`2ddf02455`, `f5dd9c170`), tucket's sentence in Murm's
  notices (`f5759dbc`). The custody fixture's `combined/` moved to Graphshell (Mere `bb16a78b0`,
  Graphshell `9cd48e19`), its S79 receipt noted as historical (`79df0f689`, D128, D130). Graphshell's
  moved documents: broken relative links 45 to 0, citations resolving nowhere 130 to 5
  (`7a1b25cb`); its line-ceiling exceptions 107 to 99 (`ed2dc6e6`, eight test modules to sibling
  files), with a second pass uncommitted. Headed on Windows (D113, D126): Turnstone `2672b635`, the
  app's web root and Pelt draw as a same-day pre-split build does, and the five pre-split defects
  are Findings in Turnstone's plans (`0c1bb869`, D127). The door on Fedora: two runs stopped in the
  co-op harness, which predated custody isolation and admission by consent (D128, D129); the harness
  was repaired (D130; Graphshell `aed944eb`, Turnstone `f8b58565` to `c9efade0`, under
  `turnstone/design_docs/2026-11-11_coop_harness_plan.md`), and its first single-machine baseline on
  the Fedora ThinkPad is `ok`, its positive control failed as expected, and `verify.py` passed at
  Turnstone `534e774c` (packet `Code/testing/turnstone/2026-11-11_engine_split_headed/fedora/run3/`).
  It proves Djinn's custody client against a fixture custodian, the grant checks behind the door
  with a grant from Graphshell's own `grant_for`, and the door serving the seeder and the viewer;
  not the custodian binary or its confinement, the consent dialog, or co-op between devices. Two UI
  defects in its captures are not the door's: the sessions column clips its top entry's buttons (a
  Finding in that plan), and the co-op panel offers "Use this graph for co-op" with no graph
  attached (in `Code/testing/engine-split/slice6_u6_harness_repair.md`, not yet a Finding).
  Turnstone's lock moved to Graphshell `aed944eb` by substitution (`5db9c7c5`) and stands under
  D131; Graphshell's `host/Cargo.lock` still pins mere.git `325b0083b` and moves at the next scoped
  `cargo update -p` there (D131), and 19 shared packages resolve differently between it and
  Turnstone's lock, which the harness records. The family cycle checker (`--remote`) exits 0 over
  35 repositories and 94 lock roots at Graphshell `ed2dc6e6`, Mere `08810f5d6` and Turnstone
  `c9efade0`; no Mere manifest or lock names graphshell.git. P3's done-conditions are checked one by
  one under P3 ("Done-conditions, 2026-11-12"): all four met, with the layout test's repin count
  recorded there for P3 and back-filled under P1 and P2, 1 repository at each phase. Evidence:
  `Code/testing/engine-split/slice6_*.md`.
- 2026-11-12, P4 done. The pandect sidecars went to their owners (D134 to D136) in D121's order:
  Dramatis `b54da0a` (sporran's notochord store behind a directory API), Graphshell `ca14acaf`
  (settings stores in the resident, the four canvas facet modules in mere-cartography), Mere
  `148dd6b44`/`3f7224520`/`f4aef3e68` (eleven modules deleted, the saved-scene wire types kept,
  the fork copies container facets namespace-blind; wire-byte and container-fork fixtures written by
  the code before the change), Turnstone `9bb21d0b`. Graphshell was cross-checked against Mere's
  branch by `--config` patch before Mere was pushed. The consumers relocked one scoped update at a
  time (D131, D136, D137): Knot `3effc7a`, Cleromancy `617e005`, Isocosm `89c2e207`, Woodshed
  `1a87a563`. Each flipped edge was a duplicate removed by bumping its holder: Murm str0m 0.25
  (`9e094b6c3f2`), Woodshed's vendored BLE crate on windows 0.62 (`7e648d24`), Distillery on Burn
  0.23.0-pre.2 (`d563e42`, `2dbdf97`), Seiche on Burn 0.23 and cubecl 0.12 (`2f168ef`). Graphshell
  host (`ae03d38e`) and Turnstone (`77c05dfc`) then landed with one cubecl, one Burn and, in host/,
  one sha1; Turnstone's second sha1 is third-party `headers` 0.4.2 (a Finding there). Then D139
  ended tracked locks; its rollout follows. Condition 3: Graphshell `657e9ed8`. C7: Graphshell
  `16be4789` (D138). Condition 2: Knot `ce95e72` and `55edde8` (D140). Pre-existing failures met on
  the way were measured against their bases and recorded as Findings in their own plans: Turnstone's
  five Windows access-denied session tests (`db8c33ed`), Cleromancy core's test targets (`2374bb5`),
  Isocosm's stale mesocosm test (`3236e7ee`), knot-editor's nine Windows-only failures, and
  mere-resident's two. Evidence: `Code/testing/engine-split/p4_*.md` and `p4/`.
- 2026-11-12: P5 L2 landed, additive (D141, F6). The `mere` crate (`crates/graph/engine`, package
  `mere` 0.1.0, lib `mere`, `publish = true`; crates.io's index lists only 0.0.1) took linked-data's
  files by `git mv` and `mere-rdf` (`crates/graph/linked-data`, lib `linked_data`) is a `pub use`
  shim with the same features, so no consumer changed. Stage mapping: `acquire/ingest*` (the
  contribution profile, `apply_*` and the offline `@context` loader `ingest/contexts.rs`, which
  is loader code); `formats/jsonld*` and `formats/serialize` (parsers and serializers);
  `query/` (the spareval seam and `IndexedDataset`, unmoved); `profile/vocab` (vocabulary
  alignment; the predicate registry stays in `mere-kernel` until L3). At the crate root, with
  the reason that each is the graph-to-RDF projection that L4 sends to `kernel::rdf` or its
  support: `lib.rs`, `statement_metadata`, `resource_metadata*`, `reifier`, `tests*`. No
  `model`, interpret, identity or script module exists (F3). All 93 unit tests, the ledger harness
  and `adapter_scale` moved to `mere`; the shim keeps one path-resolution test. Gates: 93 tests
  pass; ledger counts identical (SPARQL 1.1 230/244, 1.2 64/65, toRdf 439 parser and 441 adapter,
  TriG adapter syntax 199/214); `mere` checks on wasm32 with and without `query`; Graphshell's
  `mere-view` query build passes against the branch by `--config` patch. The clippy hook now names
  both packages.
- 2026-11-12: P5 L3 landed, the model seam (D141 F1 (a), F5). Fixtures first (`b36e9abf8`), written by the
  kernel before the move: `graph-kernel/tests/fixtures/wire/` holds the journal's `AttributedDelta`
  stream as JSON, postcard and rkyv (all three resource variants and seven surface ones), the
  authority-guest candidate `mere.graph-snapshot-and-facets/json`, and the rkyv snapshot archive;
  `tests/wire_fixtures.rs` decodes each and re-encodes it byte-identical, through the types and through
  a restored `Graph`. Then the move (`d2a6398c1`, with `0578ddadf` for pandect's `personal-sync`):
  `mere::model` holds the assertion model (`EdgePayload` and its rules, the edge taxonomy and data, the
  persisted edge types, `GraphScope`, the assertion basis, method and withdrawal, the statement-id
  minter, `Author`), `ResourceNode` with its frozen selection and link types, coverage notes, the
  predicate strata, resource content records, `PersistedResourceRecord` and `ResourceGraph` (the
  resource chartulary graph plus its facet store). `mere` no longer depends on `mere-kernel`; the
  kernel's `Graph` keeps a private `ResourceGraph` and every write still goes through a recorded `Graph`
  method. The surface walk and `apply_contribution`/`apply_import` are `kernel::rdf`; format writers,
  `IndexedDataset` and SPARQL are generic over `mere::RdfSource`, which `ResourceGraph` and the kernel's
  `Graph` implement (surfaces first, then the resource projection, as before). Re-exported at old paths,
  because Graphshell, Turnstone, Cleromancy or Knot name them: `kernel::graph::{ArrangementSubKind,
  Author, AuthorKind, USER_AUTHOR, ContainmentSubKind, CoverageLayer, CoverageLimit, CoverageNote,
  EdgeAssertion, EdgeFamily, EdgePayload, FrozenLink, FrozenLinkSource, FrozenSourceRevision,
  GraphStratum, ImportedSubKind, NavigationTrigger, ProvenanceSubKind, RelationKind, RelationSelector,
  ResourceNode, SemanticStatement, SemanticStatementSpec, SemanticSubKind, predicate_iri,
  sub_kind_from_iri}`, `kernel::graph::edge_data::{Traversal, UNKNOWN_LEGACY_ASSERTER_IRI}`,
  `kernel::graph::edge_taxonomy::NavigationTrigger`, `kernel::graph::resource::{ResourceNode,
  TAGGED_WITH_IRI}`, `kernel::graph::resource_tags::{TagConcept, tag_concept_iri}`,
  `kernel::persistence::{PersistedEdge, PersistedEdgeFamily, PersistedResourceFacet,
  PersistedResourceRecord, PersistedSemanticEdgeData, PersistedSemanticStatement,
  PersistedSemanticSubKind, PersistedTraversalEdgeData}`, `kernel::persistence_edge::{PersistedEdge,
  PersistedSemanticStatement}` and `kernel::types::{AssertionBasis, AssertionMethod,
  AssertionWithdrawal, GraphScope, NodeProperty}`; pandect names the rest through `mere`. The `mere-rdf`
  shim resolves every path it had (`node_quads` and `apply_*` through `kernel::rdf`). Tests: the same
  630 names (`mere` 93 + kernel 537 before; `mere` 14 + kernel 616 after, kernel with `query` and
  `bundled-contexts`): 90 engine tests that build a kernel graph moved to `kernel::rdf`, 11 kernel model
  tests to `mere::model`; `adapter_scale` and the new `join_scale` are kernel examples. Gates: the wire
  fixtures byte-identical; `cargo tree -p mere -e normal` names no accesskit, graphshell, pandect,
  catchment, canvas, cambium or kernel crate (family packages: chartulary, muniment); `mere` checks on
  wasm32 with and without `query`; the workspace checks with `--all-targets --all-features`; the ledger's
  49 rows are identical to L2's; Graphshell `host/` (workspace, all targets, and `mere-view` with
  `query`), Turnstone (default features), Cleromancy's `authority-guest` and `core` library and binaries,
  and Knot check against the branch by `--config` patch. Cleromancy's root crate and `core`'s
  `authority_corpus` test fail with the same errors against Mere main without the patch (Graphshell and
  Seiche drift, and core's missing test dependencies, Finding at Cleromancy `2374bb5`), so are unchanged;
  the hooks pass, and the clippy hook now also lints `mere-kernel` with `query` and
  `bundled-contexts`. The join, timed by `join_scale` before and after (medians of seven, ms, second
  run of each): `shown_resource_id` then the resource 0.91 / 1.01 at 10k and 32.2 / 34.9 at 100k,
  `surface_ids_showing_resource` 1.78 / 1.84 and 40.6 / 34.7, `for_graph` 129 / 139 and 1416 / 1414,
  edit then `is_current` then rebuild 132 / 134 and 1350 / 1352: no change beyond noise. Receipts:
  "2026-11-12: P5 L3, the model seam".
- 2026-11-12: P5 L4 landed, the format entry points and the ledger's engine layer (D141 F8, F9; the surface
  projection and `apply_contribution` had moved to `kernel::rdf` in L3, F5). Entry points (`65f27a4a4`), in
  `mere::formats::parse` and at the crate root behind the `query` feature: `parse_turtle`, `parse_ntriples`,
  `parse_nquads`, `parse_trig` and `parse_rdfxml(bytes)`, each `(text, base_iri: Option<&str>)`, and
  `parse_jsonld(bytes, ContextCache, base_iri: Option<&str>)`; all return `Result<IndexedDataset, IngestError>`
  through `IndexedDataset::from_quads`, with nothing skolemized or dropped. N-Triples and N-Quads take the base
  and ignore it. RDF/XML is parse only (D142), so `oxrdfxml` is now an optional dependency of `query`. The
  existing `from_*` functions are unchanged (no caller outside Mere names the entry points: Graphshell,
  Turnstone, Cleromancy and Knot grep clean at origin/main), and the JSON-LD cache loader is now one shared
  function. Harness (`d3ed0ece8`): the `engine` layer scores them, and SPARQL query evaluation runs over a
  dataset built from data files read by them. Ledger: the 49 parser, adapter and indexed `ROW` lines are
  unchanged and 21 engine lines are added; RDF 1.1 TriG syntax is 214/214 at the engine layer (199/214 at the
  adapter), N-Triples, Turtle and RDF/XML are scored for the first time (syntax and evaluation), the engine
  matches the parser layer on every row except JSON-LD toRdf (432 pass against 439, the 8 `processingMode` 1.0
  tests skipped), and every engine fail is also a parser-layer fail on the same test. Not in L4: content
  negotiation and Link headers (acquire), SPARQL syntax and update at the engine layer, a JSON-LD processing
  mode argument. Gates: `mere` 14 tests (19 with `query`), `mere-kernel` 616 with `query` and
  `bundled-contexts`, `mere` checks on wasm32 with and without `query`, the workspace checks with
  `--all-targets`, Graphshell's `mere-view` `query` build passes against the branch by `--config` patch, the
  hooks and `house doc-audit` pass. Receipts: "2026-11-12: P5 L4, format entry points and the engine layer".
- 2026-11-12: P5 L5 landed, the re-export window closes (D141 F6). Step 1, ungating (first reader, 2026-11-12,
  listed to Mark; Mere `2b45c839a`): `IndexedDataset` and `View` moved to `mere::dataset`, and
  `mere::formats::parse::*` with the root `parse_*` re-exports no longer need `query`; `oxrdfxml` is a normal
  dependency (no `formats` feature: the parsers are always on, so a feature would only add a switch nobody
  turns off). `IndexedRead`, its `read()` constructor and the `spareval` impl stay under `query`, and
  `mere::query::{IndexedDataset, IndexedRead, View}` still resolve; `cargo tree -p mere -e normal` names no
  `spareval`, `spargebra` or `oxsdatatypes`. The window, in D141's order: Mere's `mere` was already additive
  with `mere-rdf` a `pub use` shim; Graphshell's one row (`host/Cargo.toml`, key `linked-data`, used by
  `mere-view`) now names package `mere` (`a377c352`, key kept so no `use linked_data::` line changed;
  `mere-view` used only `query::{IndexedDataset, sparql_resource_members, sparql_resource_members_on}`, all in
  `mere`, and nothing from the kernel half); then Mere deleted `crates/graph/linked-data` and its workspace
  row and moved the clippy hook to `-p mere -p mere-kernel`. Turnstone, Cleromancy and Knot name the shim in no
  dependency row (Turnstone's `deny.toml` skip reason names it as prose; the other two grep clean).
  Graphshell's commit also moves `pelt-desktop` to `dirs` 7, because its dependency-bans hook failed on
  origin/main already (dirs 6 beside Mere's `catchment` on 7, D137: bump the holder). Gates and receipts:
  "2026-11-12: P5 L5, the re-export window closes". Not in L5: the ledger's `engine` layer still needs `query`
  (the harness is gated as a whole), content negotiation, a JSON-LD processing mode argument.
- 2026-11-12: P5 L6a landed, the headless resource inspector (D141 F11). `crates/graph/engine/examples/inspect.rs`
  (`inspect <file> [--base IRI] [--query SPARQL]`; `required-features = ["query"]`, because enumerating a dataset
  is `IndexedDataset::read` plus `sparql_on`) parses `.ttl`, `.trig`, `.nq` and `.jsonld`/`.json` with the
  `mere::parse_*` entry points and prints resources, held and withdrawn assertions per asserter (from the
  reifier metadata; withdrawn means in the history graph or invalidated), named graphs with quad counts,
  reason keys (the method IRI) and one query's rows. It names no `mere-kernel`. The fixture
  `examples/fixtures/history.trig` is real `to_trig_with_history` output from a kernel graph (two asserters,
  one withdrawal, two scopes, a method and notes). `tests/inspect_example.rs` includes the example by `#[path]`
  and asserts the counts, so the engine gains no public API. Receipts: "2026-11-12: P5 L6a, the headless
  resource inspector".
- 2026-11-12: P5 L6b landed, content negotiation and Link headers in the acquire stage (D142's P5 row),
  Mere `0211a831d`. `mere::acquire::negotiate` holds an Accept policy as data (`AcceptPolicy`, narrowable
  to a host's formats), `parse_content_type` and `parse_response` (bytes and a Content-Type to an
  `IndexedDataset`), and `negotiate::link` parses RFC 8288 Link headers and discovers RDF alternates,
  `describedby` and JSON-LD context links, resolved against the response URL with `oxiri`. No network code:
  the fetch stays with the host. The format type is `oxrdfio::RdfFormat`, re-exported as
  `mere::formats::RdfFormat` (first reader, 2026-11-12, listed to Mark: P5's body keeps Oxigraph's
  components upstream, so the engine keeps no format enum or media-type table of its own), with the
  format-to-parser dispatch in `mere::formats::parse::parse`, which the inspector now also uses. The
  media-type mapping refuses `application/json`, `text/plain`, `application/xml` and N3, which oxrdfio maps
  leniently, because an unknown type is an error, not a guess. The Link parser is our own, about 200 lines
  tested on RFC 8288's examples; no crate in the tree fits. Gates: `mere` lib tests 27, and 28 with
  `query`; wasm32 with and without `query`; no HTTP client in `cargo tree -p mere`; workspace check; hooks
  and `house doc-audit`. Receipts: "2026-11-12: P5 L6b, content negotiation and Link headers".
- 2026-11-12: P5 done. The four done-conditions are checked under P5, and D142's P5 row is built.
  Carried forward: the conformance harness still needs `query` as a whole; JSON-LD has no 1.0
  processing mode (its 8 tests are skipped at the engine layer); the quad index plan's P4 (incremental
  maintenance) is unblocked by the fold.
- 2026-11-12: P6 L1 landed, the dataset reader and the JSON-LD processing mode (D143 F-R1 and F-R2), Mere
  `18178e5a0` and `1dcd5b49d`. `IndexedDataset::quads(View)` returns the rows a view admits as `oxrdf` quads, in
  `dataset.rs`, with no `spareval`. The conformance harness's RDF and JSON-LD rows at every layer, engine
  included, and the inspector's reifier, graph and resource sections now read through it, so neither needs
  `query`; the SPARQL rows, the evaluation controls and `inspect --query` stay behind it (the example's
  `required-features` is gone). With `query` every `ROW` line is identical to before F-R1; without it the RDF and
  JSON-LD rows equal the `query` run's; `cargo tree -p mere -e normal` still names no `spareval` or `spargebra`.
  `parse_jsonld(bytes, contexts, base_iri, JsonLdOptions)` takes a `processing_mode` (`ProcessingMode`,
  `JsonLd1_1` by default, `JsonLd1_0`), passed to `oxjsonld`; Graphshell, Turnstone, Cleromancy and Knot call
  nothing in it at `origin/main`, so the signature changed in place. `formats::parse::parse` and
  `negotiate::parse_response` run JSON-LD in the default 1.1 mode (a mode argument does not fit a
  format-dispatching entry point). The engine toRdf row went from 432 / 10 / 25 to 439 / 10 / 18, the parser
  layer's counts, with the same ten failing tests. Gates: `mere` lib 30 (31 with `query`); wasm32 with and
  without `query`; workspace check; `mere-kernel` 621; hooks. Receipts: "2026-11-12: P6 L1, the dataset
  reader and the JSON-LD processing mode".
- 2026-11-13: P6 L2 landed, RDF Dataset Canonicalization RDFC-1.0 (D143 F-R7), Mere `54ccc5a99` (code) and `02a6d632a` (harness), the docs after them.
  `mere::canonicalize(&IndexedDataset, View, &CanonOptions)` and `canonicalize_quads(&[Quad], &CanonOptions)` return
  canonical N-Quads and the issued-identifier map (`Canonical`), take SHA-256 or SHA-384 and a work budget, refuse
  RDF 1.2 triple terms (`CanonError::TripleTerm`: RDFC-1.0 defines none), and need no `query`; wasm32 builds. The
  algorithm is the new crate `mere-rdfc` (`crates/graph/rdfc`), `oxrdf` 0.3.5's `rdfc-10` carried with its
  provenance in the source header, because `oxrdf` has no poison-dataset limit (the suite's `test074c` does not
  return), builds all n! permutations eagerly and collapses repeated mentions; the other maintained implementation,
  zkp-ld `rdf-canon` 0.15.3, passes the same 85 eval and map tests with two other deviations (comparison in
  `Code/testing/engine-split/rdfc_comparison.md`). Mark ruled both ways: no upstream reports for AI-generated fixes,
  and take and improve the more spec-compliant of the two. The `rdf-canon` rows: engine eval 64/64, map 21/21,
  negative 1/1; the control (raw `oxrdf`) 64/64, 21/21, 0/1. Budget: 4,000 Hash N-Degree Quads calls (the largest
  positive test uses 468) and 100,000 permutations (largest 2,880); `test074c` is refused in 0.4 s release. A
  blank-node-count limit was dropped: the clique has 10 blank nodes and positive tests reach 19. Declared-lens D8's
  "blank-node limit" is therefore the work budget. Gates: `mere` tests with and without `query`; ledger run with and
  without `query`, every other ROW line unchanged; wasm32 `cargo check` of `mere-rdfc`, and of `mere` apart from a `uuid` randomness error that the first reader traced to Eidetic's chartulary split (its wasm `js` row moved to `fieldbook`, which the engine does not reach) and fixed on main at `8bb31e96b` (the engine names `uuid` `js` for wasm32; `cargo check -p mere` for wasm32 passes with and without `query`); workspace check;
  `mere-kernel` 621; hooks. Receipts: "2026-11-13: P6 L2, RDFC-1.0".
- 2026-11-13: P6's differential-dataflow probe (D143's order, before SHACL and the derived layer),
  in a scratch crate, no repo changed; evidence and rerunnable source in
  `Code/testing/engine-split/dd_probe.md` and `dd_probe/`. Verdict: differential-dataflow 0.26 with
  timely 0.32 carries the derived layer native and on wasm32-unknown-unknown with no fork. The shim
  is timely's public API: one `Worker` built with `idle_spin(Duration::ZERO)` and stepped with
  `step()`, the same code path on both targets (`execute_directly` traps on `Instant::now()`). Spec:
  RDF 1.1 Semantics §9.2 rdfs2, 3, 5, 7, 9, 11 and OWL 2 RL prp-trp, prp-inv1, prp-inv2 in one
  `iterate`. Metric: a naive fixpoint oracle after every epoch, 30,616 checks native and 6,176 on
  wasm (Node 24, zero imports), 0 mismatches; 1,030 withdrawals left a fact standing on a second
  support; two deliberately broken programs fail as they should. Cost at 100k base triples (492,136
  derived): an instance edit 0.6 to 1.6 ms against a 0.4 to 1.9 s rebuild, the heaviest schema edit
  184 to 247 ms, about 165 bytes a closure triple held (94 MiB native, 79 MiB wasm), on a shared
  machine. wasm size 1.89 MB after `wasm-opt -Oz` (476 KB gzipped). One added duplicate,
  `foldhash` 0.2 beside 0.1.5 through petgraph 0.8.3 (its latest), for D144's removal plan. Carried
  to the derived-layer lane: deltas come from the asserted index's refresh diff (a variant that
  hands it out), a `Refresh::Rebuilt` mints a new dictionary, literal-subject derivations (rdfs3,
  prp-inv) are filtered where the output lands, and per-graph or union entailment and the remaining
  RDFS rules are its forks.
- 2026-11-14: D165 carried out by the stickleback session. `house patches` (Eidetic `33ae568`, hook fix
  `15278ea`, house 0.0.10) carries Mere's root `[patch.crates-io]` rows whose git URL is under
  `https://github.com/mark-ik/`, so not Mere's own `eidetic` and `muniment` rows, keeps those whose crate is in the
  consumer's graph, and writes a delimited block; `house patches --check` in each consumer's hooks compares it
  against Mere's origin/main table. Landed on origin/main (first reader checked): Graphshell `a0469fc1` (10 rows,
  `host/Cargo.toml`), Knot `7d90e43` (5), Turnstone `5f742733` (10 each in the root and `ports/graphshell/web`),
  Cleromancy `80e4a63` (5 each in the root and `authority-guest`), Isocosm `d6c02104` (5 each in the root,
  `cosmograph-host` and `shared/wing-integration`); Woodshed follows. Measured against the fork at `ba9a2ae3` and
  Mere `166016cbf`: one `oxiri` (0.3.1) everywhere; `quick-xml` 0.37.5 gone; no Oxigraph crate holds rand 0.9;
  Graphshell's `mere-view --features query` on wasm32 passes; Turnstone's `graphshell-web` passes getrandom and stops
  at the unrelated `cubecl-runtime` 0.12.0-pre.2 import; Cleromancy's `authority-guest` (wasm32-wasip2) passes. Skips
  deleted: `quick-xml@0.37.5` in all five, rand, rand_chacha and rand_core 0.9 in Knot and Isocosm; one added in Knot,
  `quick-xml@0.41.0` through wayland-scanner at its latest. A change to Mere's mark-ik rows fails those consumers'
  next commit until `house patches` is rerun in each.
- 2026-11-14: P8's pins and refusals landed on Mere main (D163, D166, D169), `1fb2f3c3f` to `c1b60c912`, the lane's
  instrument commits left out: `apply_deltas`, `transact_deltas`, `transact_deltas_published`, `transact_operation_published` and
  `transact_live` refuse a change with a refused edit whole; `GraphSession::pin` returns an owned `PinnedView` whose index is built on
  its first `dataset()` read, its drop cost documented as the holder's; `apply_merge` returns `Merged { applied, refused }`. pandect 276,
  mere-kernel 634 and mere 57 pass with `--all-features`, with negative controls for each refusal and the lazy index; evidence in
  `Code/testing/engine-split/p8_pins/`. Main had moved only in docs since the branch point.
- 2026-11-15: D171's fixes landed: Eidetic `b8ad36e` (a directory batch finds a nested key by sorted range), then Mere
  `f5a0d08f1` (a publication's edges and shown bindings through maps built once), `a76d943a2` (writes the head holds left out on
  `write_recorded_graph` and `commit_candidate_with`, the rule that nothing deletes a record the head names in `addressable_graph`'s
  docs) and `982f38123` (preflights refuse without preparing). muniment 186, pandect 244 plus integration and mere-kernel 634 pass,
  each new test failing with its code broken on purpose; pandect re-run against Eidetic `b8ad36e` before landing. On the ThinkPad:
  in-memory publication 470 ms at 10k and 5.9 to 6.3 s at 100k (1,702 s on main), a first directory publication at 10k 31 to 32 s
  (211 s), a republish 1 write of 20,002, one facet changed 3; 15 to 25% above the prototype, with GNOME's indexer busy and D170 now
  under it, not separated. Evidence in `Code/testing/engine-split/publish_fix/`.
- 2026-11-15: the sharing work landed (D164, D167, D168, D170, D174): Eidetic `102c1cd` (periplus's `FacetStore` per node behind
  `Arc` in an rpds hash trie, its bytes pinned by a fixed vector), then Mere `0e3642ef5` to `2fba763e7`, the instrument commits and
  D172's walk left out. Landing Eidetic first broke a fresh resolve of Mere main (pandect's `read_expiring_facet` lacked `Id: Hash`),
  reported from Graphshell and fixed forward in `e7cca2d71`. mere-kernel 634, pandect 288 and mere 57 pass with `--all-features` on a
  fresh resolve, the equivalence test 12/12, both escape tests refusing and failing with the check off. Edits at 100k 29 to 85 ms
  (about 2,030 on main), `to_snapshot_at` about +11% as D174 allows. Evidence in `Code/testing/engine-split/edit_sharing/`.
- 2026-11-15: D173 and D175's collection landed: Eidetic `63741b5` (`Backend::single_owner`, false unless a backend says
  so; true for Directory, redb and Memory, forwarded through `Box` and `&`), then Mere `d9d618b85` (a publication decides its skip
  and deletes from one head read inside its own transaction, on both write paths, only where the backend has one owner) and
  `944175d0e` (the first collecting publication sweeps the publication's own key families once and records `swept`;
  Graphshell's `host-settings` survives). pandect 292 and mere-kernel 634 pass on a fresh resolve, the collection tests' negative
  controls failing as they should; about 45 ms for the decision at 10k and a 3.6 s one-time sweep on the ThinkPad. Before it could
  land, Eidetic `046f014` (eidetic-core 0.0.4) left fresh Mere resolves with two eidetic crates through Dramatis's exact `0.0.3`
  row; on Mark's word Dramatis `0c4d62a` took the lower bound `>=0.0.3, <0.1`. Evidence in `Code/testing/engine-split/collect/`.
- 2026-11-15: D175 and D176's edge-index removal landed: Mere `07b4d15cc` (records list their edges without the snapshot
  index, catalog version 2, version-1 records decoding by their catalog's version, the reader merging copies by pair and restoring
  the snapshot's order) and `b205fdcf4` (an edge only one resident endpoint lists is refused). pandect 297 and mere-kernel 634 pass
  on the committed tree with a fresh resolve, each new test failing with its code broken on purpose. At 10k an insert or undo writes
  2 records (5,809 to 9,578 before) and about 4.05 MB a publication, nearly all the catalog; a fresh reader matched the writer after
  20 of 20 publications. Evidence in `Code/testing/engine-split/edgeless/`. The catalog rewritten per publication is the next
  amplification, not yet assessed.
- 2026-11-15: D177's row lookup landed: Mere `aff7e7649`, the catalog's rows found through an index built once per catalog
  (positions by address, the Surfaces showing each Resource), the footprint taken from the bytes `catalog()` read; no format
  change. pandect 298 and mere-kernel 634 pass on the committed tree, the new test's controls failing. A full open in memory went
  from 59.9 s (median, noisy; the assessment's 32.8 s) to 9.2 s at 100k and 958 to 756 ms at 10k. Evidence in
  `Code/testing/engine-split/catalog_v3/`.
- 2026-11-15: D177 and D178's catalog version 3 landed: Mere `f0b1b2a22` (the five catalog lists as
  content-defined trees under `chunks/<digest>`, the root's digest still the generation, collection reading only the head's changed
  chunks, versions 1 and 2 read and rewritten on the next publication) and `7133c5fdf` (the 64-item target). pandect 303
  and mere-kernel 634 pass at 64 on a fresh resolve. Every generation shifts once at the upgrade. Evidence in
  `Code/testing/engine-split/catalog_v3/`.
- 2026-11-18: landed on Mere main `08f9af8c0`: P8's first probe (`5be5c4efd`, a pinned assertion edit reopened through a fresh
  backend matching session, cursor, v2 digest and every live and history row; its control fails), the contract draft (`f4f392b4d`,
  `50df14eea`, `5d8263b8b`, now `technical_architecture/2026-11-16_engine_workspace_contract.md`) and P6's indexed pattern read
  (`08f9af8c0`, all sixteen binding shapes against filtered quads, its control fails). `mere`, `pandect` and `mere-kernel` pass 993
  with `--all-features` on a fresh resolve and `mere` with `query` checks on wasm (`Code/testing/engine-split/land_1118/`). The
  consolidation's wavicle fold landed on Woodshed main `6873c0e7` (a merge keeping Wavicle's history; 377 tests in `wavicle`,
  `hocket-project` and `woodshed-core`); Wavicle's own repository is not yet archived. P8's probes 2 and 3 wait on the host binding's
  shape, P6's wrapper on D183. Mark, 2026-11-18, on the one-version moves: "Size these moves, sure, but they aren't the immediate
  priority; finishing cutover work is."
- 2026-11-19: plan only, nothing built. A review's five points were folded in at Mark's word: acceptance lines on P6 (a test of
  D183's selector, the JSON-LD HTML manifest row), P7 (a trail made in Turnstone) and P8 (the host side, now Graphshell's
  engine binding plan), and the shared milestone under P8 with D184 to D186. Two open questions were added (where the HTML
  manifest is scored, the finding-to-evidence read).
- 2026-11-20: P8's host binding ruled (D187 to D189) from Graphshell `da3a7812`; Graphshell's engine binding plan E1 and E2 cite
  them. E3 waits on the envelope and the retention bound, E4 on the Resource digest's measurement on the edit path.
- 2026-11-20: Graphshell branch `p8-pinned-host` (`19bd3652`, `1b6b9793`, `548b0e94`, unpushed) shows a pinned view, stamps every
  scene with its engine revision, refuses an intent the engine moved past, and checks that a Graphshell arrangement edit leaves
  every Resource quad (probe 2 and probe 3's content half, each with its controls). Its digest bench found RDFC-1.0 refusing the
  stratum's triple terms and a whole recompute at 2.6 to 3.4 s at 100k; D190 to D193 rule the digest and the stale reply.
- 2026-11-20: E1 and E2 are on Graphshell main (`e145877a`) and the Resource digest on Mere main (`6b4271629`). D193's
  constructor route: `IntentResult::stale` landed in chirograph (Graphshell `8cc8c6bf`) and distillery, dramatis, knot-editor,
  cleromancy and Turnstone build stale replies with it; the field itself (step 3) is next.
- 2026-11-21: the `mere` query CLI another session added as `crates/cli` brought murm's carriers, and 52 duplicates, into
  the engine graph. Mark ruled it rebuilt on the stack in Graphshell's host workspace (Graphshell `2026-11-21_mere_cli_plan.md`,
  D1 to D22); it landed as `host/ports/mere-cli` and left Mere (`0ce1c267b`), so the engine again links no carrier.
- 2026-11-22: D193's step 3 landed. `IntentResult::Stale` carries an optional current engine revision, absent on the wire
  when unset, and Graphshell's `MereHost` names the live one in both stale branches (Graphshell `59f594ae`; its 25 literal
  stale replies now use the constructors). Turnstone's MCP tool reports it in its stale reply (`3e87ce7c`). The pin test
  checks both branches; a chirograph test reads a pre-D193 reply.
- 2026-11-24: P7, D195 and D198 built on branch `trail/event-identity` (`a37784bb4`, unmerged). `Traversal` and
  `PersistedTraversalRecord` carry an `id` minted at record time and `recorded_by`, the write author's asserter IRI, the
  attribution assertions and FrameMember's reifier already use (`Author::asserter_iri`); the journal's
  `ReplayAppendTraversalByIds` carries both and replay restores them. Archives and journal entries written before the
  fields no longer read. `mere`, `mere-kernel`, `pandect` and `mere-facts` pass with `--all-features`; a new test's
  changed-id control fails as it should. Graphshell's `graphshell-rdf-trail` rework (D196, D197, D199) passes its
  round trips against this branch through a local patch and waits on it. Found: the session D200 says neither repository
  has exists as a launch number (`Graph::current_session`, set by Graphshell's `MereHost::with_launch` from the
  persona's `session_count`, stamping `last_session_visited`), the launch-to-exit boundary D200 declined; no code evicts
  traversals, so D196's eviction is shown on an edited snapshot; Graphshell `55988ecb` carried no tests. The session's
  shape (where it lives, the gap setting's home, the id's type, a manual split) is out as a fork.
- 2026-11-24: P7, D202 built on `trail/event-identity` (D203 keeps the attribution as built). A browsing session sits
  beside the launch number: the kernel `Graph` holds the open session and its last traversal time
  (`graph/browsing_session.rs`, 30 minutes by default), `append_traversal` joins it or, after the idle gap or
  `split_browsing_session`, opens a new one under a fresh UUID, and each `Traversal`, its persisted record and the
  journal's `ReplayAppendTraversalByIds` carry `browsing_session`. Replay and snapshot load seed the open session from the
  latest event, so a reopen within the gap continues it; a split with no traversal after it is not kept. pandect's
  `GraphSession::set_browsing_idle_gap_ms` installs the host's gap. `mere`, `mere-kernel` (629), `pandect` and
  `mere-facts` pass with `--all-features`. Graphshell's side (the persona setting, `MereHost::with_browsing_idle_gap_ms`,
  and each event's `browsingSession` in the trail export) waits on this branch landing.
- 2026-11-25: D207 to D229 built and landed. The projection wire is the CBOR envelope on every carrier (Graphshell `a90f7262`,
  `1fc18a9e`; Turnstone `021295ee`, `b1acd959`), with its CDDL schema, vectors and a dev-only `cddl` check, and NDJSON removed.
  The resident's app door frames canonical CBOR at a 256 MiB bound (armillary `530a0c7`, `ec1f543`; Graphshell `5e17db27`,
  `d539226a`/`4671a76b` with D228's BlobRequest), and the JSON-faking harnesses are ported (dramatis `60416e1`, Mere
  `086895633`, Knot `57f726a`). Landing armillary before Graphshell left Graphshell main unable to compile mere-resident (a new
  `FrameError::Cbor` arm) for about 40 minutes. Found: Graphshell `119f848c`'s `saved_views` test fails on Windows before and
  after these changes (os error 123): it hard-codes a `/tmp/mv-<root>.sock` endpoint, not a valid named-pipe name. Not
  verified here: Knot's ported test and graphshell-door's `projection_provider` socket tests, both Unix-only.
- 2026-11-25: D230 to D238 built and landed. Every app-door intent payload is canonical cbor-core, resources keep their
  codecs, and the MCP bridge and Isocosm's VTT table parse typed JSON into each intent's Rust type (Graphshell `2474e3bf`,
  `7d4d5c70`; dramatis `756b748`; Turnstone `dd5e518e`; Cleromancy `ae300de`; Knot `75b3bb4`; Distillery `de5f059`; Isocosm
  `4d81033d`). Isocosm main had been red since Graphshell `1fc18a9e`: `isocosm-genet` still used the removed line codec. The
  same lane ported it (D235), and Isocosm's 53 test targets pass. Isocosm's game gains a typed `submit_game_input` (D237).
  D236's uuid-bearing test case has nothing to test in the VTT vocabulary, which carries no uuid. Its test covers a typed
  positive control, a mistyped payload and an unknown intent. Pre-existing on Windows, the same on each main: `personal_facts`
  and `saved_views` (`/tmp/*.sock` endpoints, os error 123), Distillery's `inference_automatic` and `inference_route`, Cleromancy
  `granted_ambient`, and Knot's `checkpoint_confidentiality`, `composition_retention` and `relation_intake`.
- 2026-11-25: D209's remainder, with D239 and D240, built and landed. ciborium leaves our code apart from coset, graph-kernel's
  dev-only race and chirograph's `cddl` dev-dep (eidetic `9716622`, `e78c967`; dramatis `412f6dc`; woodshed `c06a6355`,
  `09873b1b`; Graphshell `1f994c32`). eidetic packs are byte-identical under cbor-core, across every fixture and 2000 random
  bodies, and `FIXTURE_BLAKE3` holds. Sporran's records and `.hock` manifests from before D209 are refused (D239). Hocket
  hand-offs sign canonical bytes at v3 (D240). The scene and sheet version bytes stay at 1 under D233. eidetic's stale
  `shlex@1.3.0` deny skip had blocked every eidetic commit, and went first. Left, outside this lane: woodshed's
  `block_conformance.rs` passes `--locked` to a nested build, and `ports/hocket/design_docs/PROJECT_DESCRIPTION.md:150`, which
  is maintainer-reserved, still says "CBOR (ciborium)".
- 2026-11-25: Step 1 of the kernel move (D146 assessment §4), Mere additive, landed in five commits: the journal envelope
  (D242, `6595699ba`), the engine's resource store returning its deltas (D243, D250, `07f881125`), the record rules and the
  resource handle index joining the store (D243, `bff43b0f5`), the `SessionGraph` trait with `SessionJournal<G>`,
  `ReplayPoint<G>` and a pandect generic over `G = kernel::graph::Graph` (D241, D244, D249, D251 to D254, `b14f1cba2`), and
  P8's first probe on a dev-only surface with no kernel (D245, `33eda2d73`). Fourteen pandect types take `G`;
  `ProductCodicilV3`, merge and the surface readers stay on the kernel graph. Journal JSON, postcard, rkyv and CBOR, and the
  v1, v2 and chain digests at every prefix, are byte-identical to captures taken before any type changed, with positive
  controls. No consumer changed: Graphshell's resident and cartography tests, Turnstone's `product.rs:2331` test, Knot,
  Cleromancy and Distillery all build and pass against each commit. Red on their own mains and not Mere's: Graphshell's
  `pelt-desktop` test (`HostMutation` has no `target_id`) and Turnstone's root (`TurnOutcome::PageMoved` unmatched), besides
  the Turnstone web and Cleromancy core failures already recorded. The personal-facts rewrite (D246 to D248) waits on its
  side branch for the consumer flips.
- 2026-11-26: Step 2 of the kernel move landed: Graphshell has `incipit-graph` at `host/crates/incipit/graph` (D211), beside
  `mere-kernel` and taken by nothing yet (Graphshell `9e070df7`, `f79dfa97`, `040c570d`). The kernel came with its history by
  D106's method: 265 commits through filter-repo on its five directories and the 42 former paths of the 20 files that moved
  in from the engine, merged as an unrelated history, about +1.1 MiB packed. pandect's `replay_state.rs` is left out, as it
  was copied, not moved. The tree is byte-identical to Mere `0a27ca76a` apart from the manifest, the `lens_dispatch` fixtures
  (D255) and five run commands naming the new package. Its tests match `mere-kernel`'s name for name (582 passed, 4 ignored),
  wire and envelope byte checks included, plus a probe where pandect holds incipit-graph's `Graph` and reopens at the same
  digest while a tampered journal line moves it. wasm32 checks pass, the host workspace check differs from main only by the
  new crate, and `lens_dispatch` fails its checksum under `LENS_MUTATE=1`. Lane 3, the consumer flips, is next.
- 2026-11-26: Step 1b of the kernel move landed in four commits (Mere `90c306276` to `c8d6b0cc3`). Transactions, operations
  and page claims run over any `SessionGraph` through a publication hook and one engine resource write (D257); personal sync
  folds through a host `PersonalFold` (D259); the legacy translation hook is installable (D260); `materialize_snapshot` and
  `profiled_codicil_graph` have `_with` twins. Stored bytes are unchanged (ten fixture encodings, the seeded scenario and a
  session's codicil and log, each comparator catching its positive control). Mere's four crates test 983 passed against
  main's 977, the six new tests running each family on a non-kernel graph, each failing when its code was broken. Every
  consumer root checks and tests as on main; Turnstone web and Cleromancy core fail error for error as unpatched main does.
  The generic facts rewrite (D261) is held on `p8/kernel-move-1b-facts` for D248. Merge (D264) and codicils (D265) remain.
- 2026-11-26: Merge went generic over `MergeGraph: SessionGraph` (D264, Mere `e4e581970`): 15 methods, the kernel's in
  mere-kernel, incipit-graph's due in step 2b. Bytes unchanged; Mere's four crates test 984 passed; a branch merges back
  over the dev-only surface, with a conflict refused and resolved as the control. Every consumer root checks and tests as
  on main, Knot's merge types included. Codicils (D265) wait on eidetic's runtime-schema typed layer (D266).
- 2026-11-26: Codicils went generic through an installed `CodicilHook<G>` (D265, D266): eidetic's typed layer now saves,
  loads and lists with the schema named at runtime (eidetic `72ddbee`, its typed functions calling the new form), and
  Mere's codicil family takes the hook, the kernel's naming its own ids (Mere `b59db1cb0`). Stored bytes are unchanged, a
  kernel codicil saved through the hook matches the typed layer byte for byte, and a codicil saves, lists and opens over the
  dev-only surface through its own hook. Every consumer root, plus eidetic's typed-layer consumers (Distillery, gemot,
  inker), checks and tests as on main. Step 1 of the kernel move is complete apart from the held facts branch (D261); step
  2b, `incipit-session`, is next.
- 2026-11-26: Step 2b of the kernel move landed: Graphshell has `incipit-session` at `host/crates/incipit/session` (D256),
  taken by nothing yet (Graphshell `20bd571e`), and incipit-graph implements `MergeGraph` (D264). It copies pandect's surface
  readers (addressable graph, live graph, memory levels, furnace, image store, snapshot merge and merge rules whole, with 65
  commits of history; access, codicil redaction and compose, the personal-sync fold, `offers_in` and `fork_component_graph`
  as partial copies) and installs incipit's publication, legacy and codicil hooks through `IncipitSessions::new`, whose
  extension traits keep pandect's method names (D267). pandect hands out its backend (D268, Mere `22738956c`). 127 tests
  pass, copied name for name where pandect's reach no privates. Kernel-written stores, journals, codicils (compose included),
  personal-sync projections and a stored `LegacySurfaceV1` receipt open through incipit-session unchanged, each with a tamper
  or wrong-schema control and a mutation check. Mere and Graphshell carry a `constant_time_eq@0.4.2` bans skip as a stopgap
  (Graphshell mod projects D58). Lane 3, the consumer flips, is next.
- 2026-11-27: Lane 3 of the kernel move landed: every consumer's kernel is incipit-graph and its sessions incipit-session's.
  Pushed back to back in 29 seconds (D263, D271): Mere `83357a9d8` (ProductCodicilV3 takes `G`, D254; the facts rewrite,
  D246, D247, D261), Graphshell `f9179e1e` (aliases, D244; the tamper test, D248; the kernel's re-exports retire, D141;
  legacy qualification dropped, D269), Distillery `dfb86e3`, Turnstone `ac0e720b`, Knot `be0ec6e` and Cleromancy `66e7f09`,
  the last two after the `constant_time_eq@0.4.2` stopgap skip (D270). Callers keep pandect's method names (D267) and fold
  through `projection_with(&IncipitFold)` (D268). Checks, tests and warnings match unpatched main root for root; stores,
  journals and codicils written by the old main open unchanged, with tamper controls; `cargo tree -i mere-kernel` reaches
  consumers only through pandect. After landing, each main checks green from git with no patch config and its resolved
  notes were re-recorded. Lane 4, Mere dropping graph-kernel and pandect's kernel copies, is next.
- 2026-11-27: Lane 4's first half landed: Mere `675fd8111` (the engine holds the legacy shapes, the property merge and the
  clock; pandect picks a component part over any graph, D273), Graphshell `e2c49a39` (incipit-session reads frozen
  kernel-written stores, with a flipped byte failing each of the ten, and drops its mere-kernel dev-dependency;
  `fork_component` and `offer_for` are incipit-session's own) and Turnstone `7aadb529` (no `furnace` feature). No drift
  needed porting. From git with no patch config, Graphshell host and Turnstone check clean against the new Mere main and
  incipit-session passes 127 of 127; resolved notes were re-recorded. The graph-kernel deletion waits on lane 4b, which
  ports pandect's and mere-facts' kernel-graph tests onto the dev-only Surface (D272).
- 2026-11-27: Lane 4 landed: graph-kernel is gone. Graphshell `f61ae5c9` carries pandect's 44 tests of the kernel code
  it now holds; then Mere `a5baf7f3f` deleted graph-kernel and pandect's kernel copies (D269's qualification, the
  `KERNEL` hooks, D244's default `G`, the `furnace` feature) and runs pandect's and mere-facts' tests on the unpublished
  `mere-test-surface` (D272, D274): pandect 138 passed and 1 ignored (was 321 and 1), mere-facts 15, incipit-session 171
  (was 127), with 13 break-and-restore controls across the ported tests and every move mapped in
  `testing/engine-split/lane4b_test_map.md`. Mere's workspace is eight crates. From git with no patch config,
  Graphshell host, Turnstone, Knot, Cleromancy and Distillery's athanor check clean against it, `cargo tree -i
  mere-kernel` matches nothing in any root, and resolved notes were re-recorded. mere-kernel 0.0.3 stays on crates.io,
  unyanked. L7 (D215) is next.
- 2026-11-28: L7 (D215) landed in two lanes: the predicate enums gave way to the core pack (Mere b6b4a30d9) and personal
  facts became statements under a dramatis pack (Mere 5f6a522d3, Graphshell 63e28d16); the declared-lens plan's
  Progress has the counts. Lane 4 also moved the kernel graph and session surfaces into Graphshell and removed
  `graph-kernel` from Mere (D269, D274).
- 2026-11-29: P8 closed after current-origin reconciliation and test reruns; see the P8 current-source review and
  compact receipt at `Code/testing/engine-split/p8_closeout/report.md`.
- 2026-12-23: a session can write its checkpoint ahead of the commit that would need one. At 500 pages and 10,000
  visits in Turnstone's browser extension, the checkpoint inside a commit held the page for 180 ms, once per 1,000
  entries. `GraphSession::checkpoint_ahead(rest)` writes it once half the interval has passed and awaits `rest`
  between pieces (64 KB of facets or of hashing, 64 replayed entries), so a host with one thread can draw in between.
  It writes through the same check as any commit, so a session another writer moved is refused. The checkpoint inside
  a commit at the full interval stays for hosts that never call it. `graph.json` and the facets file of a checkpoint
  are compact JSON now, about half the bytes to write and hash; both forms open.
