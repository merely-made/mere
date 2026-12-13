# Document checkpoints and native authoring

**Status (2026-12-13):** Plan. D1–D12 ruled; implementation and qualification open.
**Scope:** Every editable document a workbench tile presents, including binary,
multi-part, vault-backed and graph-native documents. Knot is one producer.
This is the cross-stack contract; the receiving plans below own implementation.

A file stays useful outside its mere. A checkpoint keeps enough to reopen the
exact document **and what was recorded about it** without reading today's file
or splicing in today's graph. A plain file export gives the recipient the native
source. An export with context discloses a selection from a checkpoint.

## Decisions

Mark, 2026-12-12: “Yeah, 1A, 2C, 3A, retire .knot outright. Let's write this up as a plan in Mere and update the related plans accordingly.”

- **D1. Save creates a checkpoint (1A).** On-save is enabled
  by default. Automatic triggers are configurable per domain. Manual checkpointing remains available independently of Save.
  Outcome: new, Surfaces 5.

  Links: area Surfaces · draws on surfaces.4 · plans document-checkpoints P1 · summary Save checkpoints with configurable automatic triggers and a separate manual command.

- **D2. Retain both versions when dirty (2C).** Capture the working document
  and the exact saved baseline it diverged from. A checkpoint need not write
  the file. Outcome: refines D1 within Surfaces 5.

  Links: area Surfaces · amends document-checkpoints D1 · plans document-checkpoints P1 · summary A dirty checkpoint preserves working source and its saved baseline.

- **D3. Document and immediate context (3A).** Preserve document-owned
  information and immediate relationships, including passage relationships
  and minimal identities for their other endpoints. Record the wider graph
  revision. Outcome: refines the scope of Surfaces 5.

  Links: area Surfaces · draws on document-checkpoints D1, engine-split D190 · plans document-checkpoints P2 · summary A checkpoint carries one hop of context and identifies the wider graph revision.

- **D4. “retire .knot outright.”** Retire the file format for authoring,
  reading, interchange and export. Refuse it by name and leave existing
  files untouched. Drop the proposed legacy reader and migration requirement.
  Knot remains the writing application. Outcome: applies Stack 3.

  Links: area Surfaces · draws on stack.3, graphshell:long-runs D70, graphshell:long-runs D77 · plans document-checkpoints P5 · summary Native files for writing and codicils for contextual exchange replace the Knot file format outright.

Mark, 2026-12-13: “Yeah, 1A, 2A, 3A, 4A.” The letters below refer to
the second round, in answer order.

- **D5. Eidetic-wide manifest v2 (1A).** Separate immutable content and its
  typed custody from physical copies and attributable acts. Keep v1 readable.
  This applies across Eidetic, not just to checkpoint bundles. Outcome: applies
  Surfaces 5 to storage. Eidetic owns the representation and migration checks.

  Links: area Surfaces · draws on document-checkpoints D2, document-checkpoints D4 · plans document-checkpoints P3 · summary Use Eidetic-wide v2 manifest identity and distinct physical copies and operations while reading v1.

- **D6. A kept version guarantees reconstruction (2A).** The owner retains
  the exact source, any distinct saved base, matching context and every
  required dependency. A reference records a revision but is not a kept
  version. Outcome: refines Surfaces 5.

  Links: area Surfaces · amends document-checkpoints D1, document-checkpoints D2 · plans document-checkpoints P1 · summary Reserve kept version for reconstructible history and distinguish reference-only observations.

