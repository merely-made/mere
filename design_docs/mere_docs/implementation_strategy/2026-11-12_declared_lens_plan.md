# Declared-lens plan: packs, lenses and the engine's loader

**Date**: 2026-11-12
**Status**: done, 2026-12-22 (written 2026-11-12); L0 done the day it was written: Mark ruled M1 to M9, each on its
recommendation (D1 to D9), and the first reader's R1 to R9 and the conflict readings stand as
argued (D10). L1 (the header and envelope) landed on `eidetic` main `c96bea1` the same day; D11 and D12 followed. L2 (the bodies, the loader and the core pack) landed on `eidetic` main `41ec454` and Mere main `47a2b976a` and `f23d3cb4d` on 2026-11-13 (D13, D14). L3 (the hot-path probe) is done the same day, within D9's bound by D15. L4's shapes loader supplies the second native [page-to-SHACL pass](2026-11-07_engine_split_plan.md#shared-milestone-a-pages-claims-to-a-shacl-finding). The rule loader and evaluator passed the pinned SPARQL 1.2 RL suite on 2026-12-01. A lens can also select the first-party RDFS and OWL 2 RL packs. **L4 is done, 2026-12-22**, with SHACL rules lowered into pack rules and the OWL 2 RL pack scored against the W3C cases. L5, L7 and L8 are done. **L6 is done, 2026-12-22**: every consumer reads `mere.pack/2`, and `mere.pack/v1` is deleted from Eidetic (D52).
**For**: the plan the [linked-data platform lessons brief](../research/2026-11-06_linked_data_platform_lessons_brief.md)
owes. Its Open says of D2: "What remains is the stance doc rewrite ('closed lens' to 'declared
lenses') and a declared-lens plan to carry the work. Neither is written yet." The
[engine split plan](2026-11-07_engine_split_plan.md)'s P6 lists it under Needs ("the declared-lens
plan for the pack format"). Its D143 places it as "a doc lane beside the stages that need no pack,
and its own forks go to Mark (F-M1)".
**Related**: the [standards stance](../technical_architecture/2026-11-12_standards_stance.md)
("vocabularies are packs"), the [data formats brief](../../2026-10-06_data_formats_brief.md), the
[conformance ledger](../testing/2026-11-09_conformance_ledger.md), the
[link model](../technical_architecture/2026-10-15_link_model.md), the
[quad index plan](2026-11-09_quad_index_plan.md), doctrine Stack 2, Stack 3, Stack 8 and Surfaces 3
([doctrine](../../doctrine.md)). The P6 assessment is `Code/testing/engine-split/p6_assessment.md`;
F-M1 there is this plan, and its §4 and §5 give the stage layout and work order this plan fits into.

**Method** (Mark, 2026-11-12): "we need a spec and metrics to evaluate by. If we're implementing an
understood standard we can look at proper references for, that's also good." Every format and
mechanism below names the published spec it follows and the metric that judges it. Where no spec
exists, the plan says so and names the reference designs it compared.

## 1. The rulings this plan carries

Quoted from the lessons brief's Decisions unless marked otherwise.

| Ruling | What it fixes here |
|---|---|
| D2 | "authored TOML vocabulary packs declare predicates, families (workspace ones included), retractability and presentation"; "IRIs are interned to ids when a pack loads"; "today's families and sub-kinds ship as a first-party core pack" |
| D6, D21, D31 | Names are open rows of axes. "behavior dispatches on the axes, never on a name; a row may name a handler by id, which activation verifies". Axes are "observed, not closed": "a pack declaring an unobserved value is accepted and stored" |
| D7 | "a type is a class IRI declared in a pack, with its own axes"; "frame, tile and split become a first-party workbench pack" |
| D8, D11 | "a build step reads the core pack and emits constants for its interned ids"; stored identity is "the UUIDv5 of its IRI, with the pack digest in the version header" |
| D9 | "The IRI is the identity, pack authors write CURIEs against prefixes the pack declares, and a slug is only a display label" |
| D10 | One shared header "in eidetic", carrying "format, a namespaced id, version, SPDX licence and credit; requires and provides, and typed `contributes`; scopes and declared files; `{id, version, digest}` and an optional signature". "It lives beside `mere.pack/v1`, per domain contract C5, so knot reads the core pack without depending on mere's graph crates" |
| D12 (refined by D21) | Families "may name a behavior key"; "overlaps are refused unless settled" |
| D13 | "The core pack goes through the same loader, verification and interning as any pack" |
| D14 | "Scenes carry kinds as IRIs plus the pins of the packs they used" |
| D15, D16 | Knot's predicates stay signed operations, "exportable as packs". "Grantable capabilities are a closed stack list; pack requirements are open IRIs" |
| D20 (its bullets joined) | "signing is over deterministic CBOR of the parsed form, with eidetic's Trusted/Unsigned/Broken verdict; local packs may stay unsigned; a host's policy requires Trusted for anything shared, published or arriving from a peer; the core pack is signed with a release key; eidetic moves from serde_json to CBOR signing" |
| D22 | "Pack digests are multihash over the parsed canonical form, BLAKE3 by default" |
| D24 to D29 | RDFS and OWL 2 RL are admitted, and "every derived fact names its rule in `basis.method`". Derived facts live in a rebuildable local layer "keyed by rule digest and log frontier". "one runtime engine runs the OWL 2 RL ruleset and pack rules in SPARQL 1.2 RL, labeled as a draft". differential-dataflow is gated on a wasm probe |
| D32 | An unobserved value takes "the pack's fallback chain, then the core pack's axis default"; "which defaults the core pack sets is the declared-lens plan's to work out" |
| Engine split P6 (D143 reading) | The thin slice: "load a resource, select a pinned pack, derive one fact, report one shape violation, reopen the same revision with the same results". "Reopen" means "the journal cursor, passed in by the caller". Pack rules are SPARQL 1.2 RL, and "`sh:SPARQLRule` and the SHACL 1.2 inference rules lower into it" |
| Engine split P7 | "the engine carries the terms, their stratum and the axes it observes, and has no behavior for them; the host owns the behavior"; done when "the pack loads through the common loader" and "no engine code names a workspace term" |
| Engine split D14 and receipts F18 | D14 deleted the lens registry; the Open questions add "the pack sense stays with the declared-lens plan". The receipt row: "a lens is a decision bundle over five owners" |
| Data formats rule (F1, F3) | TOML when a person authors; "Identity is never the source text"; CBOR "where bytes cross a trust or ownership boundary", "deterministic, and decoding is strict wherever bytes are signed, content-addressed or validated on the wire" |
| Doctrine Stack 2 | "A product never manufactures keys, grants or trust roots to fill a missing stack configuration" |
| Doctrine Surfaces 3 | "activation verifies the declaration: a mod that registers what it did not declare is refused" |

## 2. What a pack is, and what a lens is

**A term** is a declared name: a predicate, class or family IRI (D9), with one value or one
fallback chain per axis (D6, D21, D31, D32). The axes are those D6 lists: stratum, durability,
retractability, projectability, force contribution, symmetry and presentation class. D26 adds the
derivation axes.

**A pack** is a versioned, content-addressed bundle of declarations, carried under the D10 header.
Its body is one or more of these:
- vocabulary: prefixes and term rows;
- rules: SPARQL 1.2 RL rule sets, or SHACL rules that lower into them;
- shapes: SHACL shapes graphs;
- datasheets;
- referenced parts: wasm components, scripts and assets, which is what `mere.pack/v1` carries today.

**A lens** (a declared lens) is the declared bundle that selects packs and presentation. It holds:
- an ordered list of pack requirements;
- the settlements D12 requires when two packs declare the same name;
- which rule sets and shape sets of the selected packs are active, and over which view;
- the presentation choices per term or class: the presentation-class value, and what a class
  opens into (Surfaces 3, D7).

The engine's stages table calls this the semantic profile: "a versioned user-agent pack plus
admitted vocabulary, shape and rule packs; record what was selected". This plan reads the
user-agent pack as the core pack (D13), much as a browser's user-agent stylesheet sits under page
styles. The loader's output is the profile plus a **selection record**: the lens pin, the resolved
pins and the verdicts.

**Reconciling with F18.** The deleted registry's `LensDefinition` (removed in `4b88b720c`) held:
- `physics: PhysicsProfile`;
- `layout: LayoutMode` and `layout_algorithm_id`;
- `theme: Option<ThemeData>`;
- `filters: Vec<String>`;
- `overlay_descriptor`.

The receipts called that "a decision bundle over five owners" and sent physics to Seiche and theme
to tabard. A declared lens keeps only the decisions the engine owns:
- recognition: which vocabulary is admitted;
- interpretation: which rules and shapes run;
- the presentation class of each term. This is an axis value; how it is drawn is the host's call.

Physics, layout, overlays and theme stay with their owners. A host profile names a lens by its pin
rather than living inside it (fork M2). The old `filters` become the host's selection chain
(lessons §4.5: "saved query or frozen selection, forme arrangement, platen projection, surface").
Whether a lens is itself a pack is fork M1; the rest of this plan assumes the recommendation, a pack
of kind `lens`.

## 3. The pack on the wire

### 3.1 Two forms, one identity

- **Authored form.** A pack is authored as a directory: `pack.toml` holds the header, prefixes and
  term rows, written with CURIEs. `rules/*.rl` holds SPARQL 1.2 RL text, `shapes/*.ttl` holds SHACL
  in Turtle, and `data/*.toml` holds datasheets in Livery's shape. This follows the data formats
  rule: TOML because a person authors it, and "no hand-edited JSON in a pack or config directory".
- **Canonical form.** A pack compiler produces one CBOR document from the parsed authored form. It
  is encoded under RFC 8949 §4.2.1's core deterministic encoding requirements, against a schema
  written in CDDL (RFC 8610). In this form CURIEs are expanded to IRIs, rules are normalized (fork
  M7) and shapes are canonicalized (fork M9). The canonical bytes are what is digested (D22), what
  is signed (D20) and what crosses a boundary. Inside the stack they are stored as the same bytes,
  a muniment blob, so a pack has exactly one encoding of its identity (Conflicts, C6).
- **Strict decoding.** Decode, re-encode deterministically and compare bytes. Unequal bytes are
  refused. This is the data formats rule's "strict wherever bytes are signed, content-addressed or
  validated on the wire". Mere already has the precedent of `p2panda_core::cbor::decode_cbor_strict`
  (`crates/system/pandect/src/personal_sync.rs:26`).
- **Spec and metric.** The specs are RFC 8949 §4.2.1 and RFC 8610. The metrics:
  - byte-identity fixtures: authored, then canonical, then decoded, then re-encoded, all equal;
  - one refusal fixture for each §4.2.1 requirement: a non-shortest integer, an indefinite length,
    unsorted map keys and a duplicate key;
  - a proptest that compiling any permutation of the authored rows yields the same bytes.

  No conformance suite exists for deterministic CBOR. The reference designs compared are COSE's own
  deterministic Sig_structure (RFC 9052 §4.4), CWT (RFC 8392, integer claim keys) and the dCBOR
  Internet-Draft (draft-mcnally-deterministic-cbor; its status was not checked).

### 3.2 The header (D10)

Illustrative CDDL, not final. Fork M3 settles the key style; this sketch uses text keys.

```cddl
pack = {
  "format":      "mere.pack/2",
  "id":          iri,                ; absolute IRI (R4)
  "version":     semver,             ; SemVer 2.0.0
  "kind":        [+ pack-kind],      ; "vocabulary" / "rules" / "shapes" / "lens" / "participant"
  "licence":     tstr,               ; SPDX license expression
  "credit":      [* credit],
  "requires":    [* requirement],    ; C3: packs and environment requirements, typed
  "provides":    [* iri],            ; namespaces whose terms this pack declares
  "contributes": [* contribution],   ; Surfaces 3's typed list
  "scopes":      [* tstr],           ; grants asked for, from the host's closed list (D16)
  "parts":       [* part],           ; declared files
  "body":        body,
}
requirement = { "pack": iri, "version": semver-req, ? "digest": multihash }
            / { "capability": iri }                      ; D16: open requirement IRIs
part = { "name": tstr, "role": tstr, "media": tstr, "digest": multihash, "bytes": uint }
multihash = bstr                                         ; uvarint(code) ++ uvarint(len) ++ digest
```

`{id, version, digest}` is the pin. The digest is taken of the canonical document, so it rides
beside the document: in the envelope, in a requirement, in a selection record. It is never inside
the document.

| Field | Spec | Metric |
|---|---|---|
| `id` | an RFC 3987 IRI. OWL 2's ontology IRI and `owl:versionIRI` (OWL 2 Structural Specification §3) are the RDF reference | an id that is not an absolute IRI is refused (fixture) |
| `version`, `requires.version` | SemVer 2.0.0 (semver.org; a published spec, not a standards body's) | a requirement-resolution table test |
| `licence` | the SPDX license expression syntax (SPDX specification) | parsed and refused if malformed (fixture) |
| `digest` | multihash (an IETF Internet-Draft; labeled by status per D4). BLAKE3 is code 0x1e, SHA-256 is 0x12 (D22) | known-answer digests of fixture packs, under both functions |
| `parts` | no standard. OCI's content descriptor (media type, digest, size) is the reference design copied | a tampered part fails at load (fixture) |

Eidetic already has the multihash type: `HashFn` with BLAKE3 at multicodec `0x1e`
(`eidetic/crates/eidetic-core/src/schema.rs:28-38`). `Hash` holds a function tag and a `[u8; 32]`
digest (`schema.rs:102-104`), and writes `uvarint(code) ++ uvarint(len) ++ digest` (`schema.rs:179-185`).
SHA-256, which D22 also accepts, is one more `HashFn` variant of the same length.

### 3.3 The body, by kind

- **Vocabulary.** The body holds `prefixes`, a CURIE map (W3C CURIE Syntax 1.0, used only in the
  authored form), and `terms`, the rows. Each row holds:
  - `iri`;
  - `kind` (predicate, class or family);
  - `family` (an IRI);
  - `axes`, each an axis IRI mapped to one value IRI or a chain of them, newest first (D32);
  - an optional `handler` id (D21);
  - labels, as `rdfs:label`-style language-tagged strings (D9's slug is a label).

  Axis and value names are IRIs under Mere's existing namespace `https://mere.computer/ns/`
  (`crates/graph/engine/src/model/edge_data.rs:356`), so an unobserved value is still a well-formed
  name that is kept (D31). The persisted relation identity is the UUIDv5 of the IRI (RFC 9562 §5.5,
  the URL namespace). It is derived at load and never stored in the pack. The engine already mints
  UUIDv5 over that namespace (`crates/graph/engine/src/model/resource_content.rs:30`).
- **Rules.** The body holds rule sets. Each carries:
  - its language IRI and dated revision: SPARQL 1.2 RL, a W3C Working Draft (lessons §9: published
    2026-11-05), labeled as a draft (D4, D26);
  - the normalized rule text (fork M7);
  - a per-set rule digest, the key D25 and the P6 reading F-R3 use for the derived layer.

  SHACL rules (`sh:SPARQLRule`, from the 2017 SHACL Advanced Features Working Group Note, and the
  SHACL 1.2 inference rules) can be carried in a shapes graph and lowered at load, in
  `mere::interpret::derive` (D143 F-R9). The RDFS and OWL 2 RL rulesets ship as first-party rules
  packs that a lens switches on (R9). OWL 2 RL is specified as rule tables in OWL 2 Profiles §4.3.
  The first rules lane checked its list rules on 2026-12-22 (L4): `cls-int1` is plain recursion;
  `prp-spo2` and `prp-key` need one engine function that names a list node.
- **Shapes.** The body holds SHACL shapes graphs as RDF. Their canonical form is fork M9; the
  recommendation is RDFC-1.0 canonical N-Quads (W3C Recommendation), computed by the RDFC stage P6
  builds through `oxrdf`'s `rdfc-10` (D143 F-R7).
- **Lens.** The body holds:
  - `select`: requirements, in order;
  - `settle`: pairs of a term IRI and the pack id that wins it;
  - `rules` and `shapes`: which sets are active, and the declared view the shapes run over (stages
    table: "SHACL against a declared view");
  - `entail`: whether RDFS and OWL 2 RL are on;
  - `present`: a term or class IRI with its presentation class and what it opens into.
- **Participant.** The body holds the pack's display `label`. The requested scopes and the part
  inventory are the header's (§3.7).

Inline or referenced: terms, rules and shapes are inline in the canonical body, because the engine
interprets them. Wasm, scripts and assets are referenced parts, held as muniment blobs as `mere.pack/v1`
already does (`eidetic/crates/eidetic-core/src/pack.rs:70-82`). The signature covers each part
through its digest (R6).

### 3.4 Signing (D20)

The rulings fix three things:
- signing is optional for local packs and required to cross a trust boundary;
- the signature is over deterministic CBOR;
- the verdict ladder stays as written in `pack.rs`: `Trusted` when the signature verifies, `Unsigned`
  when none is claimed, and `Broken`, refused, when one is claimed and fails (`pack.rs:107-119`).

They do not fix the container, the algorithm identifier or who counts as an acceptable signer.

Recommended (fork M4): **COSE_Sign1** (RFC 9052 §4.2), detached, over the canonical bytes:
- the protected header carries `alg` = -19, Ed25519 under RFC 9864's fully specified identifiers
  (RFC 9864 is Standards Track, October 2025, and deprecates the polymorphic EdDSA, -8);
- `content type` names `mere.pack/2`;
- `kid` is the signer's `did:key`, which Dramatis' `insigne` parses (D143 F-R8);
- several signatures (an author and a release key, say) are several COSE_Sign1 values;
- in an Eidetic codicil the COSE bytes ride in `TrustEnvelope::signatures` as
  `SignatureRef("cose-sign1:<base64url>")`. Today's binding is "versioned by its prefix"
  (`pack.rs:33-36`), so this needs no schema change.

The libraries are `coset` (Google, Apache-2.0; 0.4.2 per the P6 assessment §3.5) for the
structures, and the family's `ed25519-dalek` 3 through personae's `identity` crate, which Eidetic
already takes as `pack-signing` (`eidetic/crates/eidetic-core/Cargo.toml`). No cryptographic code is
ours, per the security rule as D143 refined it.

Metrics:
- RFC 8032 §7.1's Ed25519 vectors, which are upstream's tests;
- the cose-wg Examples repository's EdDSA Sign1 cases, if they are vendored (fork M4; not checked
  by me);
- negative tests of our own: each header field tampered, a part digest swapped, a wrong `kid`, an
  `alg` other than -19, a payload swapped. Each must be `Broken`. A foreign binding stays `Unsigned`,
  as `pack.rs:322-324` already tests;
- measured verify cost for the core pack, recorded.

**Trusted is not accepted.** `pack.rs:29-31` says "`Trusted` means *the signature verifies* —
nothing more". D20's "a host's policy requires Trusted" names no signer. Who counts as acceptable,
including the core pack's release key and where it lives, is fork M5 (Conflicts, C5).

### 3.5 Pinning and dependencies

- **A pin** is `{id, version, digest}`. The lessons brief's §8 survey found isocosm's
  `PackPin {id, version, hash}` and woodshed's `PackIdentity {id, version, digest}` already in this
  shape. I did not re-read those two repositories.
- **A requirement** names a pack id and a version requirement (fork M6; the recommendation is a
  lower bound, as the family's Cargo rows have under D139). The digests the loader resolved go into
  the selection record. Scenes carry those pins (D14), and the derived layer and validation reports
  key on them with the cursor (F-R3).
- **Resolution rules**, each refused with a typed diagnostic:
  - a dependency cycle;
  - two versions of one pack id in a single lens. This is the stack's own posture:
    `multiple-versions = "deny"`;
  - a requirement no available pack satisfies;
  - a name declared by two packs with different rows that the lens does not settle (D12);
  - `Broken` at any origin;
  - `Unsigned` or an unaccepted signer where the origin crosses trust (D20, M5).
- **Spec and metric.** Pack resolution has no standard. The reference designs compared:
  - Cargo's SemVer resolver, and the family's own lower-bound rows plus resolved notes (D139);
  - OCI image manifests, where digests are the authority and tags are advisory;
  - The Update Framework (TUF) specification, for signed metadata and rollback refusal;
  - OWL 2's `owl:imports`, which imports by IRI and has no version requirement.

  The metrics are golden selection records, a proptest that resolution ignores input order, and one
  refusal fixture per rule above. A pack-format row joins the ledger, which already allows "pack
  version" rows (ledger line 5), scored by these fixtures. No W3C suite exists for it.

### 3.6 How rules and shapes are checked when a pack loads

- **Rules.** Each rule set is parsed by the rule-level parser over `spargebra` that lessons D26
  costs, then checked for well-formedness and stratification. It is handed on keyed by its rule
  digest. The first assessment counted 243 entries. The 2026-12-01 gate pins W3C Data Shapes
  `e79670afeeff` and checks 212 syntax, 59 well-formedness and 21 stratification entries at load.
  The evaluator compares the graphs for 66 evaluation cases, four additional cases and five examples. The lowered SHACL
  rules score against `shacl12-inference-rules` (42 `sht:Infer`, 6 Validate).
- **Shapes.** A pack's shapes graph is first validated against SHACL's own shapes for shapes graphs
  (SHACL, the appendix "SHACL Shapes to Validate Shapes Graphs"). This runs through the SHACL crate
  beside `mere` (D143), so a malformed shapes pack is refused with a report rather than
  half-applied. Validation of data is the SHACL rows' job (SHACL 1.2 core 162 and sparql 98; SHACL
  1.0 as a second row).
- **Bound work** (Stack 8). The loader carries limits on pack bytes, term count and rule count, and
  RDFC-1.0 runs on `mere-rdfc` with its budgets on Hash N-Degree Quads calls and permutations (D11;
  a blank-node count cannot refuse the poison clique). `test074c` is the negative control. Each limit is a typed refusal, never a hang.

### 3.7 Migrating from `mere.pack/v1`

The check the P6 assessment asked for, at Eidetic `origin/main` `1371574`, confirms that
`eidetic/crates/eidetic-core/src/pack.rs` (326 lines) is not D10's header:
- `PackManifest` holds `name`, `version`, `author` (a hex Ed25519 key), `requested_scopes` and
  `parts` (`pack.rs:85-99`), under the schema id `"mere.pack/v1"` (`pack.rs:48`);
- it has no namespaced id, no licence or credit, no requires or provides, no `contributes` and no
  digest pin;
- its canonical bytes are `serde_json::to_vec` (`pack.rs:121-125`);
- its binding is `personae:ed25519:<pub>:<sig>` (`pack.rs:50-52, 130-138`).

`v1` is live in three repositories:
- Graphshell's authority guest verifies it (`graphshell/host/ports/mere-resident/src/authority_guest.rs:39, 326-332`);
- Turnstone's capsule applets review it, and its pages check it again in the browser
  (`ports/graphshell/src/capsule_applet.rs`, `web/applets/verify.mjs`), which this list missed until L6;
- Turnstone's blocks port builds it in its tests and an example (`turnstone/ports/graphshell/blocks/src/main.rs:426-447`, inside `mod tests`; `examples/render_view.rs:14`);
- Woodshed's notation crate builds and verifies it (`woodshed/crates/woodshed-notation/tests/block_conformance.rs:10, 59`),
  read at Woodshed `origin/main`;
- Graphshell's moot examples and Cleromancy's divination guest helper build it, also missed until L6.

The authority guest's wire is `SignedPack` decoded with `serde_json`, and its pack address is
BLAKE3 over those JSON bytes (`authority_guest.rs:327, 330`). That is a source-text identity, which
the data formats rule forbids.

The mapping:

| v1 | v2 |
|---|---|
| `name` | a label; `id` is new and becomes an IRI |
| `version` | `version` (SemVer) |
| `author` | the COSE `kid`, as a `did:key` |
| `requested_scopes` | `scopes` |
| `parts` | `parts` (`role`; `ManifestId` becomes a multihash; `bytes`) |
| `canonical_bytes` | the canonical CBOR |

The kind is `participant`. Stored approvals survive: the guest's `Pin` keys on the author key and
the component's BLAKE3 (`authority_guest.rs:267-283`), not on the pack's bytes. The recommendation
(R3) converts the three consumers in lockstep and deletes v1, per DOC_POLICY §3, unless the
conversion lane finds stored v1 packs in real user data.

## 4. The loader's contract in the engine

The module is `mere::profile`, the stage "Load a semantic profile". It sits beside `profile::vocab`,
which is all `crates/graph/engine/src/profile.rs` holds today. That file's doc comment is stale (P6
assessment §1): the predicate registry moved to `crates/graph/engine/src/model/predicate_registry.rs`.

| Module | Job |
|---|---|
| `profile::pack` | the Mere bodies (vocabulary, rules, shapes, lens), parsed from the authored TOML or the canonical CBOR through `eidetic::pack`'s header and codec |
| `profile::resolve` | requirements to pins, with the refusals of §3.5 |
| `profile::intern` | IRIs to dense ids and UUIDv5 identities; axis rows as the observed enums plus a carrier (D31); the fallback chain, then the core default (D32) |
| `profile::lens` | settlements, active sets, presentation choices; the selection record |
| `profile::load` | the entry point below |
| `profile/core/` | the core pack's authored TOML, embedded (D13); `build.rs` emits the id constants (D8) |

The contract is illustrative, not compile-ready:

```rust
pub fn load(lens: PackRef, store: &dyn PackSource, policy: &TrustPolicy, limits: &Limits)
    -> Result<Profile, LoadRefusal>;

pub struct Profile {
    pub selection: SelectionRecord,   // lens pin, resolved pins in order, verdicts
    pub terms: TermTable,             // dense id -> axis row; IRI <-> id; UUIDv5
    pub rules: Vec<RuleSet>,          // keyed by rule digest, for interpret::derive
    pub shapes: Vec<ShapeSet>,        // canonical graphs, for the SHACL crate beside mere
    pub diagnostics: Vec<Diagnostic>, // accepted-with-notes: unobserved values, inactive sets
}
```

The steps, in order:
1. Strict decode.
2. Digest, compared with the pin.
3. COSE verification to a verdict, then policy.
4. Resolution.
5. Declare-and-verify. The header's `contributes` and `provides` must match the body, the Surfaces 3
   rule. Every row needs every axis or a chain. Handler ids are verified (D21). Rules must parse and
   stratify, and shapes must pass SHACL-SHACL.
6. Interning.
7. Hand-off.

The loader does no I/O. `PackSource` is the caller's: the embedded core, a local store or bytes the
host fetched. P5 L6b's gate, no HTTP client in `cargo tree -p mere`, holds. Diagnostics are typed
data returned to the caller (engine-split D26: "engine stages return typed results as data"); domain
policy decides what to do with them.

**Where each piece lives** (fork R1 settles the vocabulary types):

| Piece | Home |
|---|---|
| Header, pin, requirement, part; canonical CBOR codec and strict decode; multihash digest; COSE sign and verify; verdict | Eidetic, the `eidetic` crate (`eidetic/crates/eidetic-core`), module `eidetic::pack`, beside v1 as D10 rules. The Eidetic squish audit already says "D10's pack header splits out of `PackManifest` in `eidetic::pack`" (engine split Open questions). Nothing here goes into chartulary, so none of its pending successors (`periplus`, `hodograph`, `quadstore`, `fieldbook`; Mark, 2026-11-12) is touched. The split's mapping is not recorded at either repository's `origin/main`, so this is unverified |
| The vocabulary and lens body data types, axis values as IRIs, with no engine enums | `eidetic::pack` too, under R1, so Knot reads the core pack without the engine (D10, C5) |
| Resolution, interning, axis enums, lowering, the selection record, the embedded core pack | `mere::profile` |
| Rule evaluation; derived-layer placement | `mere::interpret::derive` (D143). If F-M4's one-index design wins, the quad index changes, and by name that is the pending `quadstore`, inferred from the name only |
| Shapes evaluation | the SHACL crate beside `mere` (D143) |
| Fetching packs, storing them as blobs, install review and grants for `scopes`, the signer-acceptance UI, lens choice, host profiles (physics presets, theme, layout), Graphshell's experience pack (P7) and the workbench pack (D7) | the host, Graphshell |
| The pack tool (`build`, `sign`, `verify`) | an example binary in `eidetic` first (R7); signing keys come from custody (Dramatis), never minted by the tool (Stack 2) |

**How P6 and P7 consume it.**
- P6's thin slice: "select a pinned pack" is `load` over a fixture lens whose resolved pins are
  checked against a golden selection record. "derive one fact" takes `Profile.rules`, and "report
  one shape violation" takes `Profile.shapes`. "Reopen ... with the same results" compares the
  selection record and the results at the same cursor.
- P7: Graphshell's experience pack (traversal, arrangement, containment-as-layout) loads through
  this loader. Its terms are rows whose axes the engine observes, and its behavior keys are host
  handlers (D21). P7's last done-condition, "no engine code names a workspace term", is met when the
  three workspace arms leave `crates/graph/engine/src/model/predicate_registry.rs:76-81` and
  `RelationKind`'s `Traversal` and `Arrangement` variants (`crates/graph/engine/src/model/edge_taxonomy.rs:387-395`).
  Today 22 non-test lines across two engine files name them.

## 5. Phases

No time estimates. Each phase lists what it needs.

### L0. Rulings
Forks M1 to M9 go to Mark as cards, and R1 to R9 to the first reader.
- Done when: each answer is recorded under Decisions as `declared-lens D<n>`, in answer order, in
  the words given, with its outcome. The plan and DOC_README are amended the same turn. The lessons
  brief's Open and engine split P6's Needs line link here.

### L1. Header and envelope in Eidetic
`eidetic::pack` gains `PackHeader`, `Pin`, `Requirement`, `Part`, the canonical codec, strict decode,
the digest (with SHA-256 added to `HashFn`), COSE_Sign1 sign and verify, and the verdict. It lands
in Eidetic first.
- Needs: M3, M4, M5 (for the policy type); R4.
- Done when:
  - the CDDL schema is in the repository, and the §3.1 byte-identity and refusal fixtures pass;
  - the §3.4 negative signature tests pass, along with the Sign1 vectors if M4 vendors them;
  - `cargo check -p eidetic --no-default-features --features pack-signing --target wasm32-unknown-unknown`
    passes;
  - encode, decode and verify costs for a 1,000-term fixture are recorded in the receipt file.
- Done, 2026-11-12 (`eidetic` `c96bea1`): each condition met; the evidence is in the receipt file,
  "L1, the header and envelope".

### L2. Bodies, loader and core pack (no rules or shapes yet)
Covers the vocabulary and lens bodies, `mere::profile::{pack, resolve, intern, lens, load}`, the core
pack in TOML with build-generated constants, and the selection record.
- Needs: L1; M1, M6; R1, R2, R5.
- Done when:
  - the core pack loads through `load` on native and wasm;
  - the pack-derived strata reproduce `built_in_relation_stratum` for every `RelationKind`. That is,
    the existing test `all_recognized_kinds_match_the_settled_placement_table` passes against the
    pack (`crates/graph/engine/src/model/predicate_registry.rs:108`);
  - every id the engine references exists in the core pack (D8's activation check);
  - the §3.5 golden and refusal fixtures pass, and the pack-format ledger row exists with results;
  - `cargo tree -p mere` gains only `eidetic`'s substrate and its dependencies, and they are listed,
    with no HTTP client;
  - boot parse cost is recorded.

### L3. The hot-path probe (lessons Open, D6)
"Dispatch on interned ids over the surface graph at frame rate is unmeasured. The declared-lens plan
carries a probe with both controls before the enums go."
- Needs: L2; M8.
- Done when: axis-row lookup by dense id is measured against today's enum match at 10k and 100k
  edges, headless, the way P5 measured the engine's frame share. The positive control is the enum
  match; the negative control is an empty loop. The result is within M8's threshold, or it comes
  back as a fork. No enum is removed before this lands.

### L4. Rules and shapes in packs
Rule sets parse, stratify and hand off by digest; shapes are canonicalized and checked by SHACL-SHACL;
the first-party RDFS and OWL 2 RL rules packs are written.

The shape-only loader uses the existing pack resolver and exposes the exact selection record and each
active set's graph and declaring pin through `mere_shacl::load_shape_profile`. A `body.shapes` map
keys each inline set by an absolute IRI under the pack's `provides` namespaces. Each value is the
RDFC-1.0 SHA-256 canonical N-Quads text of one default graph. The root lens names the active set IRIs.
The loader refuses an unresolved or multiply declared set, an RDF 1.2 triple term, a named graph,
and an exhausted RDFC budget. It checks admitted sets by the syntax rules of SHACL 1.2 Core and
returns the RDF report for a violation. A warning, such as the one for an empty `sh:in`, refuses
nothing. The rules are in `crates/graph/shacl/assets/shacl12-shacl.ttl`, which is made from W3C's
draft of SHACL-SHACL (2026-12-24; the frozen one for SHACL 1.0 refused right shapes of 1.2). Shape
imports, and entailment regimes other than SHACL's rules, are refused in this offline path.

`mere_shacl::load_local_shape_pack` takes bare canonical bytes for a lens with its shapes, selected
explicitly by the host's user. It resolves with the embedded core alone. The host can retain those
bytes next to the selection record and active set IRI and compare the record after re-admission.
The `shape_pack` example writes an admitted fixture pack from synthetic Turtle for the native pass.

A mixed local lens resolves its rules and shapes together. Each rule set carries its absolute IRI,
dated language revision, text and digest. Admission checks the digest, the rule budget and the
selected pack pin. The evaluator materializes the held default graph with grounded supporting
quads. All [292 admission cases](../../../support/receipts/sparql-rl-admission-20261201.md) and
[75 evaluation cases](../../../support/receipts/p6-sparql-rl-evaluation-20261201.md) passed.

Setting `entail.rdfs` selects the embedded RDFS 0.1.0 pack and records its exact pin.
The evaluator applies its 17 named rules and 45 axioms to the held default graph.
The W3C RDF 1.1 manifest supplied seven positive and five negative graph-entailment
cases in this profile. All twelve passed. [Profile and exclusions](../../../support/receipts/p6-rdfs-pack-20261201.md)

Setting `entail.owl2-rl` selects the embedded OWL 2 RL 0.1.0 pack (2026-12-22). It carries the
tables of OWL 2 Profiles §4.3 as named SPARQL 1.2 RL rules, and each rule outside the list
plumbing has a test with a control that removes its premise (`crates/graph/engine/tests/owl2rl_pack.rs`).
- **List rules.** `cls-int1` walks its list by plain recursion. `prp-spo2` and `prp-key` carry a
  start, an end and a list position, and the draft makes any rule with a variable triple term in its
  head run once, so it cannot recurse. The engine supplies `urn:mere:sparql-rl:working:name`, which
  names a list node, and the rules use that name as a predicate. Chains and keys of any length work.
  Their lists are read from the held graph.
- **Working triples.** A triple whose predicate is under `urn:mere:sparql-rl:working:` lives only
  during evaluation. Held triples under that prefix are ignored and derived ones are never returned.
- **Inconsistency.** A table row that concludes `false` derives
  `?x <https://mere.computer/packs/owl2-rl#violates> <rule>`, with its premises as support. Nothing
  else follows from it (D51).
- **Left out.** `eq-ref` is not materialized, since it states that every term equals itself; the
  violations it feeds have rules of their own. `dt-type2`, `dt-eq` and `dt-diff` conclude on literal
  subjects, which RDF does not hold; two different values under a functional or max-one property are
  reported as a violation instead. `dt-not-type` covers every datatype of the profile
  (`mere::values::Datatypes::OWL2_RL`, since 2026-12-24; before, 23 of its 31).
- **With RDFS.** A lens that turns on both gets two rule sets, each with its own digest and closure.

The lane also corrected the evaluator: `=` in a rule filter compared literals by term, so `41` and
`41.0` differed. It now compares by value. Rule matching uses subject and object indexes.

**SHACL rules** (D142, 2026-12-22). `mere::rules::shacl::lower` turns the inference rules of a shapes
graph into SPARQL 1.2 RL text and admits it, so one evaluator runs both. A shape set whose
`sh:entailment` names `sh:RulesEntailment` or one of its rule sets loads with its lowered rules
(`PackedShape::rules`), and the host derives from them before it validates.
- Alternatives in a query become one rule each. Repeated paths, focus nodes and conditions become
  generated rules over working triples.
- SHACL runs layers in order and a rule set here is stratified by what its rules read. A set is
  admitted only where both readings must agree (`shacl/order.rs`), and is otherwise refused with
  the reason. A failure SHACL itself requires is a separate error.
- Refused: `sh:expectedPredicate`, `sh:tempTriple`, OPTIONAL, MINUS, VALUES, LIMIT, aggregates, rules
  that create nodes without `sh:runOnce`, rules that read the absence of what they infer, and the
  targets, conditions and node expressions that `shape.rs` and `expression.rs` do not name.
- W3C `shacl12-inference-rules`: the [ledger row](../testing/2026-11-09_conformance_ledger.md#rows).

- Needs: L2; M7, M9; P6's RDFC, SHACL and derive lanes (P6 assessment §5, L2, L4 and L5).
- Done when:
  - the pinned `sparql-rl` syntax, well-formedness and stratification groups score at load;
  - the evaluation groups and `shacl12-inference-rules` score through derive;
  - a shapes pack round-trips byte-identical;
  - the poison cases are refused by the Hash N-Degree Quads call budget (D11; a blank-node count cannot refuse `test074c`).

### L5. The thin slice's pack step
- Needs: L2, and L4 for the derive and shape steps.
- Done when: P6's thin-slice test selects its pack through `load` and compares selection records at
  reopen. P6 owns the test; this plan owns the step.
- Passed 2026-12-01. The directory-backed journal test re-admitted the retained local pack and
  compared the canonical selection, rule digest, grounded support and SHACL report at the saved
  cursor. [P6 reopen receipt](../../../support/receipts/p6-rule-reopen-20261201.md)

### L6. Migration off v1
Graphshell's authority guest, Turnstone's blocks and Woodshed's notation move to the `participant`
kind, and v1 is deleted.
- Needs: L1; R3.
- Done when: the three consumers' tests pass on v2; the authority guest addresses packs by canonical
  digest; a stored `Pin` still compares `Agree` after conversion; `PACK_SCHEMA` (`mere.pack/v1`) no
  longer appears at Eidetic `origin/main`.
- Passed 2026-12-22. A signed participant pack travels as one `mere.signed-pack/1` file (D52).
  Eidetic `0c489ab` added it; Graphshell `037b8a26`, Turnstone `6b435244`, Woodshed `393bdddb` and
  Cleromancy `3c0f939` moved; Eidetic `8df7e27` deleted v1. See Progress.

### L7. The core pack replaces the predicate enums
This is the debt D6 and D8 name. The steps, as ruled at its assessment (D16 to D27,
`Code/testing/engine-split/l7_assessment.md`):
- `SemanticSubKind`, `EdgeFamily` and the other family enums give way to the generated constants
  and axis rows; consumers write by IRI and match on generated ids (D20), and the traversal and
  arrangement types leave the engine for incipit-graph (D22);
- new writes store a relation as the UUIDv5 of its IRI with the core pack's digest in the version
  header (the session manifest and pandect's records, D32), and the IRI text too when the predicate
  is not a core term (D28); the enum-named
  stored fields stop being written, triggers included, and old entries still replay (D17, D31);
  stored bytes need not be preserved, and digests over unchanged history move once (D30);
- the labels users see are pack data, a label, an inverse and a distinct short label per row,
  with core defaults for undeclared predicates (D29, D33, D39, D43);
  triggers are workspace-pack classes (D34); alignment is schema triples in a vocabulary body
  (D35); app relation enums go (D36) and app-minted predicates are constants until L8 (D37);
- the core profile is process-wide (D23); each mere's predicate declarations stay resource records
  (types in the engine, graph half in incipit-graph, engine-split D213) and compile into a local
  pack at session open (D24);
- personal facts become statements under a dramatis pack in mere-facts, one typed literal per
  field, exported as every resource literal is, with predicates the pack must declare, D147's
  digest still v1 and no reader for the old facets (D25, D26, D46 to D50).

- Needs: L3 passing, L2.
- Done when:
  - no engine code matches on a predicate enum outside the generated constants;
  - a replay test reopens a pre-migration journal with identical held assertions (D18: a Mere
    fixture written before any type change; relations only, the facts lane by D25);
  - the conformance rows hold.

### L8. P7's pack
- Needs: L2; P7 in the engine split plan.
- Done when: P7's own three done-conditions hold. This plan supplies the loader and the workbench
  pack shape (D7).

## 6. Mechanisms, specs and metrics

| Mechanism | Spec | Metric |
|---|---|---|
| Authored form | TOML 1.0 (toml.io); data formats rule | parse fixtures; the "no hand-edited JSON in a pack directory" check |
| Canonical form | RFC 8949 §4.2.1; RFC 8610 CDDL | byte-identity, refusal and permutation fixtures (§3.1) |
| Pack id, term identity | RFC 3987 IRIs; W3C CURIE Syntax 1.0; RFC 9562 UUIDv5 | IRI refusal fixtures; UUIDv5 known answers |
| Version, requirements | SemVer 2.0.0 | resolution table tests |
| Digest | multihash Internet-Draft; BLAKE3 0x1e, SHA-256 0x12 | known-answer digests under both |
| Signature | RFC 9052 COSE_Sign1; RFC 9864 alg -19; RFC 8032 Ed25519 | upstream vectors; Sign1 vectors (M4); our negative tests |
| Licence | SPDX license expressions | malformed-expression fixtures |
| Rules | SPARQL 1.2 RL (W3C Working Draft, labeled); SHACL-AF Note and SHACL 1.2 inference rules (lowered) | `sparql-rl` (292 admission, 75 evaluation at `e79670afeeff`), `shacl12-inference-rules` (48) |
| Entailment | RDF 1.1 Semantics (RDFS); OWL 2 Profiles §4.3 (RL) | rdf-mt RDFS rows; the OWL 2 RL conformance cases (vendored under F-M5) |
| Shapes | SHACL 1.2 Core and SPARQL; SHACL-SHACL | `shacl12` core 162, sparql 98; a wrong shape for each syntax rule |
| Shapes canonical form | RDFC-1.0 | `rdf-canon` (P6's row); round-trip fixture |
| Resolution, overlaps, lens | none; Cargo, OCI, TUF and `owl:imports` compared | golden selection records; refusal fixtures; an order-independence proptest |
| Hot-path dispatch | none | L3's probe with both controls, against M8 |

## 7. Forks

### Mark's

**M1. Is a lens a pack?**
Evidence:
- D10's header already carries requires, digest and signature, and D14's scenes carry pack pins;
- a lens of kind `lens` gets identity, signing, pinning and loading at no extra cost;
- the deleted `LensDefinition` was a separate record type, and it bundled five owners' decisions.

Options:
- (a) **A pack of kind `lens`, with the same header and loader** (recommended);
- (b) a separate lens record with its own digest and signature;
- (c) no lens object: the host passes a pack list and the engine records it.

**M2. Do host sections ride in the lens?**
Evidence: F18 asked "Engine pack (declared-lens plan) vs host presentation profile". D14 deleted the
registry and kept "the pack sense" here. D10 lets "each product's manifest embed [the header] and
keep its own sections".

Options:
- (a) **A separate host profile, itself a pack, that pins a lens; physics, theme and layout live
  there, and the engine never decodes them** (recommended);
- (b) host sections inside the lens as opaque typed sections the engine passes through;
- (c) no shared host profile, each host keeping its own settings.

**M3. The canonical encoding.**
Evidence: D20 says "deterministic CBOR" but names no profile. The data formats rule wants CBOR
"readable without our schema", which favors text keys. CWT and COSE headers use integer keys.

Options:
- (a) **RFC 8949 §4.2.1 core deterministic encoding, text keys, no tags, no floats in
  identity-bearing fields, CDDL schema, strict decode by re-encode** (recommended);
- (b) the same with integer keys, CWT-style: smaller, but unreadable without the schema;
- (c) the dCBOR Internet-Draft's stricter profile, whose status is unchecked.

**M4. The signature container.**
Evidence: §3.4. Today's binding is a string of our own over JSON (`pack.rs:50-52`). COSE is the IETF
standard for CBOR signatures, and `coset` is maintained.

Options:
- (a) **COSE_Sign1, detached, `alg` -19, `kid` a `did:key`, carried as a `cose-sign1:` binding; the
  cose-wg Sign1 examples vendored under `Code/crates` as the vector suite** (recommended);
- (b) keep the string binding with a new prefix over the CBOR bytes: no standard, the smallest change;
- (c) a VC Data Integrity proof (eddsa-rdfc-2022) over an RDF rendering of the pack: a standard,
  but it makes every pack RDF-canonicalized and depends on P6's verifier.

**M5. Signer acceptance and the release key.**
Evidence: `Trusted` means only that the signature verifies (`pack.rs:29-31`). D20 requires Trusted
to cross trust but names no signer. D20 has the core pack "signed with a release key". Stack 2 bars
a product from manufacturing trust roots. The authority guest already binds an author key per
domain and compares across devices (`authority_guest.rs:267-283, 295-306`).

Options:
- (a) **The release key is held in custody (Dramatis), its public key built into the engine as the
  one built-in accepted signer; any other signer is accepted per pack id by the host's install
  review, which binds the author key the way the authority guest's `Pin` does** (recommended);
- (b) a host-configured trust list only, with no built-in key;
- (c) any Trusted verdict suffices, reading D20 literally.

**M6. How packs require each other.**
Evidence: Code/CLAUDE.md, under D139: "version requirements are lower bounds, never `=x.y.z`", with
the resolved versions kept as notes. D14 and P6's thin slice need exact pins for reproducibility.

Options:
- (a) **lower-bound SemVer requirements in packs; the resolved digests recorded in the selection
  record, which scenes and the derived layer carry** (recommended; it mirrors D139);
- (b) exact digest pins in `requires`: reproducible, but every update to a dependency forces dependents to re-sign;
- (c) both allowed, with a digest optional on a requirement.

**M7. The canonical form of a rule (the rule digest D25 keys on).**
Evidence: "Identity is never the source text". No standard canonical SPARQL serialization exists.
`spargebra` prints its algebra back as SPARQL.

Options:
- (a) **the rule re-serialized from its parsed form by our printer, as UTF-8 text inside the CBOR**
  (recommended);
- (b) our own CBOR encoding of the rule's syntax tree;
- (c) the normalized source text, which breaks the rule.

**M8. The hot-path threshold (L3).** This is a quantity. Evidence: the P5 fold kept every row
"within 1.5%"; the frame budget itself is P8's (D4, D141).

Options:
- (a) **within 5% of the engine's headless frame share at 100k** (recommended);
- (b) within 1.5%, P5's noise band;
- (c) within 10%.

**M9. The canonical form of a shapes graph.**
Evidence: SHACL graphs are full of blank nodes (property shapes, RDF lists). RDFC-1.0 is a
Recommendation, already in the tree, but exponential in the worst case and without RDF 1.2 triple
terms (P6 assessment §3.3). Skolemizing (RDF 1.1 Concepts §3.5's `/.well-known/genid/`) still
needs a canonical labeling to be deterministic.

Options:
- (a) **RDFC-1.0 canonical N-Quads under the loader's blank-node limit; triple terms refused in
  shapes packs until RDFC supports them** (recommended);
- (b) skolemize at compile time with RDFC-assigned labels, so loads need no RDFC (the cost moves to
  authoring);
- (c) carry Turtle text and use RDFC only for the digest.

The pack id's form is not a Mark fork: D9 already rules that identity is an IRI, so it is R4.

### The first reader's

| Fork | Decision argued | Evidence |
|---|---|---|
| R1. Where the vocabulary and lens body types live | In `eidetic::pack` beside the header, as plain data with axis values as IRIs. Interpretation stays in `mere::profile` | D10's reason: "so knot reads the core pack without depending on mere's graph crates". `mere` is now the engine crate, so a body type there would make Knot depend on the engine |
| R2. The core pack's axis defaults (D32) | stratum `Resource`; durability retained until compaction; retractability by the asserter only; projectable; no force contribution; directed; presentation class generic; not derived | Today's fallback is `Resource` (`predicate_registry.rs:97-99`; `predicate_declarations.rs:136-137`). The link model: withdrawal "is allowed to the asserter, per the predicate's retractability", and the record "remains until compaction". Lessons §5: "generic fallback rendering" |
| R3. v1's retirement | Convert the three consumers in lockstep and delete v1 (§3.7) | DOC_POLICY §3: no shims "unless they are needed for real user data". Approvals key on the component and author, not on pack bytes |
| R4. The pack id | An absolute IRI | D9; OWL 2's ontology IRI; scenes already carry IRIs (D14) |
| R5. Module names | `mere::profile::{pack, resolve, intern, lens, load}`, with the core pack under `profile/core/` | The P6 assessment §4 places the loader in `profile`; D141 F3 creates modules only when they have code |
| R6. Inline or referenced | Terms, rules and shapes inline; wasm, scripts and assets referenced by digest | `pack.rs:70-82` already references parts; the engine must interpret the inline kinds |
| R7. The pack tool's home | An example binary in `eidetic`; keys from custody | Stack 2; the tool needs the header crate and nothing of the engine |
| R8. The diagnostics shape | A typed enum with location (pack id, file, term IRI), returned as data | engine-split D26; F-R10 keeps SHACL's own report as RDF |
| R9. RDFS and OWL 2 RL | Ship as first-party rules packs in SPARQL 1.2 RL, switched by the lens's `entail` | D26: one engine for "the OWL 2 RL ruleset and pack rules"; D29's native evaluators are per axis, not per ruleset |

## 8. Conflicts

**C1. Where physics presets went.** The engine split's Open questions: "F18 is closed by D14: the
lens registry is deleted, the physics presets go with the canvas, and the pack sense stays with the
declared-lens plan." The receipt row: "physics tuning to Seiche", and F18 itself: "its physics
tuning belongs to Seiche either way". The canvas is the host's, not Seiche's.
- Reading: D14 deleted the code, so the host canvas holds presets and Seiche supplies the
  integration. Either way physics is outside the lens (M2).

**C2. The core pack's native keys against P7.** D12: "the core pack names native keys for
Traversal and Arrangement" (refined by D21 to "may name"). P7: "Traversal, arrangement and
containment-as-layout become Graphshell's pack over the engine ... and has no behavior for them".
D7 also places "frame, tile and split" in "a first-party workbench pack".
- Reading: P7 is newer and more specific. The core pack does not carry the workspace terms;
  Graphshell's pack does, with host handlers.

**C3. What D10's `requires` means.** D10: "requires and provides, and typed `contributes`". D16:
"What a pack needs from its environment is an open set named by IRI". Pack-to-pack dependencies
appear in no ruling, yet the thin slice and D14 need them.
- Reading (§3.2): `requires` is typed, holding either a pack requirement or a capability IRI.
  `scopes` holds grant requests from D16's closed list.

**C4. Pins against the lock posture.** Code/CLAUDE.md: "Stop pinning. Stop hand pinning. Stop
editing locks." (2026-11-09), with requirements as "lower bounds, never `=x.y.z`". On the other
side: P6's "select a pinned pack", D14's "IRIs + pack pins" and D10's `{id, version, digest}`.
- Reading: build resolution and data identity are different things. M6 (a) gives packs lower-bound
  requirements, with resolved digests recorded beside them. That is the git-note pattern, applied to
  a selection record.

**C5. Trusted against acceptance.** `pack.rs:29-31`: "`Trusted` means *the signature verifies* —
nothing more". D20: "a host's policy requires Trusted for anything shared, published or arriving
from a peer". Taken together, a pack signed by any key crosses trust. This is a gap rather than a
contradiction, and M5 fills it.

**C6. Postcard inside the stack against CBOR identity.** The data formats rule: "postcard for bytes
that stay inside the stack: storage, snapshots, hashes". D20 and D22: signing and digest over
deterministic CBOR.
- Reading: a pack's identity is its CBOR, because a pack crosses trust. Storing those bytes is not
  a second encoding. Derived caches the engine keeps, such as an interned table, are postcard behind
  `mere-framing`'s header.

**C7. A loader in the engine, a body Knot can read.** D10 puts the header in Eidetic so Knot avoids
Mere's graph crates. The stages table puts the "pack loader new" in the engine, and D143's order
has the engine build it. These agree under R1's reading: the data types are in Eidetic, and
interpretation is in `mere::profile`. If R1 is overturned, this becomes a real conflict.

**Code against a ruling (not a ruling conflict).** The authority guest addresses packs by BLAKE3
over their JSON bytes (`authority_guest.rs:327`), against "Identity is never the source text". L6
removes it.

## Decisions

- **D1. A lens is a pack of kind `lens` (Mark, 2026-11-12):** M1. Ruling: "A pack of kind lens (Recommended)". A lens carries D10's header and goes through the same loader as every pack, so it gets identity, signing, pinning and loading with no record type of its own; the core pack is the user-agent lens. Outcome: new.

  Links: area The stack · draws on linked-data-platform-lessons D2, linked-data-platform-lessons D10 · plans engine-split P6 · summary A declared lens is a pack of kind lens, with the shared header and loader.

- **D2. Physics, theme and layout live in a host profile that pins a lens (Mark, 2026-11-12):** M2. Ruling: "Host profile pins a lens (Recommended)". The host profile is itself a pack; the engine never decodes it. This settles F18's "engine pack vs host presentation profile" and the plan's C1: physics is outside the lens whichever owner holds its presets. Outcome: new.

  Links: area The stack · draws on linked-data-platform-lessons D2, linked-data-platform-lessons D10, engine-split D14 · plans engine-split P6 · summary A host-profile pack carries physics, theme and layout and pins a lens; the engine never reads it.

- **D3. The release key is the one built-in signer; others are accepted per pack by install review (Mark, 2026-11-12):** M5. Ruling: "Release key + install review (Recommended)". The release key is held in custody (Dramatis) and its public key is built into the engine; any other signer is accepted per pack id through the host's install review, which pins the author key the way the authority guest's `Pin` does. This fills the gap between `pack.rs`'s "`Trusted` means *the signature verifies* — nothing more" and D20's "requires Trusted" (C5). Outcome: refines linked-data-platform-lessons D20.

  Links: area The stack · draws on linked-data-platform-lessons D20 · plans engine-split P6 · summary Only the custody-held release key is trusted by default; any other pack signer is accepted per pack at install review.

- **D4. Packs require each other by lower bound, and the resolved digests are recorded (Mark, 2026-11-12):** M6. Ruling: "Lower bounds + recorded digests (Recommended)". A pack's requirements are lower-bound SemVer; the exact digests a load resolved go into a selection record that scenes and the derived layer carry, the git-note pattern of D139 applied to data. This reconciles "stop pinning" with "select a pinned pack" (C4) and makes D10's `requires` typed, a pack requirement or a capability IRI (C3). Outcome: applies engine-split D139.

  Links: area The stack · draws on engine-split D139, linked-data-platform-lessons D10, linked-data-platform-lessons D16 · plans engine-split P6 · summary Pack requirements are lower bounds; the digests a load resolved are recorded in a selection record.

- **D5. A pack's canonical bytes are RFC 8949 §4.2.1 deterministic CBOR with text keys (Mark, 2026-11-12):** M3. Ruling: "§4.2.1, text keys (Recommended)". Core deterministic encoding, text keys, no tags, no floats in identity-bearing fields, a CDDL schema (RFC 8610), and strict decoding by re-encoding and comparing bytes. Metric: byte-identity round trips and strict-decode refusals. Outcome: refines linked-data-platform-lessons D20.

  Links: area The stack · draws on linked-data-platform-lessons D20 · plans engine-split P6 · summary Packs are canonical RFC 8949 deterministic CBOR with text keys and a CDDL schema, decoded strictly.

- **D6. Packs are signed with a detached COSE_Sign1 (Mark, 2026-11-12):** M4. Ruling: "COSE_Sign1 (Recommended)". RFC 9052 COSE_Sign1, detached, algorithm -19 (Ed25519, RFC 9864), `kid` a `did:key`, built on `coset` and the family's `ed25519-dalek` 3, carried in eidetic's trust envelope as a `cose-sign1:` binding; the cose-wg Sign1 examples are vendored under `Code/crates` as its vector suite. Outcome: refines linked-data-platform-lessons D20.

  Links: area The stack · draws on linked-data-platform-lessons D20 · plans engine-split P6 · summary Pack signatures are detached COSE_Sign1 with Ed25519, judged against the cose-wg examples.

- **D7. A rule's canonical form is its parsed form printed back (Mark, 2026-11-12):** M7. Ruling: "Re-serialized parsed form (Recommended)". The rule is parsed and printed with `spargebra`'s printer, and that UTF-8 text inside the CBOR is what the rule digest (lessons D25) covers. A printer change across `spargebra` versions moves digests and costs a derived-layer rebuild, which is accepted because that layer is always rebuildable. Outcome: applies linked-data-platform-lessons D25.

  Links: area The stack · draws on linked-data-platform-lessons D25, engine-split D143 · plans engine-split P6 · summary Rule digests cover the rule as spargebra prints its parsed form.

- **D8. A shapes graph's canonical form is RDFC-1.0 under a blank-node limit (Mark, 2026-11-12):** M9. Ruling: "RDFC-1.0 with a limit (Recommended)". Canonical N-Quads by RDFC-1.0 (`oxrdf`'s `rdfc-10`, engine-split D143 F-R7), under the loader's blank-node limit; RDF 1.2 triple terms are refused in shapes packs until RDFC supports them. Metric: the `rdf-canon` suite. Outcome: applies engine-split D143.

  Links: area The stack · draws on engine-split D143 · plans engine-split P6 · summary Shapes-graph digests are RDFC-1.0 canonical N-Quads, with a blank-node limit and no triple terms yet.

- **D9. The pack path may cost up to 5% of the headless frame share (Mark, 2026-11-12):** M8, a quantity. Ruling: "Within 5% (Recommended)", against 1.5% (P5's noise band) and 10%. L3's probe compares the enum path and the pack path in one run at 100k nodes; the core pack replaces the predicate enums only within that bound. Outcome: new.

  Links: area The stack · draws on engine-split D141 · plans engine-split P6 · summary Pack-driven predicate lookup may cost at most 5% of the engine's headless frame share at 100k nodes.

- **D10. The first reader's forks and the conflict readings (first reader, 2026-11-12, listed to Mark):** Decided as argued in Forks, "The first reader's": R1, the body types live in `eidetic::pack` beside the header, so Knot reads the core pack without the engine (which also settles C7); R2, the core pack's axis defaults; R3, the three v1 consumers convert in lockstep and v1 is deleted; R4, a pack id is an absolute IRI; R5, the loader's modules are `mere::profile::{pack, resolve, intern, lens, load}`; R6, terms, rules and shapes inline, wasm, scripts and assets by digest; R7, the pack tool starts as an example binary in eidetic with keys from custody; R8, diagnostics are a typed enum with a location; R9, RDFS and OWL 2 RL ship as first-party rules packs. The conflict readings stand as written in Conflicts: C2 (the workspace terms go to Graphshell's pack, not the core pack, since P7 is newer and more specific) and C6 (a pack's identity is its CBOR; engine-side caches are postcard behind `mere-framing`). Eidetic's chartulary split landed after the plan was read (Eidetic `33e0c9a`: `periplus`, `hodograph`, `quadstore`, `fieldbook`); the plan puts nothing in those crates, so the split does not move it. Outcome: refines linked-data-platform-lessons D10, D12, D20; applies engine-split D143.

  Links: area The stack · draws on linked-data-platform-lessons D10, linked-data-platform-lessons D12, linked-data-platform-lessons D20, engine-split D143 · plans engine-split P6 · summary The pack body types live in eidetic::pack, the loader in mere::profile, RDFS and OWL RL ship as rules packs, and v1 is converted in lockstep and deleted.

- **D11. RDFC-1.0's poison limit is a carried patch on the more compliant implementation, with nothing sent upstream (Mark, 2026-11-12):** engine split P6 L2 found that `oxrdf` 0.3.5's `rdfc-10` passes the `rdf-canon` suite's 64 eval and 21 map tests but has no work limit: the poison test `test074c`, a 10-node blank-node clique, ran past 2 CPU-minutes, and calling `oxrdf` directly does the same. A blank-node count cannot refuse it, since positive inputs reach 19 blank nodes, so D8's "under the loader's blank-node limit" does not hold. The spec's own mitigation is a budget on calls to Hash N-Degree Quads. Asked whether to patch and offer the patch upstream: "Dude. My priority is not bothering upstreams with fixes generated by ai. Patch, but presume I'm gonna say no; it's just a pita for overworked people. Why would i add to their suffering." (Oxigraph's CONTRIBUTING.md, read afterwards, asks contributors for "significant added value beyond the tool's output" and an issue before significant work.) The patch turned out larger than a counter: `oxrdf`'s RDFC code is about 760 lines over its private interner (about 570 more), while zkp-ld's `rdf-canon` 0.15.3 already has the call limit but sits on `oxrdf` 0.2 and `sha2` 0.10. Asked which to carry: "Take and improve the more spec compliant of the two on the whole (beyond this one feature)". So the two are compared against the whole RDFC-1.0 spec (`Code/testing/engine-split/rdfc_comparison.md`), the winner is carried as a crate of our own with provenance and its licence, improved where the spec says (the call budget, the dependency versions, any gap found), and judged by the `rdf-canon` suite including its negative test. D8's mechanism becomes the call budget; its canonical form stands. Outcome: refines declared-lens D8.

  Links: area The stack · draws on declared-lens D8, engine-split D143 · plans engine-split P6 · summary RDFC-1.0 runs on whichever of oxrdf's and rdf-canon's implementations is more spec compliant, carried and improved by us with the spec's call budget; nothing goes upstream.

- **D12. The header's format details left open by the plan (first reader, 2026-11-12, listed to Mark):** the L1 lane fixed six details where the plan's CDDL was illustrative, each free to change while no `mere.pack/2` pack exists: `credit` is a list of attribution lines in the author's order; a contribution is `{kind, id}` with `kind` one of the four in Surfaces 3 (presentation, pane-adapter, pane, servitor); `body` has one entry per declared kind, holding plain data with no floats, tags or null and integers within int64, with typed bodies left to L2; `host-profile` is a sixth kind, since D2 makes the host profile a pack; a requirement carries no digest and its `version` is a bare SemVer lower bound (D4); set-valued arrays are sorted by their encoded bytes and refuse duplicates, while `credit` keeps its order. Also decided there: `kid`, `alg` and the content type `mere.pack/2` sit in the protected header; the envelope is tagged (18) and untagged ones are refused; any `crit` is refused; every claimed signature must verify; a local pack signed by an unaccepted signer is admitted as Local; the release key is a field on `TrustPolicy`, and eidetic holds no key. Outcome: refines declared-lens D5, D6.

  Links: area The stack · draws on declared-lens D2, declared-lens D4, declared-lens D5, declared-lens D6 · plans engine-split P6 · summary The mere.pack/2 header fixes credit order, contribution kinds, plain-data bodies, a host-profile kind and sorted sets, with kid and alg protected and untagged or crit envelopes refused.

- **D13. L2's workspace terms, where the core pack compiles, and its body details (first reader, 2026-11-13, listed to Mark):** the L2 lane found that two done-conditions collide with D10's C2 reading. `all_recognized_kinds_match_the_settled_placement_table` (`predicate_registry.rs:108`) asserts all 44 sub-kinds, the three Arrangement ones among them, and D8's activation check would demand the three arrangement IRIs in `relation_kind.rs`; C2 keeps Traversal, Arrangement and containment-as-layout out of the core pack, and Traversal has no predicate IRI at all. Decided: the core pack carries the 41 other predicates, `taggedWith` and the family IRIs, and no workspace terms; the parity test and the activation check load the core pack with a test-only workspace pack, standing in for Graphshell's P7 pack, through a fixture lens, and the activation check states two sets (engine IRIs in the core pack, workspace IRIs in the stand-in). Traversal gets a minted IRI in the stand-in only. Containment-as-layout names no `RelationKind`, so the seven containment sub-kinds stay in the core pack. Second: the authored-TOML compiler sits behind an Eidetic feature, `pack-authoring`, which Mere's `build.rs` takes as a build-dependency to compile `profile/core/*.toml`, embed the canonical bytes and emit D8's id constants; at run time `load` takes canonical bytes only, so the core pack goes the same path as any other pack (D13 of the lessons brief is the user-agent pack) and compiling at boot would have added six crates (`toml` and its parser, writer, datetime, `serde_spanned`, `winnow`). Format details, free to change while no `mere.pack/2` pack exists: a bare requirement version matches as Cargo's caret does, SemVer-compatible at or above, with the highest match chosen, which is how the family's lower-bound Cargo rows read under D139 (a plain `>=` could never trigger the two-versions refusal); the core pack is always the base layer, of kinds vocabulary and lens, resolved first and pinned first; the canonical vocabulary body drops `prefixes` and expands CURIEs, and a row is `iri`, `kind`, optional `family` and `handler`, `axes` (axis IRI to a chain of value IRIs, newest first, a single value a chain of one) and `labels` (language tag to text); R2's defaults sit in a `defaults` map honoured only in the core pack, and an unobserved value walks its chain, then takes the core default, with an `UnobservedValue` diagnostic; the lens body is `select` (ordered requirements), `settle` (a set of term and pack), `rules` and `shapes` (sets of IRIs, carried and not interpreted until L4, with a diagnostic when not empty), `entail` (`rdfs` and `owl2-rl` booleans) and `present` (term, class, optional opens); `load` takes the `TrustPolicy` from its caller, and the core pack is admitted as Local, unsigned; the order-independence proptest shuffles the order the source offers packs, not `select`, and pins are recorded in topological order with ties broken by id. Measured at the lane's checkpoint: the `eidetic` row (default features off, `pack-signing`) adds 32 crates to `cargo tree -p mere` on native and on wasm32, no HTTP client, and `cargo deny --workspace --all-features check bans` passes with no new skip. Outcome: applies declared-lens D10 (C2, R1, R7); refines declared-lens D4, D12.

  Links: area The stack · draws on declared-lens D4, declared-lens D8, declared-lens D10, declared-lens D12 · plans engine-split P6 · summary The core pack leaves the workspace terms to a stand-in pack in L2's tests, compiles at build time behind eidetic's pack-authoring feature, and matches requirements as Cargo's caret does.

- **D14. The loader's default limits are 4 MiB a pack, 64 packs and 100,000 terms (Mark, 2026-11-13):** a quantity the L2 lane set in `Limits::default()` and returned as a fork. Ruling: "Keep 4 MiB/64/100k (Recommended)", against 1 MiB, 32 packs and 20,000 terms, and against no default (every caller passes its limits). The scale: the core pack is 11 KB with 46 terms; L1's 1,000-term pack is 0.83 MB and now strict-decodes in about 96 ms because typed bodies are checked (22 ms in L1), so the default holds it five times over. Each limit stays a typed refusal (Stack 8). Outcome: new.

  Links: area The stack · draws on declared-lens D13 · plans engine-split P6 · summary The pack loader refuses past 4 MiB a pack, 64 packs or 100,000 terms by default.

- **D15. D9's denominator is the steady two-hop frame, and the migration builds a flat dense table (Mark and the first reader, 2026-11-13):** L3's probe measured the enum match against dense-id axis rows over 10k and 100k edges with both controls (receipts, "L3"). On a column mixing all 46 kinds the pack path is faster, because the enum's match mispredicts (about 5.2 ns an edge against 0.4 ns); its worst case is +44.9 us per frame at 100k, a uniform column read through a per-edge call. D9 says "the headless frame share at 100k" and names no frame. As a share of each: the steady two-hop frame (45.0 ms) 0.10%; the frame after one edit (1.2 to 1.3 s) 0.0036%; the steady point read (0.0103 ms) 436%, though that frame reads no edge's kind. Mark, asked which frame: "Steady two-hop (Recommended)", against the after-edit frame and re-modelling the frame first. So L3 passes D9 and the core pack may replace the predicate enums in L7. The first reader's reading on the form, since every form measured passes (the loader's `TermTable` 0.0466 ms, a flat table 0.0385 ms, a flat table behind a crate-boundary call 0.1078 ms, all at 100k mixed): the migration builds a flat table of the observed axes at load, indexed by the dense id, with the family interned to a dense id too. Outcome: refines declared-lens D9.

  Links: area The stack · draws on declared-lens D9, declared-lens D13 · plans engine-split P6 · summary L3 passes: the pack path costs at most 0.10% of the steady two-hop frame at 100k, and the migration reads a flat dense-id table.

- **D16. A stored relation's identity is the UUIDv5 of its IRI, as lessons D11 ruled (Mark, 2026-11-27):** L7's assessment (`Code/testing/engine-split/l7_assessment.md`, F1) found canonical assertion records storing the predicate IRI as text (`persistence_edge.rs:176`; all seven in Graphshell's frozen journal) and offered keeping that text, missing lessons D11. Mark: "you have to do the uuid for logsync, no? you're presenting it like any of these can do it, what's the point of uuid if so". Lessons D11 had ruled "UUIDv5 of the IRI (Recommended)": the resource keys' scheme, 16 bytes, stable across pack versions, with lessons D8's pack digest in the version header. So new writes store the UUIDv5 of the predicate IRI and each journal and snapshot header carries the core pack's digest; the generated dense ids, which renumber when a core term is added, are never stored. Outcome: applies linked-data-platform-lessons D8 and D11.

  Links: area The stack · draws on linked-data-platform-lessons D8, linked-data-platform-lessons D11 · plans engine-split P8 · summary Stored relation identity is the UUIDv5 of the predicate IRI, with the core pack's digest in the version header; dense ids are never stored.

- **D17. Enum-named stored fields stop being written; old data is still read (Mark, 2026-11-27):** F2. `families`, `recognized_sub_kind`, the legacy sidecars, `PersistedNavigationTrigger`, Graphshell's surface journal entries (embedding `EdgeAssertion`, `RelationSelector`, `NavigationTrigger`) and pandect's signed sync events store enum variant names, and the v2 journal digest hashes them (`muniment/src/journal/digest.rs:135-138`). "New writes IRI-only, old read", and, asked mid-round, "stored bytes don't need preserving for a prototype!": new entries are written in the identity of D16 and old entries still replay through readers that map the stored names to IRIs. Stored history stays, and digests recomputed over it move once (D30); new entries differ; the snapshot schema bumps. Graphshell's byte-pinning wire fixtures are regenerated where a shape changes. Against frozen legacy wire types that keep every byte, and against rewriting stored data on open. Outcome: refines lessons D8's "migrated by replay".

  Links: area The stack · draws on linked-data-platform-lessons D8, declared-lens D16 · plans engine-split P8 · summary New writes drop the enum-named fields and old entries still read; stored bytes need not be preserved in a prototype.

- **D18. The replay test reopens a new Mere fixture (Mark, 2026-11-27):** F9. Mere has no frozen journal of its own; Graphshell's wire fixtures and incipit-session's stores were written by the old kernel. "New Mere fixture first (Recommended)": L7's first lane has today's engine write a journal and a sync record before any type changes, and "identical" means the same held assertions (pair, statement id, predicate IRI, scope, basis, times, withdrawal). Against reusing Graphshell's fixtures, and both. Outcome: applies L7's done-condition.

  Links: area The stack · draws on declared-lens D17 · plans engine-split P8 · summary L7's replay test reopens a journal and sync record today's engine writes before any type changes, and compares held assertions.

- **D19. Graphshell's hidden-relation view state moves to IRIs (Mark, 2026-11-27):** F13. `HiddenRelationRecord.relation_tag: u32` (`incipit/src/view.rs:64-73`) stores the family byte shifted left 24 plus the sub-kind ordinal, and legacy migration keys on it; nothing computes it once the enums go. "Move view state to IRIs": view state stores the IRI, old tags are read once and rewritten. Against a frozen tag table in incipit, and against the engine keeping the ordinal table. Outcome: applies D17.

  Links: area The stack · draws on declared-lens D17 · plans engine-split P8 · summary Graphshell's hidden relations store IRIs; old ordinal tags are read once.

- **D20. Consumers write by IRI and match on generated ids (Mark, 2026-11-27):** F3. Graphshell (95 production lines), Turnstone (28) and Cleromancy (66) build `EdgeAssertion`s from the enums, and Graphshell's cartography, roster and placement code match on them; an IRI-keyed write path exists (`SemanticStatementSpec`). "Generated ids + IRI constants only (Recommended)": consumers write by IRI and match on the core pack's generated ids, families and axis rows, and first-party code keeps no predicate enum. Against a host-side UI vocabulary in Graphshell, and against an engine names module. Outcome: applies linked-data-platform-lessons D8.

  Links: area The stack · draws on linked-data-platform-lessons D8 · plans engine-split P8 · summary No first-party predicate enum survives: consumers write by IRI and match on the core pack's generated ids and axis rows.

- **D21. "No engine code matches" means the Mere workspace (Mark, 2026-11-27):** F4. incipit-graph is Graphshell's (engine-split D211); pandect has 21 production lines on the sync wire; engine-split D145 read "the engine" in P8 as the Mere workspace. "The Mere workspace (Recommended)": the engine, pandect, catchment, mere-facts, ontology and shacl, with D17's old-name readers counted as conversion, not matching; Graphshell is held to D20 but not to the grep. Against the `mere` crate alone and against adding incipit-graph and incipit-session. Outcome: applies engine-split D145.

  Links: area The stack · draws on engine-split D145, engine-split D211, declared-lens D20 · plans engine-split P8 · summary L7's no-enum check covers the Mere workspace; old-name readers are conversion.

- **D22. The workspace types leave the engine in L7 (Mark, 2026-11-27):** F5. Engine-split D212 has traversal and arrangement "leave the engine through L7"; about 135 engine lines in 9 files name workspace terms (the lens plan said 22 in 2), `EdgePayload` holds traversal data and `PersistedEdge` carries surface fields for both strata. "Split them out in L7 (Recommended)": the engine's payload and persisted edge keep assertions only and incipit-graph owns its surface edge record, traversal and arrangement; stored shapes change under D17, and old ones still read. Against moving the runtime enums only, and against deferring to L8. Outcome: applies engine-split D212.

  Links: area The stack · draws on engine-split D212, declared-lens D17 · plans engine-split P8 · summary Traversal and arrangement leave the engine in L7; incipit-graph owns the surface edge record.

- **D23. The core profile is process-wide; each mere's declarations layer per session (Mark, 2026-11-27):** F6. No session, graph or store holds a `Profile`; placement routing calls `built_in_predicate_stratum` on every assert (`assertion_write.rs:136, 216`); D14 has scenes carry pins and D15 wants a flat table built at load. "Process-wide core, per-session declarations (Recommended)": a core profile built once from the embedded pack serves the built-ins, a mere's declarations layer per session from its stored records, there is no API change at open, and a per-session lens pin comes when P6 or P7 first needs a non-core lens. Against every session holding its Profile now. Outcome: applies D14 and D15.

  Links: area The stack · draws on declared-lens D14, declared-lens D15 · plans engine-split P8 · summary One core profile per process with D15's flat table; per-mere declarations layer at session open.

- **D24. Predicate declarations stay resource records and compile to a local pack at open (Mark, 2026-11-27):** F7. They are JSON facets (`semantic.predicate-declarations/v1`, `predicate_declarations.rs:18-37`), merged one by one by pandect's merge rules and replicated as resource records; engine-split D213 has them "become pack data under L7", lessons §5 "a local pack, read in the same record shape". "Records stay, compiled to a pack at open (Recommended)": at open the engine compiles them into an in-memory local vocabulary pack layered after core, refusing conflicting declarations as unsettled overlaps. Against storing them as a `mere.pack/2` blob, and both. Outcome: applies engine-split D213.

  Links: area The stack · draws on engine-split D213, declared-lens D23 · plans engine-split P8 · summary Declarations keep merging as resource records and compile into a local pack at open.

- **D25. Personal facts become statements under a dramatis pack (Mark, 2026-11-27):** F8. Associations are IRI to IRI; birth and contact facts are literals (`birth.rs:306-321`); the resource graph exports neither literals nor facets (`projection.rs:258-288`), and D147's digest covers exported quads only. "Dramatis pack, literals for declared terms (Recommended)": associations become resource edges, birth and contact fields literal statements on the record's IRI, the resource graph exports literals for declared terms only, and D147's resource digest goes to v2. Against exporting every literal and against associations alone. Outcome: applies engine-split D247.

  Links: area The stack · draws on engine-split D247, engine-split D147 · plans engine-split P8 · summary Facts are statements under a dramatis vocabulary pack, literals exported for declared terms only, and the resource digest moves to v2.

- **D26. Old facet-stored facts are a clean break (Mark, 2026-11-27):** mere-facts' three facets on `mere://personal-facts/...` IRIs. "Clean break, as D246 (Recommended)": old facet records are not read once facts are statements. Against reading them once and rewriting on open. Outcome: applies engine-split D246.

  Links: area The stack · draws on engine-split D246, declared-lens D25 · plans engine-split P8 · summary Facts stored as facets before L7 are not read afterwards.

- **D27. L7's smaller forks take the recommendations, and the stale L7 text is read against newer rulings (Mark, 2026-11-27):** Under Mark's "i'll accept the recommendations unless there are significant forks". (1) The `mere.pack/2` row keeps its parity half: the 44-row placement table, with Traversal and the open predicate, is frozen as test data once `built_in_relation_stratum` goes. (2) `profile::vocab::alignment`'s CiTO and PROV rows become `owl:equivalentProperty` and `rdfs:subPropertyOf` declarations in a first-party alignment pack beside `mere-ontology`'s citation pack. (3) `RelationDurability` goes; the encoder reads the pack's durability axis. Readings: L7's "stays in the kernel until P8 moves it" is stale, the kernel being gone (engine-split D213, D274); with D17 "migrates by journal replay" is old entries replaying through readers, checked by D18's test; lessons §5's rkyv migration no longer describes user data, since no production path writes rkyv; "identical held assertions" holds for relations only, so the facts lane is checked by D25's statements and D147 v2. Outcome: applies D9, D15, D17.

  Links: area The stack · draws on declared-lens D9, declared-lens D15, declared-lens D17 · plans engine-split P8 · summary The pack row keeps a frozen parity table, alignment becomes pack rows, RelationDurability gives way to the durability axis, and L7's stale kernel wording is read against D213.

- **D28. A record carries its predicate's UUIDv5, and the IRI too when the predicate is not a core term (Mark, 2026-11-27):** L7 lane 1, F-A. A UUIDv5 cannot be reversed: the 41 core predicates resolve through the core pack the header pins (D16), but undeclared predicates (JSON-LD ingest, `urn:` predicates) and a mere's own declarations (D24) would lose their IRI. "UUID, plus IRI if not core (Recommended)": every record and sync event carries the UUIDv5, the identity sync and comparison use, and also the IRI text when its predicate is not a term of the pinned core pack, so each reads on its own. Against a per-journal UUID-to-IRI dictionary, against open predicates as resource records keyed by the same UUID (graph-semantics ruling 6; a relation could sync before its predicate's record), and against both on every record. Outcome: refines D16.

  Links: area The stack · draws on declared-lens D16, declared-lens D24, linked-data-platform-lessons D11 · plans engine-split P8 · summary Records carry the predicate's UUIDv5 always and its IRI only when the pinned core pack lacks the term.

- **D29. The labels users see come from the packs, inverse labels included, in L7 (Mark, 2026-11-27):** L7 lane 1, F-C. The lane moved family labels to the pack but left id-keyed tables in Graphshell (`incipit/src/roster.rs`, "Cites"; `incipit/src/navigation.rs`, "Cites" and "Cited by"), the host-side UI vocabulary D20 ruled against; the packs' labels were slugs ("same-entity-as") and a row had no inverse label. "Pack labels + inverse, now (Recommended)": pack labels become display text ("Cites", "File system", "Same entity as"), a row gains an optional language-tagged inverse label ("Cited by") in Eidetic's pack body (free to change while no `mere.pack/2` pack ships, D13), and Graphshell reads both, keeping no label table. Against forward labels from the pack with inverse phrasing left in Graphshell, and against keeping the tables until P7 or L8. Outcome: applies D20.

  Links: area The stack · draws on declared-lens D20, declared-lens D13 · plans engine-split P8 · summary Display and inverse labels are pack data in L7; Graphshell holds no label table.

- **D30. Digests over unchanged history move once (Mark, 2026-11-27):** L7 lane 1, F-D. D17's option said old digests would not change, but muniment's v2 journal digest re-encodes each entry before hashing (engine-split D148's evidence), so dropping the enum-named fields moves the digest of unchanged history once: stored checkpoints no longer match their journal and are replayed past once, D148 revision names change once, and Graphshell's three D268 "writes the same bytes" pins fail. Nothing is released and no peer holds these digests. "Accept the one-time move (Recommended)": old history replays under new digests, checkpoints are rewritten at the next open, and the three pins are re-pinned against what the kernel's frozen stores produce read back and re-saved today. Against digesting entries as stored, a muniment change that would keep the raw bytes. Outcome: refines D17.

  Links: area The stack · draws on declared-lens D17, engine-split D148, engine-split D268 · plans engine-split P8 · summary The v2 journal digest of unchanged history moves once under L7; checkpoints replay past once and write pins are re-pinned.

- **D31. L7 lane 1's smaller forks take the recommendations (Mark, 2026-11-27):** Under Mark's "i'll accept the recommendations unless there are significant forks". (1) F-E: a legacy translation receipt's checksum covers its payload as stored, not re-encoded through today's types; re-encoding refused every receipt written before L7 that holds an edge, and a refused receipt makes the session fail to open (`pandect/src/graph_session.rs:945`), against D17's "old read". (2) F-B: navigation triggers are minted as `https://mere.computer/ns/trigger#<kebab>` in Graphshell's workspace pack in L7, since D17 names `PersistedNavigationTrigger` among the fields new writes drop; new writes store the trigger IRI, and old names still read. (3) D27's alignment pack is embedded in the engine beside the core pack: the engine writes alignment quads into every export (`formats/serialize.rs:48`) and cannot read `mere-ontology`, which sits above it. (4) The lane's own: an old record's `recognized_sub_kind` hint is ignored; `set_semantic_predicate(None)` withdraws only held statements with undeclared predicates; a retraction by selector names an assertion id when it targets the semantic family or a core semantic predicate; the local declarations pack is `https://mere.computer/packs/declarations` and Graphshell's `https://mere.computer/packs/workspace`; a relation term is a family plus an optional id; an unknown old tag reads as `urn:mere:relation-tag:0x…`; frozen links carry no traversal (D22); old postcard and rkyv captured deltas, test fixtures only, no longer decode. Outcome: applies D17, D22, D27.

  Links: area The stack · draws on declared-lens D17, declared-lens D22, declared-lens D27 · plans engine-split P8 · summary Receipts checksum their stored payload, triggers get workspace-pack IRIs in L7, the alignment pack is embedded in the engine, and the lane's smaller choices stand.

- **D32. The core pack's digest lives in the session manifest and pandect's own records (Mark, 2026-11-28):** L7 lane 1's second report. Records now carry the predicate's UUIDv5 and, off core, its IRI (D28); lessons D8 put the pack digest "in the version header" without naming which. "Manifest + pandect's records (Recommended)": the session manifest pins it for the journal, and pandect's Baseline, Checkpoint and FrozenGraph pin it for snapshots, so no host snapshot type changes; a stored digest that differs from the embedded core still reads through the embedded core, and only a UUID that resolves to nothing is refused. Against the manifest alone, a field in each host's snapshot type, and a digest per journal entry. Outcome: refines D16.

  Links: area The stack · draws on declared-lens D16, declared-lens D28, linked-data-platform-lessons D8 · plans engine-split P8 · summary The core-pack digest is pinned in the session manifest and in pandect's Baseline, Checkpoint and FrozenGraph; a mismatch still reads through the embedded core.

- **D33. A pack row carries a label, an inverse label and a short label (Mark, 2026-11-28):** Graphshell's relate picker, navigation's per-family phrases ("Cites", "Cited by") and the roster's short nouns name one predicate three ways, which one label per row cannot hold, and the lane's "File system" matched none. "Add a short label (Recommended)": the label is navigation's phrase, the inverse its reverse (D29), and a language-tagged short label, shaped like the inverse in Eidetic's body, serves the roster and picker; Graphshell's tables all go, traversal's "Went to" and "Reached from" included (D34). Against navigation's phrases everywhere and the roster nouns everywhere. Outcome: refines D29.

  Links: area The stack · draws on declared-lens D29 · plans engine-split P8 · summary Pack rows carry label, inverse label and short label; Graphshell keeps no label table.

- **D34. Each navigation trigger is a class row in the workspace pack (Mark, 2026-11-28):** A pack row is a family, a predicate or a class, and a trigger (a link click, a typed address, back or forward) is none of those, so triggers were still stored by name against D31 (2). "One class row per trigger (Recommended)": each trigger is a class IRI under `https://mere.computer/ns/trigger#` in Graphshell's workspace pack, new writes store it, old names still read, and traversal gains a predicate row whose labels are "Went to" and "Reached from". Against a new value row kind in Eidetic, and against a trigger family of predicate rows. Outcome: refines D31.

  Links: area The stack · draws on declared-lens D31, linked-data-platform-lessons D7 · plans engine-split P8 · summary Triggers are class IRIs in Graphshell's workspace pack; traversal has a predicate row for its labels.

- **D35. A vocabulary body carries schema triples, and the alignment pack is made of them (Mark, 2026-11-28):** A row cannot state a triple about a term, so the lane had only pinned today's ten exported alignment quads (D31 (3)); no PROV rows exist yet. "IRI triples in the body (Recommended)": a vocabulary body gains a set of IRI triples limited to schema predicates (`owl:equivalentProperty`, `rdfs:subPropertyOf`), an Eidetic addition; the engine-embedded alignment pack holds the CiTO rows as such triples and the engine exports them as today's quads. Against alignment axes on rows (axes are closed value sets) and against an RDF body parsed at load. Outcome: refines D27, D31.

  Links: area The stack · draws on declared-lens D27, declared-lens D31 · plans engine-split P8 · summary Vocabulary bodies carry schema-predicate IRI triples; the alignment pack is those triples.

- **D36. App relation enums give way to IRIs as D20 ruled (Mark, 2026-11-28):** Cleromancy's `SpreadRelationKind` and `ThreeCardRelationKind` name relations in authored, stored spread layouts (all five are core predicates, NextStep as `rel:next-step`, D44), and Turnstone's `EditableRelation` and `RelationFamilyFilter` mirror predicates and families. "Replace with IRIs, per D20 (Recommended)": layouts name relations by IRI or CURIE, code matches on generated ids, and old layouts still read their stored names; Turnstone's two enums go the same way. Against keeping them as a product vocabulary mapped to ids at the boundary. Outcome: applies D20.

  Links: area The stack · draws on declared-lens D20, declared-lens D17 · plans engine-split P8 · summary Cleromancy's and Turnstone's relation enums go; they name IRIs and match on generated ids.

- **D37. App-minted predicates stay named constants until their packs at L8 (Mark, 2026-11-28):** Turnstone's `promoted_links.rs` mints `https://mere.computer/ns/rel#reviewComment`, in Mere's namespace but not in the core pack, and `research_record_graph` has its own; under D28 they store their IRIs either way. "Constants now, app packs at L8 (Recommended)": they stay named IRI constants through L7; at L8 each app gets a pack and `reviewComment` moves to Turnstone's namespace, old IRIs still read. Against declaring `reviewComment` a core term, and against re-minting it now. Outcome: applies D20, D28.

  Links: area The stack · draws on declared-lens D20, declared-lens D28 · plans engine-split P8 · summary App-minted predicates are named constants in L7 and move into app packs at L8.

- **D38. L7 lane 1's second-report minor forks take the recommendations (Mark, 2026-11-28):** Under Mark's "i'll accept the recommendations unless there are significant forks". The link inspector shows pack labels for every declared predicate; Graphshell's stored predicate nests as `{uuid, iri}` while Mere's records are flat, until the shared serde helper moves to `mere::model::relation::stored` and Graphshell drops its two copies; `RelationSelector` stays IRI-only under D28; frozen links carry no traversal and binary captured deltas written before L7 no longer decode (D31); scenograph's two hardcoded `rel#` IRIs are reported, its crate having no mere dependency. Knot calls the removed `sub_kind_from_iri` and the old alignment signature, and Mark took it into L7: "Commit the fix, land with Graphshell (Recommended)". Outcome: applies D28, D31.

  Links: area The stack · draws on declared-lens D28, declared-lens D31 · plans engine-split P8 · summary The lane's smaller choices stand, the stored-predicate helper moves into the engine, and Knot's fix lands with L7.

- **D39. Fallback labels for undeclared predicates are core-pack defaults (Mark, 2026-11-28):** With Graphshell's tables gone (D33), "Relation to" and "Relation from" (`navigation.rs:158`) and "Predicate" (`roster.rs:816`) had no row to move to; the core pack's `defaults` map already supplies each axis's value when a row names none. "Core pack defaults (Recommended)": the core pack's defaults also carry a label, an inverse and a short label, and a term with no labels falls back to them. Against a reserved core term that no relation is stated with, a fallback constant in Graphshell, and the undeclared IRI's local name. Outcome: refines D33.

  Links: area The stack · draws on declared-lens D33, declared-lens D13 · plans engine-split P8 · summary Undeclared predicates take their label, inverse and short label from the core pack's defaults.

- **D40. A spread layout's identity is computed over its relations' kinds as stored (Mark, 2026-11-28):** Cleromancy's `SpreadTemplate` and `ThreeCardSpread` ids are digests over their relations, stored kind text included, sorted in enum order, and spreads and sessions refer to them. "Digest the text as stored (Recommended)": each relation keeps the kind text it was written with, old layouts their names and new ones the CURIE (D41); identity and order are computed over that text, and a conversion reader resolves it to a term id, so every stored id validates. Against normalizing to IRIs and re-deriving ids once, which migrates templates, spreads and sessions, and against digesting a fixed old-name form. Outcome: applies D17, D31.

  Links: area The stack · draws on declared-lens D17, declared-lens D31, declared-lens D36 · plans engine-split P8 · summary Spread layout ids stay digests over the stored kind text; a reader resolves old names, CURIEs and IRIs.

- **D41. Layouts store CURIEs and the engine expands them (Mark, 2026-11-28):** Cleromancy's `drafts.rs` authors and stores "supports" and "next_step"; lessons D9 has pack authors write CURIEs, but a compiled pack drops its prefixes. "CURIE, engine expands (Recommended)": new layouts store `rel:supports`, authoring accepts a CURIE or a full IRI, and the engine gains `mere::profile::core::expand` over the core pack's prefixes. Against full IRIs and bare local names. Outcome: applies linked-data-platform-lessons D9.

  Links: area The stack · draws on linked-data-platform-lessons D9, declared-lens D36 · plans engine-split P8 · summary Authored layouts name relations by CURIE; the engine expands core CURIEs.

- **D42. Narrative sentences read pack labels as verbs, and next-step's labels become verbs (Mark, 2026-11-28):** Cleromancy's `narrative.rs` built "It supports “X”" from its own verbs; lowercased pack labels read as verbs for every predicate but next-step ("Next step", "Previous step"), and Cleromancy pointed next-step from the later card to the earlier one. "Labels as verbs; fix next-step (Recommended)": sentences use the lowercased forward label, `rel:next-step` is labelled "Leads to" and "Follows from" with short label "Next" (Graphshell's navigation text changes with it), and Cleromancy states next-step from the earlier card to the later. Against noun sentences ("Linked to “X” as: Next step") and against keeping Cleromancy's verbs until L8. Outcome: refines D33, applies D36.

  Links: area The stack · draws on declared-lens D33, declared-lens D36 · plans engine-split P8 · summary Narrative prose uses lowercased forward labels; next-step reads "Leads to" and points from the earlier card.

- **D43. Short labels name each predicate distinctly and serve as navigation's qualifier (Mark, 2026-11-28):** Navigation shows a family phrase and a word naming the predicate ("Contains · file system"); that word came from slug labels now replaced, and the lane rebuilt it from IRI local names with two hand-kept exceptions; every imported predicate's short label was "Imported". "Distinct short labels (Recommended)": each short label names its predicate ("File system", "File system import"), and the qualifier and the roster both read it. Against a fourth label field and against dropping the qualifier. Outcome: refines D33.

  Links: area The stack · draws on declared-lens D33 · plans engine-split P8 · summary Every short label is specific to its predicate and doubles as navigation's qualifier.

- **D44. L7 lane 1's third-round minor forks take the recommendations (Mark, 2026-11-28):** Under Mark's "i'll accept the recommendations unless there are significant forks". (1) NextStep is the core term `rel:next-step`, declared since L2; D36's "declared nowhere" was wrong, and no Cleromancy constant is minted. (2) Frame-member is labelled "Arranged with", navigation's phrase as D33 names, so Turnstone's "Shares scene" changes. (3) The traversal predicate row is `https://mere.computer/ns/rel#traversal`, minted as `rel:hyperlink` is. (4) Pickers read short labels as D33 rules, Turnstone's included, so "Example of" and "Same entity as" give way to the D43 short labels. (5) A claim in the traversal family is refused at admission, traversals being recorded as events (D22). (6) Family rows have no inverse; `rel:taggedWith` keeps "tagged with" with no inverse or short label; a manifest written before D32 is not backfilled with a pin. Outcome: applies D22, D33, D36.

  Links: area The stack · draws on declared-lens D22, declared-lens D33, declared-lens D36 · plans engine-split P8 · summary NextStep is the core term, frame-member reads "Arranged with", traversal's row is rel:traversal, and pickers read short labels.

- **D45. L7 lane 1's final-report minor forks take the recommendations (Mark, 2026-11-28):** Under Mark's "i'll accept the recommendations unless there are significant forks". (1) Next-step relations already stated in a graph before D42 keep their later-to-earlier direction; only layouts are re-read in the new one, and a sync export of an old three-card spread now emits the corrected direction, so its batch digest moves once, under "stored bytes don't need preserving for a prototype!" and D30. (2) Cleromancy's ambient fixture line "attention | next_step | next | a possible next step" contradicted the old later-to-earlier convention ("south | next_step | east | answers the east"); it is restated as its author meant, `attention | rel:next-step | next`, not by D42's mechanical reversal. (3) Cleromancy's authority-corpus test samples three tampers per fixture at a fixed step; D28 and D17 shortened every record (fixture leaf counts 232 to 219, 748 to 699), moving the sample off the two content leaves that refused at main, and a tampered predicate UUID is refused by the strict reader, which the test had counted as a skip. A tampered batch the strict reader refuses to decode now counts as refused, as strict decoding at a trust boundary is (data formats rule); panics stay skipped and the sample size is unchanged. Outcome: applies D28, D30, D42.

  Links: area The stack · draws on declared-lens D28, declared-lens D30, declared-lens D42 · plans engine-split P8 · summary Old graph next-step relations keep their direction, the ambient fixture is restated as meant, and a strict-decode refusal counts as a refusal in the authority corpus.

- **D46. Facts export as every resource literal does, and a personal record must declare its predicates (Mark, 2026-11-28):** L7 lane 2, F1. D25's "exports literals for declared terms only" rested on the assessment's reading that the resource graph exports no literals (§5, F8, C9, citing `projection.rs:258-288`); it has exported every `semantic.properties` literal since P5 L3 (`resource_metadata.rs:63-83`, called from `projection.rs:60` and `:172`), JSON-LD ingest's schema.org literals included, pinned by Graphshell's round-trip tests (`rdf/tests/projection/roundtrip.rs:10`, `:46`). "Keep export; facts must declare (Recommended)": the export is unchanged, facts are literals under dramatis-pack predicates, and mere-facts refuses a personal record holding a predicate the pack does not declare. Against narrowing the export to declared terms, which drops JSON-LD's literals from export, SPARQL and SHACL and needs the engine to see the dramatis pack, and against a second literal store for facts. Outcome: refines D25.

  Links: area The stack · draws on declared-lens D25, engine-split D247 · plans engine-split P8 · summary The resource export keeps every literal; "declared" is mere-facts' validation rule for personal records.

- **D47. D147's resource digest stays v1 (Mark, 2026-11-28):** L7 lane 2. D25 bumped it to v2 because facts entering the export change its value; the construction does not change, and `ResourceDigest` is never serialized, stored or sent, its one holder being Graphshell's in-memory pin (`mere_host_pin.rs:74`). "Keep v1 (Recommended)": a version marks a change of construction and there is none, so sessions holding facts take new digest values under v1. Against a v2 domain string and a version-aware comparison that nothing reads. Outcome: refines D25.

  Links: area The stack · draws on declared-lens D25, engine-split D147 · plans engine-split P8 · summary Facts move the resource digest's value, not its version.

- **D48. The dramatis pack lives in mere-facts under `https://mere.computer/ns/dramatis#` (Mark, 2026-11-28):** L7 lane 2, F2. Graphshell's workspace pack is TOML with build.rs ids in its own crate; the engine embeds only core and alignment, and Dramatis has no IRI namespace. "mere-facts, ns/dramatis# (Recommended)": `crates/domain/personal-facts/packs/dramatis.toml` with a build.rs, pack id `https://mere.computer/packs/dramatis`, terms under `https://mere.computer/ns/dramatis#`. Against a `ns/personal-facts#` namespace and against the Dramatis repo shipping the pack. Outcome: applies D25.

  Links: area The stack · draws on declared-lens D25, engine-split D216 · plans engine-split P8 · summary The dramatis vocabulary pack is mere-facts' own, in Mere's namespace.

- **D49. A birth or contact field is one XSD-typed literal (Mark, 2026-11-28):** L7 lane 2, F4 and F5. Birth facts hold a civil date, a time that is unknown, exact or approximate, an optional place with microdegree coordinates and a precision, a timezone and a source; contacts hold scalars and four lists. "Typed literal per field (Recommended)": `birthDate` is `xsd:date`, `birthTime` `xsd:time` with `uncertaintySeconds` only when approximate, the place, timezone and source fields each a literal (at most 11 per birth), a missing field meaning unknown; contact scalars are literals and each non-empty list one `rdf:JSON` literal; record IRIs stay blake3 over the record's JSON, rebuilt exactly from the statements, so Cleromancy's natal readings still validate. Against structured nodes, which need minted IRIs since the digest refuses blank nodes, and against one JSON literal per group, which SPARQL cannot read inside. Outcome: applies D25.

  Links: area The stack · draws on declared-lens D25, declared-lens D46 · plans engine-split P8 · summary Facts are typed per-field literals; contact lists are JSON literals; record IRIs keep their content address.

- **D50. L7 lane 2's first minor forks take the recommendations (Mark, 2026-11-28):** Under Mark's "i'll accept the recommendations unless there are significant forks". (1) F3: an association is one edge, `<target> dramatis:about <subject>`, the relationship its predicate and its statement id the association's content-addressed IRI; an external target is minted as `mere://personal-facts/external/<domain>/<id>/<revision>`, percent-encoded, since an id such as `household/address` is not an IRI and the export drops an edge whose endpoint is not one (`projection.rs:182-187`). (2) F6: subjects are bare resources at `mere://personal-facts/subject/profile/<id>` and `.../subject/contact/<scope>/<anchor>`, an edge needing both endpoints. (3) A record's class goes out as `rdf:type` through the classification variant the export already reads. (4) Old `dramatis.*` facet writes are refused, as D246 refused node facets (D26). (5) The edge write is a default `SessionGraph::write_resource_edges` method beside D257's record write. (6) No schema.org alignment triples now. Outcome: applies D25, D26.

  Links: area The stack · draws on declared-lens D25, declared-lens D26, engine-split D246, engine-split D257 · plans engine-split P8 · summary Associations are single dramatis:about edges, subjects are bare resources, old facets are refused, and the engine gains a resource-edge write.

- **D51. An OWL contradiction shows up as a fact (Mark, 2026-12-22):** OWL 2 Profiles §4.3 concludes only `false`. The options were a fact naming the rule, with the statements that caused it as support, or an error that stops evaluation. Mark: "all contradiction should show up as a fact", corrected to "OWL contradiction". The pack derives `?x <https://mere.computer/packs/owl2-rl#violates> <rule>`, and nothing else follows from it.

  Links: area The stack · draws on linked-data-platform-lessons D24 · plans engine-split P6 · summary An OWL 2 RL contradiction is a derived violates fact naming its rule, supported by its premises.

- **D52. A signed participant pack travels as one `mere.signed-pack/1` file, addressed by its pack's digest (first reader, 2026-12-22, listed to Mark):** D6 keeps signatures detached and D10 keeps the digest beside the document, so L6 needed a file that holds both. It is a canonical CBOR map of `format`, `pack` (the canonical `mere.pack/2` bytes) and `signatures` (the `cose-sign1:` bindings). It opens only for exactly one valid signer. The authority guest's address is the digest of `pack` alone, so a pack signed again keeps its address. Trust level and moderation state are left out because no signature covers them. Moot and capsule links keep the digest of the stored file, which is what the blob store fetches by. Against `serde_json` around the envelope, whose address is a source-text identity. Outcome: applies D5, D6.

  Links: area The stack · draws on declared-lens D5, declared-lens D6, declared-lens D10 · plans declared-lens L6 · summary A signed participant pack is one canonical CBOR file; its address is the digest of the pack, not of the file.

## Findings

- 2026-11-12: read at Mere `origin/main` `48fbe3d8d`, Eidetic `1371574`, Graphshell `a377c352`,
  Turnstone `0a4636ae`. Woodshed was read only for its v1 call sites. No Seiche checkout exists under
  `Code/repos` or `Code/crates`, so Seiche was not read.
- `eidetic/crates/eidetic-core/src/pack.rs` is 326 lines and is the participant `mere.pack/v1`,
  signed over `serde_json`: not D10's header (§3.7). The assessment's path `eidetic-core/src/pack.rs`
  is under `crates/` at `origin/main`.
- The engine's `profile` stage holds only `vocab` (`crates/graph/engine/src/profile.rs`, 13 lines).
  Its doc comment still says the registry is in `mere-kernel`.
- `PredicateDeclaration` holds `declaration_id`, `stratum`, `author` and `declared_at_ms`, under the
  facet `semantic.predicate-declarations/v1`
  (`crates/graph/graph-kernel/src/graph/predicate_declarations.rs:20-31`). It is in the kernel, not
  the engine.
- The deleted lens registry's `LensDefinition` fields are listed in §2 (`4b88b720c^:crates/system/registry/src/lens/registry.rs:17-25`).
- Mere's CBOR today: `ciborium` in pandect (`crates/system/pandect/Cargo.toml:42`), strict decoding
  through p2panda (`personal_sync.rs:26`). Mere has no COSE crate.
- The chartulary split names (`periplus`, `hodograph`, `quadstore`, `fieldbook`) appear nowhere at
  Eidetic or Mere `origin/main`, so the mapping of pieces to them is unverified.

- 2026-11-13 (L2): the `cddl` crate's validator (0.10.7) refuses a named rule in map-key position:
  `{ * iri => [+ iri] }` fails where `{ * tstr => [+ iri] }` passes over the same bytes, so the
  schema writes those keys `tstr` and the decoder checks them as IRIs (`mere-pack-2.cddl`).
- 2026-11-13 (L2): checking typed bodies costs about four times the L1 decode: the 1,000-term
  fixture (830,469 bytes) strict-decodes in 95 to 98 ms release against L1's 22.4 ms, most of it
  in the per-row IRI checks and the set-order check. The core pack (46 terms, 11,129 bytes) loads
  in under 2 ms. Recorded in the receipts; not a hot path (L3 measures dispatch, not load).
- 2026-11-13 (L2): a fresh resolve of Mere with the `eidetic` row adds 32 crates to
  `cargo tree -p mere -e normal` on native and on wasm32 and no HTTP client; `toml` reaches only
  build.rs and the tests (D13).

## Progress

- 2026-11-12: plan written on branch `lens-plan`; forks open; nothing built.
- 2026-11-12: L0 done. Mark ruled M1 to M9 in two card rounds and a third for the quantity, every one on its recommendation (D1 to D9); the first reader's forks and conflict readings recorded as D10. The lessons brief's Open and engine split P6's Needs line link here. Landed on Mere main.
- 2026-11-12: L1 landed on `eidetic` main `c96bea1`, "Pack header mere.pack/2 and its COSE_Sign1 envelope". `PackHeader` with its CDDL (`crates/eidetic-core/src/pack/mere-pack-2.cddl`), the strict canonical codec, multihash digests (BLAKE3, SHA-256), detached COSE_Sign1 sign and verify behind `pack-signing`, the verdict, and `TrustPolicy::admit` for D3; `mere.pack/1` unchanged. The cose-wg Examples are vendored at `Code/crates/cose-examples` (`53c9d63`); four Ed25519 Sign1 examples verify and `eddsa-sig-01` re-signs byte for byte. Costs and test counts are in the receipt file. Four muniment `redb_backend::upgrade_tests` fail on Windows with "Access is denied" identically at untouched `origin/main`, outside this work. D11 (RDFC's poison limit) and D12 (the header's open format details) recorded.
- 2026-11-13: L2 built on branches `lens/l2`, not landed: `eidetic` `41ec454`, "Pack bodies for mere.pack/2" (typed vocabulary and lens bodies, their CDDL, and the authored compiler behind `pack-authoring`); Mere: `mere::profile::{pack, resolve, intern, lens, load}`, the core pack in `profile/core/pack.toml` compiled by build.rs with its id constants, a test-only workspace stand-in and fixture lens (D13), the pack-format ledger row, and the placement test run against the pack as well. Mere builds against the Eidetic branch through an uncommitted `--config` patch, so the Eidetic commit lands first. Evidence in the receipt file, "L2, bodies, loader and core pack".
- 2026-11-13: L3 probe landed on Mere main (D15): `crates/graph/graph-kernel/examples/lens_dispatch.rs` times the enum match against dense-id axis-row lookup over 10k and 100k edges, with the empty loop, an equality check over all 46 kinds, a mutation proof and P5's headless frame rows in the same run. Pack minus enum is negative on a mixed column (-485 us per frame at 100k) and at worst +44.9 us at 100k on a uniform column through a per-edge call, 0.10% of the steady two-hop frame (45.0 ms); D9's denominator was a fork, ruled as the steady two-hop frame (D15). Receipts: the L3 section. No enum removed; L7 may now proceed when its other needs hold.
- 2026-11-27: L2's correction: it landed after the entry above (Mere `47a2b976a`, `f23d3cb4d`; Eidetic `41ec454`).
- 2026-11-27: L7 assessed (`Code/testing/engine-split/l7_assessment.md`) and its forks ruled in three rounds
  (D16 to D27): about 1,150 production and 1,450 test lines name the predicate enums across Mere, Graphshell,
  Turnstone and Cleromancy, 457 of them in the engine. Stored identity becomes the UUIDv5 of the IRI (lessons D11);
  stored bytes need not be preserved, and old entries still read. Nothing built yet.
- 2026-11-27: L7 lane 1 built Mere's conversion and Graphshell's on branches (`p8/l7-relations`): the D18 fixture first,
  then the predicate enums gone from the Mere workspace with the D21 check clean and controlled. Its forks were ruled
  (D28 to D31). Turnstone and Cleromancy are not yet converted; nothing has landed.
- 2026-11-28: L7 lane 1's second report: Eidetic, Mere, Graphshell, Turnstone and Cleromancy carry D28 to D31 on
  `p8/l7-relations` (Mere 301/0/3, from 276 at main; Graphshell 2040/0/27, from 2038/1/26); Knot needs a fix. Its forks
  were ruled (D32 to D38); final counted runs wait on disk.
- 2026-11-28: L7 lane 1's third round coded D32 to D38 across the repos, unbuilt while C: sat under 500 GB; its forks
  were ruled (D39 to D44).
- 2026-11-28: L7 lane 1 landed, back to back: Eidetic 955c134, Mere b6b4a30d9, Graphshell 88c34950, Knot 7e23ac2,
  Turnstone 33616bec, Cleromancy 7a18d49. The predicate enums are gone from the Mere workspace (D21 clean, controlled),
  D18's replay reopens the pre-L7 fixture with identical held assertions, and the conformance rows hold (Mere
  311/0/3 from 276/0/3; Graphshell, Turnstone, athanor at their main counts plus new tests; Cleromancy 221/1/2 from
  215/1/2). Its last forks were taken (D45). L7's facts lane (D25, D26) is next.
- 2026-11-28: L7 lane 2 (facts) mapped the change; the resource graph already exports every literal, against
  D25's evidence, and its forks were ruled (D46 to D50).
- 2026-11-28: L7 lane 2 landed, back to back: Mere 5f6a522d3, Graphshell 63e28d16; Cleromancy needed no change.
  Personal facts are statements under mere-facts' dramatis pack, one typed literal per field on the record's
  content-addressed IRI, associations single `dramatis:about` edges, and no facet is written or read (D25, D26, D46
  to D50). Mere 322/0/3 from 311/0/3, its W3C 335 rows and SHACL 98 unchanged; Graphshell's seven crates and
  mere-resident at their main counts, the D248 tamper test on statements with a control (mere-resident's seven
  real-process failures fail at main too: four name a `/tmp/*.sock` door on Windows, os error 123, and three
  inference tests lose their broker's error); Cleromancy 221/1/2 unchanged. Every new rule has a
  break-and-restore control. From git, Graphshell resolves mere-facts at 5f6a522d3. L7's done-conditions hold.
- 2026-12-22: L4 closed. The OWL 2 RL pack and SHACL-rule lowering landed, D51 fixed the shape of a
  contradiction, and `=` in a rule filter now compares literals by value. The refused SHACL cases are
  named in the ledger. L6 is the one phase left.
- 2026-12-22 (L6): v1 is deleted and its consumers read `mere.pack/2`.
  - Tests passing on the new format: Eidetic's pack tests; the eight authority-guest tests in
    `mere-resident`, one of which compares a pin stored before the change and still gets `Agree`; the capsule
    library example, run through its host, index and native processes; Turnstone's block window and
    capsule tests, with a wasm check of its web build; Woodshed's block conformance; Cleromancy's
    authority corpus, embedded guest and development approval tests.
  - The pages' reader (`applets/pack.mjs`) passes RFC 8949 Appendix A values and refuses
    non-canonical ones. It opens a pack Eidetic sealed and refuses it with any one byte changed. It
    also opened the packs from the Graphshell run and Woodshed's builder.
  - Not run: the capsule and block pages in a real browser. Their build needs npm packages that are
    not on this machine.
  - No stored v1 pack was found on O-PC. The other machines were not searched. A development
    profile holding a guest approved before this must approve it again; its pin stays.
