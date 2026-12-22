# Document checkpoints and native authoring

**Status (2026-12-22):** Built and pushed; D1–D36 ruled. Automated and two-machine checks pass. Open: acceptance with an unlocked real profile in a real window, and the items under “Still open”.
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

Mark, 2026-12-13, fourth round: “i'll take the recommendations so long as
we can faithfully export rdf and manage graph semantics with 4a.” D16's
fidelity requirement is a condition of acceptance, not a claim of delivery.

- **D13. Personal replicated review queue (1A).** Hold proposals for review
  across the person's paired devices before submission to the mutation gate.
  Recheck the grant and revision at acceptance. A pending proposal is neither
  a committed document change nor part of its kept context. Outcome: applies
  Surfaces 5 and domain adoption D2.

  Links: area Surfaces · draws on document-checkpoints D8 · plans document-checkpoints P1 · summary Review held petitions on paired devices and revalidate them at admission.

- **D14. Preserve authorized historical access (2A).** Use the current epoch
  for new shared content. Preserve required prior keys or reseal and verify
  surviving copies before retiring them. New members require explicit grants
  for prior history. Outcome: applies Surfaces 5 and D6.

  Links: area Surfaces · draws on document-checkpoints D5, document-checkpoints D6, document-checkpoints D11 · plans document-checkpoints P3 · summary Maintain authorized history through rotation without rewriting document identity.

- **D15. Native source carries intent (3A).** Use supported Djot and Markdown
  constructs for intentional includes, computations and guest blocks. The
  mere supplies permissions, configuration and retained results. Content
  alone never grants execution. Outcome: refines D4 under Surfaces 5.

  Links: area Surfaces · amends document-checkpoints D4 · draws on document-checkpoints D12 · plans document-checkpoints P5 · summary Author intent in native markup and keep authority and recorded results separate.

- **D16. Canonical CBOR for an attributed RDF dataset (4A, conditional on fidelity).** RDF remains the semantic model. Use canonical CBOR internally
  only with faithful RDF dataset export, fresh reimport and equivalent graph
  behavior. Preserve attribution and graph boundaries, not just readable
  triples. Outcome: refines Surfaces 5 and D3.

  Links: area Surfaces · amends document-checkpoints D3 · draws on document-checkpoints D7, engine-split D190, engine-split D209, engine-split D275 · plans document-checkpoints P2 · summary Store attributed RDF as canonical CBOR subject to dataset and graph behavior round trips.

Mark, 2026-12-13, fifth round: “agreed. i'll take the recommendations”.
D17–D20 record 1A–4A in answer order. D21–D22 record the accompanying
configurable defaults. D14's key retirement follows the obligations in P3.

- **D17. Evidence-based continuity (1A).** Follow an owner-performed move
  or a move established by reliable filesystem identity. Use weaker evidence
  to suggest a match and ask before joining uncertain histories. Outcome:
  refines D9 and Surfaces 5.

  Links: area Surfaces · amends document-checkpoints D9 · plans document-checkpoints P1 · summary Follow proven moves and confirm uncertain document identity before linking history.

- **D18. Preserve the native save at retention quota (2A).** Apply permitted
  thinning. If history still cannot be kept, allow the guarded native save,
  report the two outcomes prominently and offer recovery. This is a partial
  outcome, not D10's normal success. Outcome: refines D10 and Surfaces 5.

  Links: area Surfaces · amends document-checkpoints D10 · draws on document-checkpoints D6, document-checkpoints D11 · plans document-checkpoints P1 · summary Keep the native file writable when retention is full and report a missing version honestly.

- **D19. Independent retention claims (3A).** Each person or authorized
  domain can release only its own claims. Physical data remains protected
  until the last applicable claim and dependency clears. Outcome: refines
  D11 and Surfaces 5.

  Links: area Surfaces · amends document-checkpoints D11 · draws on document-checkpoints D5, document-checkpoints D14 · plans document-checkpoints P3 · summary Release a specific owner's claim without invalidating independent history.

- **D20. Concurrent disagreement is a conflict (4A).** Equivalent decisions
  converge. Concurrent opposing decisions require explicit reconciliation.
  Preserve any committed change and attribution; reverse it only through a
  new authorized operation. Outcome: refines D13 and Surfaces 5.

  Links: area Surfaces · amends document-checkpoints D13 · plans document-checkpoints P1 · summary Converge equal decisions and reconcile concurrent disagreement without rewriting history.

- **D21. Capture and thinning defaults.** Enable Save, pre-macro,
  pre-destructive-batch and dirty-close capture. Periodic capture while
  dirty is configurable. Use the five automatic age bands in P3, protecting
  the newest version and all manual claims. Outcome: refines D1 and D11
  under Surfaces 5.

  Links: area Surfaces · amends document-checkpoints D1, document-checkpoints D11 · draws on document-checkpoints D19 · plans document-checkpoints P3 · summary Use configurable capture triggers and thin automatic history from dense to monthly.