- **D7. Keep selected recorded interpretations (3A).** Freeze designated
  outputs with their inputs and method as immutable evidence. Ordinary
  inference stays local and rebuildable. Recording an interpretation does
  not assert its conclusions. Outcome: refines Surfaces 5 and applies the
  [local derivation rule](../research/2026-11-06_linked_data_platform_lessons_brief.md#decisions-2026-11-06) D25.

  Links: area Surfaces · amends document-checkpoints D3 · draws on engine-split D275, engine-split D276, linked-data-platform-lessons D25 · plans document-checkpoints P2 · summary Keep selected interpretations as evidence apart from assertions and local inference.

- **D8. Restore source and document-owned facets together (4A).** Compare
  relationships separately for explicit reconciliation. Preserve independent
  changes by other actors. Historical visibility conveys no write authority.
  Outcome: refines Surfaces 5.

  Links: area Surfaces · draws on document-checkpoints D3, document-checkpoints D6, document-checkpoints D7 · plans document-checkpoints P3 · summary Restore the source and its own facets together and reconcile relationship differences explicitly.

Mark, 2026-12-13, third round: “Yeah, 1A, 2A, 3A, 4A.” These choices
address identity, Save acknowledgement, retention and interpretation selection.

- **D9. Identity on first edit (1A).** Opening an ordinary file is
  observational. Establish its durable document identity on the first
  accepted edit. Reuse an existing binding. Save As creates a new identity
  with lineage to the source. Outcome: refines Surfaces 5.

  Links: area Surfaces · draws on document-checkpoints D1, document-checkpoints D6 · plans document-checkpoints P1 · summary First edit establishes identity and Save As creates a distinct descendant.

- **D10. Durable capture, asynchronous completion (2A).** With on-save
  retention enabled, acknowledge normal Save success once the write and
  all exact inputs needed to finish are durable. Complete and verify the
  version in the background, including after restart. Outcome: refines D1
  and Surfaces 5.

  Links: area Surfaces · amends document-checkpoints D1 · draws on document-checkpoints D6, engine-split D169 · plans document-checkpoints P1 · summary Save secures recoverable inputs before returning and completes retention asynchronously.

- **D11. Configurable thinning (3A).** Manual versions stay until explicit
  release. Keep recent automatic versions densely and older ones at wider
  intervals under a configurable per-domain policy. Replicate release
  operations, not device cache evictions. Outcome: refines Surfaces 5.

  Links: area Surfaces · draws on document-checkpoints D5, document-checkpoints D6 · plans document-checkpoints P3 · summary Thin automatic versions by domain and replicate releases while protecting shared dependencies.

- **D12. Domain profiles with user overrides (4A).** Producers declare
  recordable outputs. A domain profile and user overrides select the usual
  set; users can explicitly retain additional eligible results. Outcome:
  refines D7 and Surfaces 5.

  Links: area Surfaces · amends document-checkpoints D7 · plans document-checkpoints P2 · summary Select evidence by domain profile with user overrides and explicit additions.

## What the writer sees

| Action | Result |
| --- | --- |
| Open / edit | Reading does not enroll a file. First accepted edit establishes identity. The editor owns undo, selection and recovery. |
| Save | With on-save enabled, show **Saved, keeping version** once the file and capture inputs are durable. Show **Version kept** only after verification and admission of that exact revision. |
| Save As | Create a distinct document linked to the source revision. Leave the original and its history intact. |
| Keep version | Retain the current working revision, its baseline and historical context. A dirty buffer stays dirty. |
| Release version | Remove this retention claim, not the live file. Manual versions never age out automatically. |
| Open kept version | Open the retained source and matching context together, read-only. Return to live without changing either version. |
| Edit from here | Start a working branch with checkpoint lineage. A refused first edit must not leave a fork. |
| Restore | Restore source and owned facets as a new authorized change. Review relationship differences separately. Never rewind the shared log. |
| Export file / Export with context | Write the selected native revision alone, or assemble the chosen disclosed contents. Neither action publishes or grants access to the live document. |

A **kept version** is a document checkpoint. A **recorded revision** may
have only a digest and a local locator. It can identify matching bytes if
found, but cannot promise history. Show “source not kept” in that case.
This differs from an uncached replica of a kept version: the latter has an
origin holding the bytes and may still need to fetch them before offline use.

The live buffer is an editing mode. An owner-accepted graph mutation enters
the journal as a direct attributed commit from trusted UI. A servitor, peer
or mod acting by petition proposes a change under its grant; the workbench
can review it against that revision. Acceptance records the authorized change.
A native filesystem write alone is not a journal entry. Retaining the checkpoint
records a C8 operation referencing the root, separate from undo history.

A graph edit alone can change the next checkpoint. A checkpoint does not turn
every keystroke into an attributed graph edit. The [reservoir's replay
checkpoint](2026-10-28_reservoir_plan.md) remains an internal acceleration
point. A whole-session archive remains a separate scope.

## Proposed representation and invariants

Apply [domain contract C2, C3, C6–C8](../technical_architecture/2026-11-06_domain_contract.md):
the domain records an attributed operation referencing immutable content.
Distinguish **which document**, **which bytes** and **which act of retaining
them**. Multiple operations may name the same snapshot. Two documents with
identical bytes retain distinct identities and provenance. A source save, a
file observation and retaining selected material remain different operations.

Extend C8's graph snapshot pattern to a document codicil. This is proposed
work, not a claim that today's graph codicil already contains the file.
Use Eidetic's existing `Bundle` schema as the root, with proposed
`bundle_kind = "mere.document-checkpoint/v1"`. The following is a profile
proposal, not a new envelope or a settled wire encoding. All dependencies
must be discoverable through members, including children of nested bundles.

| Member | Contract |
| --- | --- |
| `header` | Exactly one typed record: version, owning domain and stable document ID, native format, source revision, showing node and Resource binding where applicable, graph revision or owner frontier, baseline state, and context profile version. Paths are hints, never identity. |
| `working` | One exact native source, or a complete named part set with an entry point. A vault revision must remain resolvable under retention. A graph-native producer can supply its own immutable snapshot. |
| `saved-baseline` | Required when distinct. The header distinguishes **same as working**, **distinct** and **never saved**. Missing evidence of a known base is an error, not a scratch document. |
| `context` | The materialized P2 selection at the bound revision. An empty selection is explicit. A graph cursor or hash alone cannot reconstruct it offline. |
| Recorded interpretations | D7 evidence members bound to exact inputs, output and method. List the selection explicitly; a designated result is required for that version. |
| Assets and evidence | Named, typed members with explicit required/optional status and dependencies. An external reference is not a promise to retain its target. |

Validate member roles, cardinality, schema, ordering and part names before use.
Keep author, operation identity, causal parents, trigger and any user label on
the retention event rather than mutating an old manifest. A retry of the same
request is idempotent; a deliberate second checkpoint can record a second event.

## Phases and done-conditions

### P1. Capture the right revision (document owners and Graphshell)

**Identity (D9).** Resolve existing identity before minting one. Two tiles
editing the same binding use the same document ID. A refused first edit leaves
no binding. Defer local path association for a scratch document until it has a
file. Save As records the parent ID and revision or working generation on the
new lineage only after success. Identical content, a path hint or a second
showing cannot prove lineage. A plain export does not enroll the destination.
Keep move/relink operations distinct from Save As.

**Capture (D10).** The producer supplies an immutable capture of a named working generation,
its saved base and all required parts, and can reopen that representation.
Bind it to the current showing and the context revision at capture. Recheck
the binding and permission before accepting the capture. A stale binding
then or an unavailable version causes a visible refusal. Once accepted,
the durable request belongs to the document. Navigating away cannot cancel
it or attach its completion to the next showing. Recheck authority at
admission, never substitute today's revision.
Serialize saves per document owner without assuming exclusive authorship
across devices. Concurrent heads remain subject to C2. Preserve invalid
drafts, unknown content and original line endings; parsing and admission of
domain changes stay separate.

Proposed owner-local recovery record: request ID, domain and document ID,
accepted generation, expected and resulting source digests, base state,
immutable part references, context witness and retention holds, effective
D12 selection and evidence inputs, authority reference and completion state.
Persist a recoverable intent before crossing the file/store boundary. Reconcile
a crash around replacement against the guarded write outcome. If ambiguous,
report conflict rather than guessing or writing again.

A cursor alone is insufficient. Protect the exact replay inputs through
completion or materialize the selection durably. Pandect's `live_revision()`
identifies a revision; `pin()` reconstructs it. Move reconstruction, bundle
assembly and verification off the Save path where durable replay is possible.
A volatile queue, mutable path or in-memory pin cannot satisfy D10. Keep the
pending record distinct from the final C8 operation. Replay by request ID and
release staging holds only after durable handoff or safe abandonment.

Expose on-save, periodic, before destructive edits or macros, and on-close
controls per domain. Timing and optional trigger defaults remain settings.
A manual or pre-command checkpoint must not invoke Save. For an external file,
retain the bytes loaded or last accepted, not a fresh disk read masquerading
as the base. Disk is the third input when comparing or restoring. If Save
writes the file but capture fails, report **file saved, version not kept**.
Retry only with the exact inputs; if they are lost, surface that failure.
With on-save disabled report the file result alone.

When a domain records only a reference, keep it outside the checkpoint
profile. Never downgrade a requested checkpoint to a reference on quota,
custody or permission failure. An immutable vault revision under a retention
lease qualifies without a second physical copy. A path or refetch URL alone
does not. Prove the distinction after deleting or changing the original.

**Done when:** a first dirty checkpoint survives an external overwrite and
restart with base, draft and disk all distinguishable. Exercise scratch, clean,
metadata-only, concurrent editing during Save, disabled triggers, cancellation
and failed Save. Reopen a binary, a multi-file document missing a required
part (refuse), a vault revision and a graph-native document through the same
host contract. Automatic capture does not wait on a full graph scan per save.
Exercise two simultaneous first edits, failed and successful Save As, and
restart after each persistence boundary. Advance the graph, edit the file
again and close the tile immediately after Save returns. Recover the accepted
version exactly once even if a later job completes first.

### P2. Select one historical context (Mere and the domain owner)

Pin the graph by domain, session, cursor and digest where Pandect supplies
it. Resolve the showing node separately from its Resource. Other domains
supply their own stable revision witness. Capture the document's own records,
tags, annotations and revision-bound passage selectors. Include held assertions
where the document node, Resource or its passages are subject **or object**, once per statement
identity. Keep the minimal identifying records for the opposite endpoints:
stable identity, canonical IRI, label and content digest where available and
admitted. Do not walk their neighborhoods or copy their bodies by implication.

Retain graph name, statement identity, asserter and provenance with the quads.
Preserve necessary typed producer data that the graph cannot express. Treat
unknown records as inert. Follow [the standards stance](../technical_architecture/2026-11-12_standards_stance.md)
and [engine-split D190](2026-11-07_engine_split_plan.md): bare quad text loses
metadata; RDFC-1.0 cannot encode triple terms and the sorted Resource digest
refuses blank nodes. Require a versioned, deterministic, lossless encoding
before fixing the profile. Keep attention (focus, selection, scroll, camera)
local. A saved arrangement is a separate deliberate selection.

**Selection (D12).** Each producer declares stable output kinds, schemas
and required dependencies. Resolve the domain's profile, user inclusions and
exclusions, and explicit additions for this capture. Freeze the effective
selection and profile revision with the pending request. Check permission,
availability and storage limits before promising the selected set. A profile
is not a grant to execute, fetch or disclose. Report an unavailable selected
result rather than silently dropping it. Test changing preferences and
removing a producer after Save; neither changes a pending or historical set.

For each selected interpretation bind the exact source or graph revision,
input member references and digests, extractor identity and version, settings
and any additional rule, vocabulary, model or runtime inputs needed to
interpret the recorded output. Keep the output itself and its schema.
The historical view reads that output even if the extractor changed or is
absent. Preserve unknown outputs as evidence without executing them. Label
a fresh evaluation separately. Rebuildable local derivations do not enter the
bundle; promotion to an assertion remains a separate attributed act with basis.
A replica receiving recorded evidence must not import it as an asserted quad.

Reuse context only with evidence that the selection is unchanged. Invalidate
on incoming as well as outgoing changes, withdrawals, endpoint labels,
selectors, showing changes, authorization or profile changes. Check a recorded
interpretation against its own inputs before reuse. A source-only edit can
invalidate it even when the one-hop graph is unchanged. Without reliable
change coverage, reselect rather than reuse stale context.

**Done when:** compare cached and uncached selections after each mutation.
Two showings of one Resource keep their own document attributes; two asserters
of one fact remain distinguishable. A second-hop secret stays out. A tag-only
change reuses source bytes; a text-only save can reuse context; scrolling
does not dirty either. Restart after deleting the original file and advancing
the graph: the old tile and inspector agree without a live lookup. Change the extractor
version, remove it and reopen on a second device. The recorded result stays
identical, an unselected local inference stays out, and an independently
asserted fact with the same value retains its own attribution.

### P3. Retain, publish and reopen (Eidetic and the resident)

Apply D5 through Eidetic P6. Manifest identity binds content hash, schema and
custody including scope, not the sealing epoch or retention event. A physical
copy records its location, seal format and epoch separately. Keep acquisition
and derivation provenance with the relevant act or evidence, and subsequent
attestations and moderation as independently attributable records. A key
rotation must not change a historical root. Distinguish the checkpoint
profile version from the underlying manifest version.

Stage and flush required bytes and manifests under the owning custody policy.
Reuse an existing saved member only when its content and custody match.
Verify the entire dependency set locally with sealing-aware reads and protect it from collection
before recording the root operation. Use one transaction where supported;
across stores, retain staging leases through acknowledgement and reconcile
interrupted attempts by request identity. Collect abandoned data only after
checking other roots. The author must not announce an incomplete success.

Run origin checks before signing. The receiving fold repeats deterministic
log-only policy checks (C3 and C6); it does not depend on file access or which
blobs a device has fetched. Read-only inspection is a projection. Opening a
codicil for independent work starts a session line under C2 and C8. Do not
copy live relations into that line to fill gaps in the historical view.

Replicas may know the operation before fetching bodies under
[domain adoption M5](2026-11-05_domain_adoption_plan.md). Distinguish recorded,
retrievable and verified offline. Recheck authorization on open; a missing or
inaccessible part does not license falling back to the current file.

**Retention (D11).** Classify retention events by trigger. Domain settings
describe age bands and spacing for automatic history. Keep the manual claim
when an automatic and manual event share a root. An authorized release names
the specific retention event, not a digest or a mutable position in a list.
Fold that decision idempotently on replicas rather than pruning from each
device's clock. Preserve the release history. Local eviction is still M5.

Collect an unreachable physical copy only after checking surviving versions,
working bases, staged captures, retained evidence, other consumers and leases.
Protect the required decryption keys as well. Quota pressure does not authorize
discarding manual history or silently weakening a new capture. Exercise an
offline peer, duplicate release, concurrent manual keep, shared dirty base and
a late automatic completion. Require convergence on the same surviving claims
and successful reopen of each before declaring thinning safe.

**Restore (D8).** Ask the owner for a diff against the current source, working
base and live facets. Group by write authority, not graph distance:

- Restore the retained working source and document-owned facets as one logical
  change. The saved baseline is comparison evidence, not a second file write.
  Preserve conflicting live work until explicitly resolved. Refuse incomplete
  required inputs or lost authority before changing either side.
- Present incoming, outgoing and passage relationship differences separately.
  Only explicit, authorized choices create reconciliation operations. Preserve
  other actors' independent assertions, including matching values. Neither an
  endpoint stub nor a recorded interpretation authorizes a write. Leave an
  ambiguous or displaced selector unresolved rather than silently retargeting it.
- Recheck the reviewed revisions before apply. Across stores, persist a
  recoverable intent before the first write and reconcile by request identity
  after interruption. Report partial state until source and owned facets both
  commit. Do not require a relationship change for that success.

**Done when:** interrupt after each write and before acknowledgement, retry,
reopen and collect. No duplicate event, false success or lost shared member.
An uncached replica can fetch later; a locked or corrupted member cannot pass
offline verification. Editing a historical copy preserves the original. Restore with
a newer owned tag, a concurrent external edit and a withdrawn incoming link.
Verify conflict handling, one recoverable source-plus-facets result after
interruption, and unchanged relationships until a separate accepted choice.

### P4. Disclose a selection (Eidetic, Turnstone and publishers)

Derive a separate export from the retained revision. Show what is included,
omitted and external. Never automatically send a dirty baseline, private paths,
drafts, evidence, neighboring identities or the full journal. Treat a recorded interpretation and its inputs as a disclosure unit.
A reduced export must not leak omitted inputs through output or provenance.
Rebuild references after filtering. A required omission blocks the requested completeness claim;
a reduced export must accurately declare its scope. Keep an authorized local
freeze distinct from permission to disclose it. Reuse existing redaction checks.
Write disclosed manifests into a separate outgoing archive or namespace.
Never resave changed metadata over a private manifest keyed by the same bytes.

**Done when:** meet Eidetic P6 with source applications and origin services
stopped and a fresh receiver. Exercise nested missing assets, cycles, limits,
unrecognized schemas, equal content under different custody and changed grants.
Verify source bytes, attribution, passage targeting, absence of excluded data
and unchanged private manifests and sealing after export. A plain file opens
in an independent editor with no Mere-specific additions.

### P5. Retire the format, preserve the capabilities (Knot, Inker and Turnstone)

Use native Djot and Markdown end to end. Retire extension, MIME aliases,
sniffing, reader/writer, creation choices and export routes for the old format.
Keep application, protocol and action identities distinct from the format.
Move exact citation evidence out of authored markup into revision-bound
context; retain visible quotation and ordinary links. Preserve author-supplied
metadata. Never synthesize a private frontmatter dialect or a mandatory
sidecar to make plain export work. Preserve guarded includes,
evaluation, editable guest blocks and semantic link readings through native
constructs and opt-in interpretations. A checkpoint never executes content.

**Done when:** both native formats open, edit, save, checkpoint, export and
reopen in real tiles. Refuse old inputs explicitly without rewriting them.
A Markdown file with frontmatter stays Markdown. Replace the old effect fixture
with native syntax that actually resolves the include and evaluates the result
under consent; denied effects leave source unchanged. Verify offline citation
navigation after a passage moves and honest ambiguity after duplication.
Document the commands and settings in the user-facing guides at delivery.

## Receiving plans

- Eidetic: `eidetic/design_docs/eidetic_docs/implementation_strategy/2026-11-01_memory_gates_plan.md`, P6.
- Graphshell: `graphshell/design_docs/graphshell_docs/implementation_strategy/2026-11-19_engine_binding_plan.md`, document bindings.
- Turnstone: `turnstone/design_docs/2026-12-01_graphshell_synthesis_plan.md` and `turnstone/design_docs/2026-11-02_page_lifecycle_plan.md`.
- Knot: `knot-editor/design_docs/2026-11-02_application_workspace_plan.md`, `knot-editor/design_docs/2026-11-02_composition_mere_retention_plan.md`, `knot-editor/design_docs/2026-11-02_shared_surface_plan.md` and `knot-editor/design_docs/2026-11-02_publishing_protocol_plan.md`.
- Inker: `inker/design_docs/nematic_docs/implementation_strategy/2026-05-08_polyglot_knot_design.md`, retirement and native readers.

## Open design questions

D1–D12 stand. The following remain open, not additional defaults:

- Review: where does a held petition survive, and what evidence supports
  petitioner attribution separately from the authorizing writer?
- Custody: which historical epochs must remain readable across membership
  changes, and when should retained copies be resealed?
- Native authoring: which native block conventions or external bindings
  express guarded effects? Historical evidence never executes them.
- Encoding: define versioned manifest framing and schema references and a
  lossless attributed context encoding, including blank nodes and triple terms.
- File binding edge cases: explicit Keep before a first edit, relocation and
  replacement at an existing path. D9 already distinguishes Save As.
- Operational settings: optional trigger defaults, thinning bands and quota
  handling, release authority and concrete producer profile contents. D10
  fixes the durability boundary regardless of scheduling.

## Findings

Verified 2026-12-12 by source inspection:

- [Pandect pins](../../../crates/system/pandect/src/graph_session_pin.rs) identify
  graph history. [GraphCodicil](../../../crates/system/pandect/src/graph_codicil.rs)
  freezes graph and facets with optional history, not arbitrary external files.
  [Session transactions](../../../crates/system/pandect/src/graph_session_transaction.rs)
  stage a candidate; a filesystem save is outside that transaction.
- Eidetic's `eidetic/crates/eidetic-core/src/bundle.rs` checks direct members through
  the unsealed resolver. In `payload.rs` cleartext hashes key both stored bytes
  and manifests. Resaving identical bytes with new disclosure metadata in the
  same namespace can replace the private record and even the sealed bytes.
- Knot's `KnotFileRevisionV1` identifies a file observation; saved revision
  review excludes unsaved edits. The [retained document brief](../../2026-10-14_retained_document_resource_brief.md)
  distinguishes accepted source from later working edits.
- Turnstone's local authoring routes exclude Markdown despite lower-level
  support. Its effect scenario uses multiword fence headers; Knot's effect
  dispatcher treats Djot as plain text today. Renaming the fixture is insufficient.

## Progress

- 2026-12-13: D9–D12 recorded and receiving plans aligned. The Save recovery,
  thinning and evidence-selection checks are requirements, not test results.

- 2026-12-13: D5–D8 recorded; v2, reconstruction, interpretation and restore
  requirements added to the receiving plans. Implementation remains open.

- 2026-12-12: D1–D4 recorded and receiving responsibilities mapped. All five
  implementation phases remain open.
