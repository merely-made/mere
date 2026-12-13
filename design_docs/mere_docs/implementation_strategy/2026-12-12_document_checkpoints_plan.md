# Document checkpoints and native authoring

**Status (2026-12-12):** Plan. D1–D4 ruled; implementation and qualification open.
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

## What the writer sees

| Action | Result |
| --- | --- |
| Edit or undo | Change the working state. The editor owns undo, selection and recovery. |
| Save | The owner saves the named revision. With on-save enabled, checkpoint **that accepted revision**, even if the buffer has advanced. |
| Checkpoint | Retain the current working revision, its baseline and historical context. A dirty buffer stays dirty. |
| Inspect history | Open the retained source and matching context together, read-only. Return to live without changing either version. |
| Edit from here | Start a working branch with checkpoint lineage. A refused first edit must not leave a fork. |
| Restore | Apply a new owner-authorized change after checking the current source and affected graph state. Show conflicts. Never rewind the shared log. |
| Export file / Export with context | Write the selected native revision alone, or assemble the chosen disclosed contents. Neither action publishes or grants access to the live document. |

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
| Assets and evidence | Named, typed members with explicit required/optional status and dependencies. An external reference is not a promise to retain its target. |

Validate member roles, cardinality, schema, ordering and part names before use.
Keep author, operation identity, causal parents, trigger and any user label on
the retention event rather than mutating an old manifest. A retry of the same
request is idempotent; a deliberate second checkpoint can record a second event.

## Phases and done-conditions

### P1. Capture the right revision (document owners and Graphshell)

The producer supplies an immutable capture of a named working generation,
its saved base and all required parts, and can reopen that representation.
Bind it to the current showing and the context revision at capture. Recheck
the binding and permission before committing. A changed binding or unavailable
version causes a visible refusal, never substitution of the latest state.
Serialize saves per document. Preserve invalid drafts, unknown content and
original line endings; parsing and admission of domain changes stay separate.

Expose on-save, periodic, before destructive edits or macros, and on-close
controls per domain. Timing and optional trigger defaults remain settings.
A manual or pre-command checkpoint must not invoke Save. For an external file,
retain the bytes loaded or last accepted, not a fresh disk read masquerading
as the base. Disk is the third input when comparing or restoring. If Save
succeeds but retention fails, report **saved, checkpoint failed** and retry
against that exact pair; do not repeat the write or certify a newer buffer.

**Done when:** a first dirty checkpoint survives an external overwrite and
restart with base, draft and disk all distinguishable. Exercise scratch, clean,
metadata-only, concurrent editing during Save, disabled triggers, cancellation
and failed Save. Reopen a binary, a multi-file document missing a required
part (refuse), a vault revision and a graph-native document through the same
host contract. Automatic capture does not wait on a full graph scan per save.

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

Reuse context only with evidence that the selection is unchanged. Invalidate
on incoming as well as outgoing changes, withdrawals, endpoint labels,
selectors, showing changes, authorization or profile changes. Without reliable
change coverage, reselect rather than reuse stale context.

**Done when:** compare cached and uncached selections after each mutation.
Two showings of one Resource keep their own document attributes; two asserters
of one fact remain distinguishable. A second-hop secret stays out. A tag-only
change reuses source bytes; a text-only save can reuse context; scrolling
does not dirty either. Restart after deleting the original file and advancing
the graph: the old tile and inspector agree without a live lookup.

### P3. Retain, publish and reopen (Eidetic and the resident)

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
inaccessible part does not license falling back to the current file. Restoration
uses guarded owner writes for the selected document and its own records. A
neighbor stub never authorizes overwriting that neighbor. If source and context cannot commit together, persist
the pending outcome and finish or report the partial restore on restart.

**Done when:** interrupt after each write and before acknowledgement, retry,
reopen and collect. No duplicate event, false success or lost shared member.
An uncached replica can fetch later; a locked or corrupted member cannot pass
offline verification. Editing a historical copy preserves the original.

### P4. Disclose a selection (Eidetic, Turnstone and publishers)

Derive a separate export from the retained revision. Show what is included,
omitted and external. Never automatically send a dirty baseline, private paths,
drafts, evidence, neighboring identities or the full journal. Rebuild references
after filtering. A required omission blocks the requested completeness claim;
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

The four decisions stand. The manifest identity scheme (separate namespaces
or independently addressed metadata), exact context encoding, native directive
spelling and optional trigger settings are not ruled. Resolve those choices
with their owners before committing incompatible storage or syntax changes.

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

- 2026-12-12: D1–D4 recorded and receiving responsibilities mapped. All five
  implementation phases remain open.