- **D22. Interpretation defaults.** Keep selected resolutions, verification
  evidence and deliberate computation results with their inputs. Lexical
  lookups are opt-in; incidental derivations remain local. Apply the table
  in P2. Outcome: refines D12 under Surfaces 5.

  Links: area Surfaces · amends document-checkpoints D12 · draws on document-checkpoints D7, document-checkpoints D15 · plans document-checkpoints P2 · summary Preserve deliberate evidence by default and leave incidental readings local.

Mark, 2026-12-13, implementation rulings:

- **D23. Inline RDF terms.** “Typed CBOR graph inventory and sorted rows with inline recursive RDF terms, including reifier quads”. Use a versioned inventory and row set. Reuse the RDF term model. Outcome: refines D16.

  Links: area Surfaces · amends document-checkpoints D16 · plans document-checkpoints P2 · summary Encode sorted rows with typed inline RDF terms and an explicit graph inventory.

- **D24. Calendar sampling.** “UTC calendar buckets, Monday weeks, newest by recorded time then event ID”. Protect manual and under-24-hour captures independently. Outcome: refines D21.

  Links: area Surfaces · amends document-checkpoints D21 · plans document-checkpoints P3 · summary Choose the newest event in each UTC calendar bucket with weeks starting Monday.

- **D25. Scoped manifest transition.** “Keep the old API readable, use an explicit versioned custody record and canonical CBOR identity for scoped writes”. Reject mismatched identity and scope. Outcome: refines D5.

  Links: area Surfaces · amends document-checkpoints D5 · plans document-checkpoints P3 · summary Preserve v1 reads alongside explicitly scoped v2 canonical identities.

- **D26. Intent spellings.** “Native per format (Recommended): Djot attributes like {eval=\"true\"} on a lua fence, Markdown info like lua eval. Both retain language highlighting; plain lua stays inert.” Use the same distinction for guest blocks and includes. Outcome: refines D15.

  Links: area Surfaces · amends document-checkpoints D15 · plans document-checkpoints P5 · summary Use native Djot attributes and Markdown fence info to distinguish intent from inert examples.

Mark, 2026-12-13, locked personal custody:

- **D27. Save while locked.** “Allow the existing guarded file save and report ‘Saved, version not kept’ (Recommended). Keep version still refuses while locked.” This applies to existing file authority only. A vault requiring an unlocked key remains unavailable. Outcome: refines D18.

  Links: area Surfaces · amends document-checkpoints D18 · plans document-checkpoints P1 · summary Keep guarded file writes available when history custody is locked and report the partial outcome.

- **D28. Restore to draft.** Mark, 2026-12-13: “restore should be an undoable edit to the working draft and its facets. Save to disk separately.” Restore the retained working source and owned facets together. Preserve the live saved baseline; never replay a historical effect or change relationships through this command. Outcome: refines D8.

  Links: area Surfaces · amends document-checkpoints D8 · plans document-checkpoints P3 · summary Apply a reviewed version as one undoable draft edit and leave the file alone until Save.

- **D29. Save the owned facet edit.** Mark, 2026-12-13: “Save publishes the owned facet edit through the document owner, independently of automatic history. If custody is locked, save the file and leave those facets dirty.” Outcome: refines D27 and D28.

  Links: area Surfaces · amends document-checkpoints D28 · draws on document-checkpoints D27 · plans document-checkpoints P3 · summary Save the guarded facet edit independently of keeping a version.

- **D30. Two context export choices.** Mark, 2026-12-13: “Offer both a portable, explicitly reduced selection and a reviewed exact export. Show omissions or private identifiers before writing either.” Outcome: refines D16.

  Links: area Surfaces · amends document-checkpoints D16 · plans document-checkpoints P4 · summary Review omissions or private identifiers before disclosing a portable selection or an exact bundle.

- **D31. Apply on the owning device.** Mark, 2026-12-13: “The owning device applies it as a guarded edit. Other devices can decide and show ‘Accepted, awaiting owner’ until it arrives.” Outcome: refines D13.

  Links: area Surfaces · amends document-checkpoints D13 · draws on document-checkpoints D20 · plans document-checkpoints P1 · summary An accepted proposal awaits the guarded edit and receipt from the owning device.

- **D32. Person and version history grant.** Mark, 2026-12-13: “Use Moot authority scoped to the person and version, with a separately sealed copy. Retain old keys until surviving copies verify.” Outcome: refines D14.

  Links: area Surfaces · amends document-checkpoints D14 · draws on document-checkpoints D19 · plans document-checkpoints P3 · summary Authorize historical reads with an exact Moot grant and verify surviving copies before key retirement.

- **D33. Isolate each kept version.** Mark, 2026-12-13: “Use one isolated group-key scope per version. Only its authorized readers join it, and it reuses Place’s rotation machinery.” Outcome: refines D32.

  Links: area Surfaces · amends document-checkpoints D32 · plans document-checkpoints P3 · summary Rotate a separate reader group for each shared version without joining the ordinary Place history.

- **D34. Direct physical qualification.** Mark, 2026-12-13: “Include Murm in scope and add an explicit LAN-only, no-port-mapping option before running the direct physical tests.” Outcome: refines D31 and D33. Murm's `murm_under_p2mere D46` governs the bind. Use direct private tickets with disposable peers. Keep collection transfer, paired decisions and version-group grants separate in the results.

  Links: area Surfaces · amends document-checkpoints D31 · plans document-checkpoints P3 · summary Run physical checks on one private interface without relay discovery or router mappings.

- **D35. Visited documents keep no history here.** Mark, 2026-12-22: “i guess you defacto have whatever version they send you, which you could copy, but keeping a view of a thing ongoing as it changes is maybe something you don't get.” Outcome: new. Read as agreement with the recommended no, with his “maybe” kept. A document visited in someone else's Place offers no Keep version. The visitor can copy the version they were sent. An explicit grant under D32 remains the way to share history.

  Links: area Surfaces · draws on document-checkpoints D32 · plans document-checkpoints P1 · summary A visitor may copy the version they were sent but keeps no ongoing history of someone else's document.

- **D36. One version-keeping implementation.** Asked whether Turnstone's version-keeping code should move into a shared crate in the Knot repository (Recommended), so standalone Knot uses the same history format and tests, Mark, 2026-12-22: “ok.” Outcome: new. The move follows Turnstone's own tests passing. Turnstone keeps its shell, resident route and Place grants.

  Links: area Surfaces · draws on document-checkpoints D9 · plans document-checkpoints P1 · summary Turnstone and standalone Knot keep versions through one shared crate in the Knot repository.

## What the writer sees

| Action | Result |
| --- | --- |
| Open / edit | Reading does not enroll a file. First accepted edit establishes identity. The editor owns undo, selection and recovery. |
| Save | With on-save enabled, show **Saved, keeping version** once the file and capture inputs are durable. Show **Version kept** only after verification and admission of that exact revision. |
| Save while personal custody is locked | With on-save enabled, report **Saved, version not kept** if the guarded file write succeeds. Manual Keep requires unlocking. |
| Save at retention quota | If the guarded native write succeeds but retention cannot, show **Saved, version not kept** and offer recovery. |
| Save As | Create a distinct document linked to the source revision. Leave the original and its history intact. |
| Keep version | Establish identity if unbound, even before an edit. Retain the current working revision, its baseline and historical context. A dirty buffer stays dirty. |
| Release version | Remove only your retention claim, not the live file or anyone else’s claim. Manual versions never age out automatically. |
| Open kept version | Open the retained source and matching context together, read-only. Return to live without changing either version. |
| Edit from here | Start a working branch with checkpoint lineage. A refused first edit must not leave a fork. |
| Restore to draft | After Compare, replace the working source and its owned facets in one undo step, including facet-only changes. Undo and redo leave disk, the saved baseline and independent relationships alone. Use Save separately. |
| Export RDF | Disclose the selected dataset and its RDF statement metadata under D16. State the scope and any unsupported features. |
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

**Identity (D9, including explicit Keep before first edit).** Opening alone
never enrolls a file. An accepted Keep version is also sufficient to
establish identity without editing or saving. Reuse it on the first edit.
Test a refused Keep without creating a binding. Resolve existing identity
before minting one. Two tiles editing the same binding use the same document
ID. A refused first edit creates no binding. Defer local path association for a scratch document until it has a
file. Save As records the parent ID and revision or working generation on the
new lineage only after success. Identical content, a path hint or a second
showing cannot prove lineage. A plain export does not enroll the destination.
Keep move/relink operations distinct from Save As.

**Continuity (D17).** Track the owner's successful move or atomic save as
a deliberate transition, even if replacement changes the file ID. For an
external move, verify a reliable identity in its filesystem scope and the
continuity of the binding. Recheck the old and new locations, access and
competing bindings before rebinding. A same-path replacement, an ambiguous
hardlink, an unavailable or recycled ID or matching bytes alone is not proof.
Suggest candidates by content and metadata; keep the old history accessible
and separate until the user confirms uncertain continuity. A confirmed move
changes the local locator, not the document ID or another device's path.

Test an owner rename, atomic save, proven external rename, unrelated
replacement, duplicate content, cross-volume copy and occupied destination.
Cancellation must not join histories. A concurrent external change still
triggers the ordinary guarded-save check.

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

**Capture settings (D21).** Enable on-save, before macros, before destructive
batches and on-close with outstanding dirty work by default, configurable
per domain. Capture the pre-command generation, not the modified result.
Periodic capture is configurable while dirty; no fixed interval was ruled.
On close retain the draft and its exact base without writing the file.
Test clean close, disabled triggers and restart after closing a dirty tile.
A manual or pre-command checkpoint must not invoke Save. For an external file,
retain the bytes loaded or last accepted, not a fresh disk read masquerading
as the base. Disk is the third input when comparing or restoring. If Save
writes the file but capture fails, report **Saved, version not kept**.
Retry only with the exact inputs; if they are lost, surface that failure.
With on-save disabled report the file result alone.

**Retention quota (D18).** When the limit is known before writing, try only
D19–D21-authorized automatic thinning and recheck actual available capacity.
If still blocked, proceed with the ordinary authorized, conflict-checked
native write. Do not require a second confirmation. Return the partial
outcome above, not “keeping” or “kept”. Identify what filled up and offer
space management and retry of the exact capture when recoverable. If the
inputs are gone, offer a distinct new capture, not a retroactive success.
A failed source write remains a failed Save. Manual Keep never falls back
to writing the file. Do not bypass a vault's own durability or custody
requirements when its storage is full.

Test quota known before Save, exhaustion after the write, successful thinning,
space still held by another claim, a full source volume, a stale baseline
and a newer buffer. A successful file write advances only the accepted base.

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

#### D13. Review before submission

The personal review queue follows [domain adoption D2](2026-11-05_domain_adoption_plan.md).
Keep the proposal ID, authenticated proposer evidence, document identity,
expected revision, requested change, claimed grant and disposition under
personal custody. A queued receipt is not an applied edit. Preserve the
direct trusted path and the existing gate for already authorized actions.

**Concurrent decisions (D20).** Bind each decision to the proposal identity,
exact proposed change and expected revision. Compare causal parents, not
arrival order or wall clocks. Two matching acceptances yield one logical
application; two refusals yield one refusal. A concurrent accept and refusal
surface both decisions for reconciliation. Preserve each actor's evidence.
If not yet applied, leave the conflicted change pending. If already committed,
show its receipt and effects; never erase it or replay it on another device.
Record reconciliation referencing both decisions, with any reversal as a
new authorized operation. Do not claim that replication can undo an external
effect or guarantee exactly-once delivery to an uncoordinated external sink.

At acceptance recheck current authority, grant, scope, target and revision.
Keep original petitioner, authorizing principal and signing device distinct.
An owner's signature cannot stand in for an unverified petitioner. Require
verifiable authority before attributing a replicated assertion to another
principal. Link the durable result to the proposal; never export private
queue entries as document context.

**Done when:** submit on one device, restart and decide on another. Exercise
revocation, stale source, duplicate delivery, concurrent offline decisions
and interrupted acknowledgement. A proposal applies at most once, conflicts
are visible and retry cannot manufacture a second change. Test that queued
content is absent from RDF, checkpoint and ordinary file exports. Replay
both arrival orders for equal and opposite decisions, before and after
application. Confirm the same visible outcome on both peers, one logical
change at most, and a preserved receipt if a reversal is needed.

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
refuses blank nodes. Neither alone encodes this profile. Apply D16 below. Keep attention (focus, selection, scroll, camera)
local. A saved arrangement is a separate deliberate selection.

**Selection (D12).** Each producer declares stable output kinds, schemas
and required dependencies. Resolve the domain's profile, user inclusions and
exclusions, and explicit additions for this capture. Freeze the effective
selection and profile revision with the pending request. Check permission,
availability and storage limits before promising the selected set. A profile
is not a grant to execute, fetch or disclose. Report an unavailable selected
result rather than silently dropping it. Test changing preferences and
removing a producer after Save; neither changes a pending or historical set.

**Default profile (D22).** Apply these defaults to eligible results actually
produced for the captured revision. D12 overrides and disclosure checks still
apply. Keeping evidence does not initiate a lookup, fetch or evaluation.

| Producer output | Default treatment |
| --- | --- |
| Citation or passage resolution | Keep the resolution, target revision and selector evidence. |
| Signature verification | Keep the verdict and its evidence as of the check, not as a present trust decision. |
| Explicitly evaluated computation | Keep the result and exact inputs. |
| Resolved inclusion | Keep the selected result and source revision. |
| Dictionary or lexical lookup | Keep only on explicit request. |
| Incidental inference, preview or suggestion | Rebuild locally; exclude from ordinary history. |

Test each row, an overridden exclusion and an explicitly added lookup.
Historical open must not run effects or silently substitute a newer input.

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

#### D16. Reversible context, not another graph model

The **selected RDF dataset** is the unit of fidelity. Apply D3 selection and
P4 disclosure first. Preserve the resulting dataset, not the entire originating
mere. Keep exact native source separately: graph equality does not require
the original prefixes, whitespace or blank node labels.

Proposed logical fields for the versioned context member, not a frozen wire
layout. Use the family [CBOR codec, D209](2026-11-07_engine_split_plan.md).
Decode to the same RDF terms and statement model the engine uses for live
reads. Do not serialize process-local dictionary IDs or index layouts.

| Field | Required semantics |
| --- | --- |
| Profile and revision | Context profile, selection scope, revision witness and applicable vocabulary or shapes references. |
| Terms | IRIs, blank nodes, literals preserving lexical form, datatype, language and direction where present, and recursively structured RDF 1.2 triple terms. A mentioned triple is not asserted by being mentioned. |
| Graphs | Explicit default graph and named graph inventory, including selected empty named graphs. Share one blank-node identity map across the entire dataset, including graph names and nested terms. Scope it afresh on each independent import. |
| Quads | Subject, predicate, object and graph references. Retain set semantics per graph; never flatten graph boundaries. |
| Assertions | Separate stable statement identities, asserters, graph scope, provenance and status for each contribution. Preserve parallel assertions of one quad. Explicit history can carry withdrawals without reasserting their base triples. |
| Other members | Bind typed evidence and non-RDF producer records by reference. A recorded interpretation does not become an assertion. Apply declared vocabulary mappings only. |

Require deterministic term assignment for a fixed captured identity map,
ordering, encoding vectors and bounded decoding. Reject dangling references,
invalid term positions and conflicting statement IDs. Canonical CBOR makes
a given representation reproducible. It does not canonicalize an RDF graph
under arbitrary blank-node relabeling. Keep the content hash, journal witness,
Resource digest and any RDF proof distinct. Never substitute a CBOR hash
for a signature's prescribed canonicalization.

**Export and reimport contract.** Use the [engine's dataset formats](../../../crates/graph/engine/src/formats/serialize.rs)
and [statement metadata](../../../crates/graph/engine/src/statement_metadata.rs).
Emit standard TriG or N-Quads at the required RDF version, including the
RDF 1.2 reifiers and provenance needed to distinguish contributions. Keep
the vocabulary alignment graph identifiable and compare it separately from
instance data. A plain RDF consumer must recover the disclosed RDF without
a CBOR reader. A Mere-aware importer must also recover the declared statement
semantics. Check RDF equality before any host skolemization or normalization;
if internal IDs change, retain a reversible mapping.

Require at least one lossless standard RDF export and fresh reimport route
for every supported context. Refusing every route fails D16. Choose a
capable writer **and** reader. N-Quads alone cannot express an
empty named graph; a TriG graph block can, but quad-only readers may discard
it. Track graph declarations through the round trip, including an explicit
TriG block and declaration-aware import when the graph has no rows. Where an offered route
cannot preserve the selection, name the missing capability and refuse that
faithfulness claim. A reduced export requires explicit selection. Never
flatten to a single graph, stringify triple terms, invent assertions or
silently lose metadata. A complete retained document including non-RDF
members still travels as a disclosed bundle, not as a bare RDF file.

**Done when:** compare the pinned selection, decoded CBOR, independently
parsed RDF and a fresh Mere import after stopping the source services.

1. Require [dataset isomorphism](https://www.w3.org/TR/rdf12-concepts/)
   (§4.1) with one blank-node mapping across graphs and nested terms. Exercise
   default, named, blank-named and empty graphs; lexical variants, language,
   direction, nested triple terms and parallel statements. Test both formats
   on their common domain and refusal on unsupported combinations.
2. Compare scoped SPARQL bindings, including joins across graphs, and SHACL
   findings by focus, path and source constraint under the same pinned inputs.
   Verify statement IDs, asserters and provenance independently of quad counts.
   In an authorized fresh copy withdraw one of two actors' assertions and
   confirm the other survives. The historical view must remain unchanged.
3. Reject controls that flatten a graph, split a shared blank node, drop an
   asserter, change a literal, promote a derived result or resurrect a
   withdrawn triple. Verify both current-only and explicit-history profiles.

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

**Retention (D11, D19, D21).** Classify events by trigger and claimant.
Use these configurable per-domain defaults for automatic history, by age
at policy evaluation. Intervals below do not overlap.

| Age | Keep |
| --- | --- |
| Less than 24 hours | Every automatic version |
| From 24 hours to under 7 days | One per hour |
| From 7 days to under 30 days | One per day |
| From 30 days to under 1 year | One per week |
| 1 year or older | One per month |

Always protect the newest version from thinning. Manual versions persist
until explicit release. Check every band boundary and sparse histories.
Each claim names its owner (person or authorized domain), event and root.
Check authority for that specific claim. Ownership of a file, possession of
a shared blob or permission to edit does not confer release rights over
other claims. Retention is not permission to read, publish or share. Keep the manual claim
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

**History grants (D32–D33).** Check current Read membership and the exact
Moot, person, version and capture digest. A prefix, a different version
or an earlier vote is not sufficient authority. Seal the disclosed copy
under that version's own reader group. Never attach those keys to an
ordinary Place welcome. Rotate after a withdrawal, verify every surviving
authorized copy, and respect pending and independent holds before retiring
keys. Withdrawal cannot recall already disclosed plaintext.

**Historical access (D14).** Seal new shared content for the current group
epoch. Check current authorization and the history grant at each open and
transfer. Do not give a new member blanket access through an old epoch key.
Deliver only explicitly granted historical material under an appropriate
scope. Removal stops future access through the service and future keys; it
cannot recall old keys or plaintext already delivered.

Decide retirement from outstanding obligations, not a blanket rewrite on
rotation. Apply Stickleback's four holds: decryption reachability, authority
reevaluation, pending causality and offline-member recovery. Account for
all claimants, surviving versions, pending work and other roots. Preserve required keys or reseal
each affected copy, verify it and switch the physical binding durably before
releasing the old one. D5 logical identities stay fixed through rotation.
Test restart at each transition, a missing epoch, a removed member and a
new member granted one old version but denied another from the same epoch.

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
- Recheck the reviewed revisions and authority before apply. D28 keeps the
  replacement in one editor history entry. Refusal leaves both draft parts
  intact. Save, separately, follows the guarded writer's recovery protocol.
  Undo after Save edits the draft against the newly accepted baseline.
- D29: keep a recoverable owner intent for changed facets even with automatic
  retention disabled. Acknowledge only the submitted facet baseline. Preserve
  explicit deletions and restore the accepted facets on reopening. A conflict
  or lost custody must leave unacknowledged facets dirty.

**Done when:** interrupt after each write and before acknowledgement, retry,
reopen and collect. No duplicate event, false success or lost shared member.
An uncached replica can fetch later; a locked or corrupted member cannot pass
offline verification. Editing a historical copy preserves the original. Restore with
a newer owned tag, a concurrent external edit and a withdrawn incoming link.
Verify stale review refusal, paired source and facet undo/redo even with
identical text, Save and restart, and unchanged relationships until a
separate accepted choice.

### P4. Disclose a selection (Eidetic, Turnstone and publishers)

D30 offers two reviewed context outputs. A portable selection reissues
identifiers, lists its omissions and excludes private locators. The exact
choice shows the private identifiers and all required inputs before writing.

Apply D16 to every RDF disclosure. Compare with the **authorized selection**,
not the full private graph. Rebuild disclosed reifiers and check that excluded
facts cannot leak via provenance, nested terms or a graph name.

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

D15 keeps the declaration in ordinary source, not solely in an external
binding. Each native parser must recover the intended kind, target or language,
authored fallback and source span. Require an explicit authoring convention
distinguishable from an ordinary code example. Keep the request inert without
host authorization. Test a native file copied outside the mere: another editor
can read it, and an independent capable host can recognize the intent without
inheriting any permissions, credentials, results or private paths.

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

D1–D36 stand. A signature alone cannot establish the current file base.
The ordinary Stickleback session welcome distributes earlier epoch keys,
so it cannot admit a new document reader as-is. A broad grant prefix is
not an exact historical grant.

Absence of a manifest version stays fixed at v1. D16's fidelity requirement
still applies. Periodic cadence and storage budgets are configurable.

### Still open

- **A real profile in a real window.** Every check below uses test identities.
  Done when Turnstone and standalone Knot each keep, compare, restore and
  release a version of a file on Mark's own unlocked profile, and the version
  appears in the other application through the resident. Knot now asks for
  attesting, signing and payload access. A profile that already allowed Knot
  should have to allow it again; that prompt has not been seen live.
- **macOS.** The shared crate and both applications have not been run there.
- **Linux windows.** The resident's exchange ran on Linux; the application
  windows have not.
- **A visited document with no local file.** D35 lets a visitor copy the
  version they were sent. There is no one-step command for it.
- **A version that needs other stored bundles** stays on the device that kept it.

## Findings

2026-12-13: Mere's serializers already project TriG and N-Quads, with
separate explicit-history paths. The ordinary contribution importer can
skolemize blank nodes and removes the alignment graph. A quad iterator
alone cannot retain an empty named graph. An independent in-memory CBOR
probe with PyOxigraph 0.5.14 preserved ten quads and two asserters through
both syntaxes; flattening or dropping an asserter failed comparison. This
checks feasibility, not the proposed Mere codec or the full D16 gate.
The probe's default TriG store load and dump both lost an empty named graph;
restoring the explicit graph inventory preserved it. A successful parse
alone is insufficient.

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

- 2026-12-22, applications (P1–P5). Turnstone gained the missing parts:
  recognizing a moved file, two tiles on one document, Edit from here, each
  changed relationship offered alone, chosen results, kept signature checks,
  vault documents and device exchange. Under D36 the implementation then moved
  to `knot-versions` in the Knot repository. Turnstone keeps its graph, Place
  route, note profile publication and relationship edits. Standalone Knot has
  Keep version, Version history and kept dictionary results. It uses the same
  authority and format in its own store. Histories meet through the resident
  and are offered to the person, never merged on their own.
  Before the move 73 selected Turnstone tests passed; after it 50, because the
  moved tests now run in Knot (393 desktop, 40 shared crate, 82 document).
  A Windows Knot window on a test profile showed the new controls.
- 2026-12-22, two machines (P3). T-PC (Fedora) and X-PC (Ubuntu) exchanged two
  signed versions through Graphshell's resident over a direct private address.
  X-PC fetched every body, rebuilt both exact roots, saw T-PC release the first
  and reopened the second after T-PC's process had exited. The documents and
  identities were disposable. Commands are in Graphshell's engine binding plan, E6.
- 2026-12-22, P2: a kept result reads the same on a second device after its
  extractor changed version and was then removed. This ran as two stores in one
  process, in `knot-versions`.
- 2026-12-22: Pandect's `document::history` holds the record a person's devices
  exchange: the signed version, its contents in 512 KiB pieces, and signed
  releases. An adopting device must reproduce the exact root its owner signed.
  Records fold to the same result in any order, and a release spares bodies
  another version still uses. The engine's `checkpoint/vectors` fix the exact
  version one context bytes, closing the conformance vector item above.
  All 123 Pandect library tests and the five checkpoint engine tests passed;
  one opt-in browser test was not run. Delivery between devices is Graphshell's
  and Turnstone's and is recorded when their suites pass.
- 2026-12-13, physical results (D31–D34). Three separate gates passed.
  The resident review result is below. Windows sent Chrome's returned
  collection to Fedora over direct Murm QUIC. Fedora verified the nested
  collection before acknowledgement, and a fresh process reopened it
  offline after both participants exited. See Graphshell E6 for the
  initial acknowledgement timeout and repair.
- A Djot publisher and two independent reader profiles on **two Linux
  machines** exchanged live Moot authority on Place. Offers, prekeys,
  sealed deliveries and receipts were separately transferred files.
  Cross-recipient and stale access failed. After withdrawal the removed
  key failed on the replacement; the publisher retained the old version
  key until it verified the remaining reader's replacement receipt.
  Ordinary Place state stayed unchanged. This is a headless test of
  version grants and rotation, not automatic distribution of those files.
  Both physical pairs used Murm D46 without port mapping.

- 2026-12-13, P3: `pandect::document` interruption checks exercised 54
  before/after store boundaries (22 refused writes, 32 accepted), including
  retry after a durable change but before its acknowledgement, two documents
  sharing physical content, an unshared asset, release and collection.
  These inject errors and restart a real directory owner; they do not
  simulate hardware power loss. A delayed private fetch refused absent and
  wrong keys and a withdrawn child. The receiver reopened with its own key,
  kept the old copy when its replacement was corrupt or permission was
  refused, then reopened after each authorized copy retirement.
  Another 32 cuts covered public collection delivery and 28 covered
  private resealing and copy retirement. A public root was absent or
  complete; old or replacement keys always opened the whole private
  version. Retries converged on one surviving copy of each payload.
  Total: 114 injected interruptions across the four paths.
- 2026-12-13, P4: a new Chrome profile received a native public selection,
  retried it, and a second process read the retained note, passage, SVG and
  N-Quads from IndexedDB with the archive route disabled. It re-exported
  the same public rows. A fresh native directory verified them offline.
  The native suite also refused an absent or altered nested image, a denied
  schema or grant, wrong dependency and exceeded depth, count and size
  limits. It checked distinct derivative identity, omission of unrelated
  data and byte-for-byte unchanged private storage. This tests Pandect's
  disclosure and replication APIs, not a new interchange format.
  With each required role individually withheld, both exact public and
  group exports refused. With permission, Vim independently opened and
  wrote the Markdown and Djot files byte-for-byte, including CRLF.
  Pandect: 120 library tests passed, plus the opt-in browser return test.

  Reproduce from Mere with an empty output directory outside the repo:
  set `MERE_TEST_OUTGOING` to its `outgoing.json`, run
  `cargo test -p pandect --lib -- document::`, then build
  `cargo build -p pandect --target wasm32-unknown-unknown --example checkpoint_receiver`
  with `--cfg getrandom_backend="wasm_js"` in RUSTFLAGS for that build.
  Use matching `wasm-bindgen --target web --no-typescript --out-dir <output>`
  on the example cdylib. Run
  `python crates/system/pandect/examples/checkpoint_browser.py <chrome> <output>`.
  Set `MERE_TEST_RETURNED` to the resulting `returned.json` and run
  `cargo test -p pandect --lib -- reopen_browser_export_in_a_new_directory --ignored`.
  The JSON records are test plumbing. Only the verified closure is imported.

- 2026-12-13, D31 and D34: Windows and Fedora residents with separate
  sealed wallets exchanged the review and signed receipt over direct
  private QUIC. The deciding device could not acknowledge another device's
  edit. A fresh offline process reopened the same operation after both
  participants exited. This checks the resident using a test draft.
  See Graphshell's engine binding plan E6 for the two-host commands.
  The separate collection and Place tests have their own results in E6
  and Turnstone's Place plan respectively; a review receipt proves neither.

- 2026-12-13, P1: Graphshell's `DocumentParts` adapter and Pandect owner
  passed all five host checks, including offline binary, required multipart,
  sealed revision and graph-native reopen, and refusal when the selected
  generation, assets, facets or saved base change. A missing stylesheet
  cannot become an implicitly smaller document. This qualifies the shared
  contract, not the UI of an arbitrary third-party editor.

- 2026-12-13: Native Markdown and Djot, D28–D30. The tile tests exercise
  Compare, Restore, undo, redo and a separate guarded Save in each format
  with custody unlocked and locked. The owner check covers identical text,
  explicit facet removal, Save with automatic keeping disabled, reopening
  and recovery after an interrupted write. A prepared same-byte change
  without a writer acknowledgement is not evidence of a successful Save.
  The export checks review reduced and exact selections, refuse changed
  choices and reopen public members separately from the private store.
- D31: Two local Graphshell residents with separate sealed wallets exchanged
  a proposal, decision and owner receipt over the personal route. The peer
  reopened the receipt with the origin stopped. Admission and wrong-device
  controls refused. Turnstone separately tested the guarded owner edit and
  receipt retry without saving. A paired decision alone never writes a file.
- D32–D33: Three local Place participants exchanged signed Moot changes on
  live lanes. The offer, prekey, sealed delivery and replacement receipt
  are explicit file exchanges. Keep the publisher's signed offer to locate
  a withdrawal after releasing personal history. It confers no grant.
  The test verified ordinary Place key separation, withdrawal, refusal of
  the old receipt, retained decryption until replacement verification and
  retirement afterward. The physical results above extend this loopback test.
- These checks supersede the earlier gaps below for native file tiles.
  The later host, interruption, transfer and offline P4 checks above
  extend this evidence. They do not establish per-editor UI integration,
  hardware power-loss recovery or every order of distributed reconciliation.

- 2026-12-13: D28 checks on the local supplier changes exercise a real
  Markdown and Djot tile, Restore after Compare, Ctrl+Z and Ctrl+Shift+Z,
  Save after custody locks, and another undo against the new saved base.
  The owner checks include a facet-only removal with identical text, keeping
  the resulting draft, and stale source, baseline, graph, disk, or released
  event rejection. These are component tests with test identities.
- Mere `bfba0287b` verified a public export from a reopened directory without
  the source store, including recipient refusal. Signed review tests distinguish
  the petitioner and listed device, recover a lost application acknowledgement
  and preserve conflicting decisions. Eidetic `0f207a3a` inventories held seals
  across restart and verified retirement. These checks do not establish paired
  delivery, production grant enforcement or rotation of a live group.

- 2026-12-13: The published custody and engine implementations passed 268
  Eidetic tests and 207 Mere tests (97 engine and 110 Pandect, one engine
  test ignored). The engine checks include an independent parse of each RDF
  syntax. Graphshell supplies the producer binding and retained-pane polling.
  Knot's document, catalog and endpoint suites passed 89, 13 and 129 tests.
  The personal Turnstone owner stages the working revision, saved base,
  selected RDF, native note profile and selected available evidence. The
  editor can inspect, compare or release a retained version. A two-format
  tile test reopens a draft after its live profile has been removed, using
  a test identity and an epoch sealer. The Windows scenarios instead use
  disconnected custody and check guarded saves under D27. See Turnstone's
  synthesis plan, “Checking the authoring tiles,” for the commands.
- Qualification still requires producer coverage beyond these file routes,
  live resident evidence and custody lifecycle checks, paired review and
  reconciliation, Save of changed owned facets and completion of P4. The local signed retention log does not demonstrate
  cross-device delivery. The source-only file export does not qualify P4.

- 2026-12-13: The engine and Pandect library suites passed with the local
  Eidetic custody changes (97 engine, one ignored; 109 Pandect). The
  directory-backed check reopens the multipart source, saved base, owned
  facets and dependencies without the live file. Other checks cover
  interrupted writes and admission, scoped export, independent withdrawals,
  review conflicts, quota refusal and calendar thinning. These exercise
  owner APIs and fixtures. They do not establish paired delivery, native
  restore, device convergence or coverage of every producer.
- D27 applies to a guarded native write that is already authorized when
  personal history is locked. Keep version still requires custody. A
  disabled on-save trigger reports just the native result.

- 2026-12-13: D23–D26 settled the representation, UTC sampling, custody
  transition and markup conventions. The new engine tests exercise both
  RDF syntaxes, fresh blank-node scope, scoped joins, current attribution,
  empty graph inventory and refusal of a lossy route. These are engine
  checks, not qualification of a complete tile.

- 2026-12-13: D17–D22 record continuity, retention quota, independent claims,
  concurrent review and configurable presets. D14 retirement follows active
  holds. Implementation and qualification remain open.

- 2026-12-13: D13–D16 and explicit Keep before editing recorded. Faithful RDF
  export and graph behavior are required for D16; qualification remains open.

- 2026-12-13: D9–D12 recorded and receiving plans aligned. The Save recovery,
  thinning and evidence-selection checks are requirements, not test results.

- 2026-12-13: D5–D8 recorded; v2, reconstruction, interpretation and restore
  requirements added to the receiving plans. Implementation remains open.

- 2026-12-12: D1–D4 recorded and receiving responsibilities mapped. All five
  implementation phases remain open.
