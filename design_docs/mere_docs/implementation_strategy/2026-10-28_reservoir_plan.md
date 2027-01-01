# Reservoir: shared meres held by the device resident

**Status: in progress, 2026-12-31.** D5–D14 separate the common graph from domain histories. D2's before-association and pairing handoff and D3–D4's owner controls remain separate from app routing.

2026-10-28: cut from `2026-09-23_reservoir_plan.md`, archived in `archive_docs/2026-10-28/`. V1 and the native session contract of V2 are landed; V2b steps 1 to 3 are landed; V3 (archive), V4 (access and ambient route enforcement) and V5 (client-first embedded ownership) have integrated resident implementations qualified by route and real-process fixtures. Open: V2's headed browser scenario verdicts, V2b steps 4 and 5, the consumer gates (archive controls, trusted owner controls, daemon and embedded registration with actual startup), product ambient presentation, installed-daemon qualification, the Cleromancy C1 browser wall and the personal-facts domains.

**Original scope:** giving each data domain one mere and making every mere of an identity openable by any of that identity's applications, held by the device resident as sessions with a graph journal and an Eidetic archive. Opened by Mark on 2026-09-23: "each data domain deserves its own mere. that isn't the same as every app getting its own mere, like two browsers should share a mere if you ask me" and "all apps should be able to access any of an identity's meres by default (at least exceptions should have a really good reason)". Asked where Cleromancy's mere should live, he chose "Mere change first".
Not here: V2b step 4, Graphshell's one-tree cutover, and the Graphshell-side page migration: `2026-10-28_graphshell_host_plan.md`; motion, channel and replay: `2026-10-28_dynamics_grammar_plan.md`; shared editing contracts: `2026-10-28_scenograph_editor_plan.md`; Cleromancy's own consumer plan (`repos/cleromancy/design_docs/2026-11-01_divination_mere_plan.md`), which owns the final C1 verdict and the later C4 card ambient presentation; sync, branch and merge of meres across the identity's devices, which rides Stickleback personal sync and codicil lineage (tracked, not scheduled); each consumer's own move of app-private sessions (Turnstone's browsing domain, Knot's notes, Woodshed), which its own plan carries.

Receipts from this plan's runs go to `archive_docs/<date>/`, never into this
plan (DOC_POLICY §8). Evidence that matters is a test in the repository or a
line in Findings.

## Decisions

- **D1. Personal default (Mark, 2026-12-30).** Refines the choice of home for authored data in [domain adoption](2026-11-05_domain_adoption_plan.md#decisions). “default by persona. if it's a new persona, there you go, new mere. if you want access to your persona's mere, link your persona, reconcile with the rest of your personal mesh, etc.”

  Links: area The stack · draws on stack.2, domain-adoption D9 · plans reservoir · summary Default to the persona's mere across apps and reconcile on linking the persona.

- **D2. Start locally and choose at pairing (Mark, 2026-12-30).**
  Refines D1. “the default is to create a local mere for this app's use. when you associate the app with your identity by pairing it with one of your devices (like expanding the circle), determine whether you fold that mere into another or keep using it. if you haven't saved anything, you can just link the app to one of your existing meres (meaning you replicate a mere locally to use for the app's storage) or make a new mere for the app”

  Links: area The stack · draws on domain-adoption D9 · amends reservoir D1 · plans reservoir · summary Start with a local mere. On pairing keep or fold saved work, or link a local replica or create a mere if empty.

- **D3. Choose which apps can open each mere (Mark, 2026-12-31).**
  Refines V4. Asked about direct access for admitted first-party apps,
  with ambient access opt-in. “Keep that default and offer a restricted mode per mere where only named apps may open it. (Recommended)”

  Links: area The stack · draws on reservoir D2 · plans reservoir V4, reservoir V4a · summary Preserve first-party default access and offer a named-app restriction on each mere.

- **D4. Scope an app decision to a machine or across devices (Mark, 2026-12-31).**
  Refines D3. “Offer both “this app on this device” and “this app across my devices,” with a preview of affected devices. (Recommended)”

  Links: area The stack · draws on reservoir D3 · plans reservoir V4a · summary Preview and manage a mere's app access on one device or across the persona's devices.

- **D5. Persona graph (Mark, 2026-12-31).** Refines D1 and D2, replacing the 2026-09-23 one-mere-per-domain rule. “yeah, one common graph per persona by default, independent histories and validators, optional additional meres.”

  Links: area The stack · amends reservoir D1 · draws on reservoir D2, domain-adoption D9 · plans reservoir · summary One graph per personal home, with independent domain authorities.

- **D6. What is durable (Mark, 2026-12-31).** Applies D5. “Keep cross-domain links and stable references in the common graph. Include facts disclosed by owners at read time, subject to access. Keep native records and histories in place. (Recommended)”

  Links: area The stack · draws on reservoir D5 · plans reservoir · summary Link stable references and combine current disclosures at read time.

- **D7. Restricted endpoint (Mark, 2026-12-31).** Refines D3. “Show that there is a restricted target, with no identifying details or traversal. A link never grants access. (Recommended)”

  Links: area The stack · draws on reservoir D3, reservoir D6 · plans reservoir · summary Reveal existence at a readable source, never the protected endpoint.

- **D8. Extra meres (Mark, 2026-12-31).** Applies D5. “Give each Mere its own links, domain records, permissions and sync choices. Keep existing records in the default. Choose another Mere explicitly when opening or creating material. (Recommended)”

  Links: area The stack · draws on reservoir D5 · plans reservoir · summary Make independent homes explicit and preserve previous identities.

- **D9. Partial coverage (Mark, 2026-12-31).** Applies D6. “Serve the permitted parts, label coverage incomplete, and refuse writes that require unavailable owners. (Recommended)”

  Links: area The stack · draws on reservoir D6 · plans reservoir · summary Availability is per owner.

- **D10. Cross-mere assertion (Mark, 2026-12-31).** Refines D7. “Keep the assertion with its source. Resolve the target only when independently accessible and never replicate its contents through the link. (Recommended)”

  Links: area The stack · draws on reservoir D7 · plans reservoir · summary Store the assertion only at its source.

- **D11. Replication choice (Mark, 2026-12-31).** Applies D2 and D8. “Start on this device. Offer explicit personal-mesh replication per Mere, leaving existing synced data alone. (Recommended)”

  Links: area The stack · draws on reservoir D2, reservoir D8 · plans reservoir · summary New extra homes start local.

- **D12. Creation and management (Mark, 2026-12-31).** Applies D3 and D8. “Also let admitted apps create a local Mere directly. Reserve permissions and replication for owner controls.”

  Links: area The stack · draws on reservoir D3, reservoir D8 · plans reservoir · summary Applications may create local homes but cannot grant access or replication.

- **D13. Concurrent permissions (Mark, 2026-12-31).** Refines D4. “Apply the narrower access while policies disagree, flag the conflict and require the owner to reconcile it before widening. (Recommended)”

  Links: area The stack · draws on reservoir D4, reservoir D12 · plans reservoir · summary Intersect concurrent access choices until the owner resolves them.

- **D14. Replication coverage (Mark, 2026-12-31).** Applies D9 and D11. “Sync links and each supported history, show which owners are local or unavailable, and keep unsupported records in place. (Recommended)”

  Links: area The stack · draws on reservoir D9, reservoir D11 · plans reservoir · summary Keep the native histories under their own rules and report actual coverage.

D1 describes a home in the personal mesh. D2 settles when an application
uses it. First use works before association. A person can keep a separate
mere after pairing, and two applications can use the same one. There is
no automatic consolidation at sign-in. A device-local copy of an existing
mere retains that mere's identity. Device preferences stay local.

## Constraints

- **Shape.** One owner: the reservoir source owns every mere's stores and serializes authoritative mutations per mere, and each attached application gets its own session adapter with its own caches and notice cursor. An admitted first-party application of the identity can open a mere in Default mode unless denied. D3 adds Restricted mode. Explicit denial wins over default and ambient grants. Ambient material crossing into another application's ambient level needs a separate opt-in per mere and per application. No daemon is required: a standalone application embeds the resident library when it owns the whole process, and with djinn running it is a client and never opens the stores itself. App-private settings and caches stay under each application's root. From: `archive_docs/2026-10-28/2026-09-23_reservoir_plan.md:337-368`.
- **Historical layout retained in the personal default (rulings 1, 2, 30; refined by D5).** The reservoir lives under `<shared root>/personas/<persona>/reservoir/`; a data domain has a stable identifier such as `divination` and exactly one mere; its route is `mere/<domain>`, one route per mere (ruling 20). From: `archive_docs/2026-10-28/2026-09-23_reservoir_plan.md:727-736,800-806,859-862`.
- **Sessions and the log (rulings 3, 6 to 16).** Turnstone's lifecycle lives in pandect and every application adopts it; sessions persist in Turnstone's layout through muniment's directory backend, one entry per key, the journal as an append-only file; the full Alembic log records graph mutations plus view and projection changes as a parallel stream, never merged into the journal; an entry names a structured author (kind, id, version, application supplied by the resident); view state lives in the session; trash is a manifest flag; checkpoints are written on last detach and every 1,000 entries, the count a setting to be tuned by measured replay cost. From: `archive_docs/2026-10-28/2026-09-23_reservoir_plan.md:426-430,731-784`.
- **Undo, replay and edits (rulings 11, 17 to 19, 31 to 33, 44 to 48).** Undo reverts the undoing author's own latest change, undoes the parts nobody touched since and reports what was kept, and steps back twice on repeat; replay journals what was minted so exact replay needs no clock; edits name nodes by stable id and are accepted at any revision in arrival order; lifecycle steps name the session by id and land only if the card offers them as it now stands; the replay check is clock-free through `Graph::to_snapshot_at`, and visit stamps and every other field keep their exact comparison. From: `archive_docs/2026-10-28/2026-09-23_reservoir_plan.md:764-767,785-799,863-890,958-1023`.
- **Graphshell's mere surface (rulings 5, 34 to 43).** The mere view is a Graphshell component built on Cambium in `graphshell/host/crates/views/mere-view`, host-fed with one route adapter in `graphshell::mere_route` (behind the `mere-route` feature); Graphshell presents it beside the canvas, which stays its editing surface; a switch is not recorded; a relation shows its kernel family as its kind until a mere holds Knot's catalog. From: `archive_docs/2026-10-28/2026-09-23_reservoir_plan.md:545-650,737-745,891-957`.
- **Stop rules.** The reservoir source holds no product vocabulary; a domain's writes are validated by the owning application's domain authority composed into the resident (Cleromancy's is the next). Nothing here merges distinct network identities. No persistence format beyond the ruled ones; the shared root's identity rules stay as they are. From: `archive_docs/2026-10-28/2026-09-23_reservoir_plan.md:705-718`.
- **No bypass.** No application bypasses its domain validator, invents a second durable owner or calls a local snapshot reopen reservoir adoption. An admitted application label grants route access, not permission-management authority; `MereRoutes::set_access` is trusted owner configuration. From: `archive_docs/2026-10-28/2026-09-23_reservoir_plan.md:155-179`.
- **Verification wall.** Each receipt names the Mere revision it measured; two-process receipts use real processes, not an in-memory composition presented as two. From: `archive_docs/2026-10-28/2026-09-23_reservoir_plan.md:719-724`.
- **Dependency boundaries.** V3 to V5 do not wait for retirement of Graphshell's old page; when one is taken up it names its actual session, route, identity or owner dependency and the proof it adds. From: `archive_docs/2026-10-28/2026-09-23_reservoir_plan.md:147-154`.

## Phases

### Common graph and explicit homes (D5–D14, 2026-12-31)

- **Catalog.** Keep the persona's stable default and additional named homes.
  Open previous catalogs without moving records, changing vaults or widening
  access. Reopen two stores of the same domain with distinct histories.
- **Relations.** Keep stable cross-domain references with their source.
  Project current disclosures only. Verify a denied source disappears and
  a denied target reveals neither an address nor a traversable identifier.
  Revoke after open; check locked and missing authorities independently.
- **Resident.** Exercise explicit creation and choice from the app side.
  Route by home and domain, check owner validity at use, and keep ordinary
  defaults compatible. Verify local versus mesh choice, independent
  restart and a failed write. Linking never grants a route or transfers a body.

- **Policy.** Initial app creation accepts a name, never a permission list
  or replication request. Use D3's existing admission rule. Merge access
  decisions only on the verified personal lane. Keep concurrent choices,
  intersect allow lists and combine denials. An explicit owner decision on
  the displayed choices supersedes them. Reject stale previews, preserve
  the conflict on restart and ignore replay after reconciliation.
- **Coverage.** Exercise independent devices, a local-only destination and
  a travelling assertion and withdrawal. Advertise an owner's actual
  history mode separately from the home's replication preference. Do not
  promote an unsupported log to a graph or claim receipt at another device.

### Choose a home at pairing (D1 and D2, design only)

A mere gives work a lasting address, history and set of participants
independent of the application that opened it. The **reservoir** is the
person's governed set of meres. An app needs a working home for saves.
It may also read other admitted sources. A notebook, a saved query, a
field, a pane and a second view of the same work need no new mere.

**First launch.** Create a local mere for the app's use. Turnstone can
save the first clip offline and reopen it after restart without requiring
a persona. Show **On this device** and **Pair with my device**. Keep the
original authorship of local work. Use the
[identity and carrier rules](../technical_architecture/2026-11-06_domain_contract.md#mere-identity-and-carriers-2026-11-10)
and the [application experience plan](2026-11-04_application_experience_plan.md)
for unassociated work. A locked or temporarily unreachable paired home
is a recovery state. Never manufacture another identity or route around it.

**Pairing.** Pair through an existing device, confirm which identity and
persona are involved and show only disclosed, compatible destinations.
Keep device association, choosing storage and allowing live observations
as separate decisions. The following labels and safeguards are proposals.

| Local work | Choice | Meaning after completion |
| --- | --- | --- |
| Saved | **Keep this mere** | Continue saving to the same mere. Associate it with the chosen identity under the owner's policy. Its address and history survive. Show replica coverage separately. |
| Saved | **Fold into…** | Preview how the selected mere will receive this work. Reconcile through the owning domains. Use the destination for subsequent saves only after verified completion. |
| Empty | **Link existing…** | Replicate the selected mere locally for app storage. Reuse an admitted local replica when present. A remote reference or temporary view alone cannot complete Link. |
| Empty | **New mere** | Establish a separate mere for this app under the chosen identity. Reuse the empty local store if compatible. Do not leave an extra empty home in the reservoir. |

Determine **empty** from the owner's durable state, including retained
clips, drafts, pending operations and recoverable history. An empty
canvas or a zero-result filter proves nothing. Exclude disposable caches
and app preferences. On doubt protect the work. If a save arrives during
Link or New, stop before switching and offer Keep or Fold. With no
compatible target, explain why and keep local use available. Deferring
the storage choice leaves the local binding intact.

**Proposed handoff.** Show source and destination, coverage, expected
changes, refused kinds, unresolved links and conflicts before committing.
Recheck both revisions, authority and destination compatibility at commit.
For Link, expose replication progress and gaps. Require a usable local
replica with a verified restart and an admitted write route for the app's
work. A missing attachment stays explicitly unavailable. Do not equate
the graph frontier with complete local material.

For Fold, preserve distinct identities and provenance. Use the domain's
reconciliation where histories share a lineage. Across distinct histories,
require an explicit import supported by both owners, with a durable
source-to-target correspondence for references that must change. Report
ambiguities. Equal titles and equal bytes alone never authorize a merge.
Keep original references resolvable within their disclosure limits.
If a domain cannot preserve meaning or resolve conflicts, leave the
source usable and the handoff incomplete. Never replay arbitrary domain
logs against a different root.

Stage the handoff under a resumable operation identity. Record accepted
work so retry after interruption cannot duplicate a clip. Reconcile any
later writes before changing the app's binding. Reopen and verify the
destination, then switch once. Report any already accepted work even on
partial failure. Cancellation before commit preserves both histories.
Retirement of the original needs a separate decision. Removing a device
or wire must never delete an entire mere.

**Catalog work.** Distinguish a stable mere identity, a device replica,
the app's current save destination and the domain authorities registered
there. Keep old IDs and links valid. Allow separate meres of the same
domain and reuse across apps without deriving a new ID on association.
Resolve opens and joins by the chosen identity of the mere. Keep one
writer per mere and check the domain owner for each mutation. A single
home on screen can combine several compatible readings during migration.
D2 does not prescribe a mixed-domain log, change the storage format or
permit an unsupported fold. The app's existing save target remains
visible even when the person browses a different mere.

**What the canvas may show.** Expose a bounded catalog, available
readings, origin, revision, coverage and permitted operations. The host
may know a reference exists, lack its bytes, have the bytes without a
viewer, or display them without write access. Return each answer separately.
Omit undisclosed references even from totals, edge stubs and suggestions.
Use an anonymous unavailable endpoint only where its existence is
disclosable. Keep first-party defaults, explicit denials and ambient
grants under V4. Pairing, viewing the same graph and choosing a save
destination supply no live wire or action grant. Graphshell's
`2026-12-19_pane_workspace_plan.md` W3a and W4a own presentation.

**Done when** two real devices exercise all four choices, restart offline
and then reconcile. Link the same mere from two apps and observe one
accepted edit once in each. Keep two same-domain meres independent.
Test a locked identity, a concurrent first save, revoked access during
replication, an interrupted fold and retry, incompatible domains and
a protected cross-mere reference. Compare before and after addresses,
history, content, application binding and access. Verify that cancel
and an unsuccessful switch lose no local work.

#### What joining gives a machine

**Proposed admission checks.** Use Dramatis's machine joining and
custody flows. Keep these decisions visible even if the app presents
them in one short sequence. An app on an already joined machine needs
its own approval, without another device enrollment.

| Decision | What carries over | What needs a separate check |
| --- | --- | --- |
| Join a device | Same persona, listed machine with its own signing authority | Confirm the intended peer on both machines in trusted UI. A machine that can introduce a peer may still lack the root's power to authorize it. Notify the owner and provide a removal path |
| Approve an app | Only the approved program, profile, machine and purposes | Verify the requesting program at use. A display name, URL, guest or imported layout cannot inherit that approval |
| Link, Keep or Fold | The selected storage relationship and covered data | Show which data leaves this device, which other devices can receive it, and which already admitted apps could open it. Recheck the owner and domain before transfer |
| Read or write | Only what the receiving source admits | Verify each operation, including access to retained material. Independent vaults need local unlock. An offline copy may be sealed or incomplete |
| Connect a control | Just the approved reading to the named recipient while valid | Check both ends on delivery. An action, further export or ambient presentation needs its own authority |

**Important consequence of V4.** A new mere is a useful boundary for
organization and replication. Under first-party default access it does
not by itself keep another admitted app out. Show effective readers
before Keep or Fold, including any widening and the effect of existing
denials. Do not quietly drop a restriction at the destination. Show the destination's mode and scoped app rules under D3 and D4.
Offer a restricted destination only if the owner can enforce it. If
the intended boundary cannot be maintained, stop and offer local use.
Never describe pairing alone as granting private access to just one app.

**Before association.** Maintain local provenance. A local mere needs
a supported durable storage path even when the app lacks a persona.
Use an admitted local protector for sensitive saves. If unavailable,
explain what remains pending and protect unsaved work without claiming
it is durable. Do not invent an app signing identity or write protected
data in the clear. A locked paired vault cannot fall back to this path.

**Loss and recovery.** Show the latest known device list, last sync,
permission expiry, replica coverage and independent unlock requirements.
Removal stops new service on informed peers. Offline peers may learn
later and previously disclosed plaintext cannot be recalled. Recheck
the signed removal boundary and current permissions before accepting
queued work. Preserve authorized history. Keep or quarantine unresolved
work for owner review. Distinguish removing a program, a device, a live
connection and a replica. Recovery of a persona does not recover missing
data, unlock an independent vault or reapprove another device's apps.

**Done when** a newly joined machine can open an authorized replica
without holding the root. Another executable under the same display name
gets nothing. Test an independently locked vault, stale offline grants,
expiry and removal during replication, then reconnect a removed device.
Repeat a restore with and without a surviving authorized replica. Confirm
what is recoverable and what remains sealed or missing. A launch
approval check in a fixture alone cannot qualify the installed path.

### V2r. Sessions: the headed browser verdicts and browser persistence
V2's native and session contract is landed. The recorded browser run did not give a verdict on its three scenarios because the Browser pane was hidden and the frame pump never ticked; the verdicts wait for Mark's next visit with the pane open. The browser stores at open and at capture only, so an intent between them stays unsaved until the next capture batch, and no reservoir-backed browser persistence exists yet.
- Done when: the three headed scenario verdicts are recorded with the Browser pane visible.
- Needs: Mark's visit with the Browser pane open.
- Rulings: 26, 29
- From: `archive_docs/2026-10-28/2026-09-23_reservoir_plan.md:9,119-131,1359-1360,1385-1390`

### V2b-5. Graphshell's mere panel
The panel is the component in Graphshell's tree, fed from its `MereHost`: switching sessions reopens the canvas on the chosen one, and the panel can hide its own graph where the canvas shows it. In the browser it must mount the sessions, graph and archive projections from the same admitted resident route, synchronize its canvas and perform the advertised owner intents; a pacing verdict is part of the gate. A new native witness or retiring dead source does not establish the panel.
- Done when: the Browser pane's `read_page` lists the panel's sessions, steps and node targets; a step taken from the panel that changes the mere is recorded with `graphshell`; a headed Chromium capture shows the panel beside the canvas.
- Needs: V2b step 4 (`2026-10-28_graphshell_host_plan.md`, T4); V3 to V5 contracts.
- Rulings: 5, 38 to 41
- From: `archive_docs/2026-10-28/2026-09-23_reservoir_plan.md:132,631-637,1078-1080`; `archive_docs/2026-10-28/2026-09-25_graphshell_one_tree_plan.md:2250-2257`

### V2b-c. Consumers embed the view
No application keeps a mere view of its own. Knot's step 8 and Cleromancy's C1 embed the component and record the embedding against V2b's conditions; Turnstone adopts in its own plan and, pinning an older mere, adapts to `Author` when it repins.
- Done when: the consumer plans record the embedding against V2b's conditions.
- Needs: V2b-5.
- Rulings: 34
- From: `archive_docs/2026-10-28/2026-09-23_reservoir_plan.md:7-9,524,640-650,1186`

### V3. The Eidetic archive: consumer actions

**Scope (2026-12-13):** [Document checkpoints](2026-12-12_document_checkpoints_plan.md) P1–P4
retain a single document and selected context under C8. They neither start
a whole-session archive nor depend on the replay checkpoint interval.
Keep existing graph codicil redaction intact. A private retained revision
and an export derived for another reader have different disclosure rules.
D8's document restore is not a session rewind or whole-graph import. The
resident coordinates one recoverable source-and-owned-facets outcome and
records separately authorized relationship changes. Under D10–D11
the resident resumes durable capture requests after restart without the
original tile. Keep staging holds through verified admission. Fold releases
against individual retention events, never the replay interval or a whole
archive. An automatic release cannot discard a surviving manual claim. D14 also
protects the epochs needed by surviving claims. Require verified replacement
copies or retain their keys. A shared archive is not a grant to prior history. An archived neighbor
does not become writable just because it is visible.

Under D18–D21, protect the newest version and independent claims before
reclaiming space. Thinning may release an eligible automatic claim while
freeing zero bytes. Report actual capacity to the saving owner. Retire keys
only after checking decryption, authority, causality and offline holds.

Save a session as a codicil, open a codicil as a session, fork on edit, compose; the resident contract is qualified by route and real-process fixtures. Consumer UI must expose these actions, and installed or product acceptance is separate. The expanded personal-sync reopen test hung for over two minutes in the V3 lane and its cause is unresolved, so the expanded Graphshell gate is not complete.
- Done when: a session saved as a codicil reopens byte-for-byte as a new session; browsing a codicil is read-only; editing a thawed codicil produces a fork; composing two codicils records both in the lineage; a consumer UI exposes the actions.
- Needs: a consumer UI that exposes the actions.
- Rulings: 27
- From: `archive_docs/2026-10-28/2026-09-23_reservoir_plan.md:119-120,133,651-664,1057-1060`

### V4. Access and ambiance grants: owner controls and ambient presentation
Route enforcement is qualified. Trusted owner controls and actual opted-in material in a product's ambient tier remain consumer work.
- Done when: in Default mode an admitted first-party application opens a mere with no prior mere grant absent a denial; a recorded denial refuses the route before any product endpoint opens; material from mere X appears in application Y's ambient tier only after X is opted in for Y, while Y can still open X explicitly.
- Needs: a consumer with an ambient tier.
- Rulings: 20
- From: `archive_docs/2026-10-28/2026-09-23_reservoir_plan.md:134,665-679`

### V4a. Inspect and change access to a mere

**Design under D3 and D4.** The trusted owner asks who can use this
mere, which operation each can perform, how that authority was obtained
and which paths a change will leave open. Graphshell's
`2026-12-19_pane_workspace_plan.md` W4b presents the results on the
canvas. The same answers must be available without a canvas.

#### What a rule means

- **Default.** Admitted first-party apps may open the mere unless
  denied. Show that rule even when the current app list is empty. A
  subsequently admitted app can qualify without another mere edit.
- **Restricted.** Only named apps pass the mere's app check. On entry,
  preview a concrete list. An app newly admitted to the machine does
  not join the list automatically. A name means the verified app
  identity. The local launch approval still has to match the program,
  profile, device and limits. Preserve an independent owner recovery
  surface even with an empty list.
- **Ambient.** Allow showing material outside an explicit visit only by
  opt-in. Restriction and denial apply to direct and ambient routes.
  Removing the ambient grant alone preserves eligible direct use.
  Preview widening when returning to Default, including any stored
  exceptions. Never silently reactivate a dormant ambient grant.
- **Scope.** A one-device rule binds the selected device ID. An
  across-device rule belongs to the persona and mere. It never approves
  an executable, joins a machine, downloads a replica or unlocks a vault.

**Proposed resolution.** Evaluate the current persona, verified program
and device against both scopes. An applicable block wins. In Restricted,
require a matching named inclusion for this device or across devices.
In Default, clearing a block may restore inherited access. Distinguish
**Remove exception** from **Block**. A broad allow cannot override a
local refusal. Show the exact blocking rule and require an explicit
review to change it. Treat an across-device rule as continuing for
future joined devices, disclose that scope in the preview and still
require local approval. A newly joined device needs current policy
before serving a protected mere. These precedence and lifetime details
are design proposals.

#### What the owner can learn

Resolve a question per operation. The following are proposed logical
records, independent of transport and encoding.

| Record | Minimum information |
| --- | --- |
| Target | Persona, stable mere ID, optional narrower graph or record, requested operation, device ID, app ID and verified local approval reference where applicable |
| Policy | Revision, mode, owner, scoped app rules, ambient decisions and recorded provenance. Retain existing denials on upgrade |
| Path | Ordered evidence from the responsible authorities, with scope, delegation parent, expiry, source revision, last confirmation and disclosure for each step |
| Answer | Allowed, denied, indeterminate or unsupported, decisive reason and independent paths. Report runtime availability, replica coverage and observation time separately |
| Change | Owner request ID, target, exact rule delta, base revisions, previewed consequences and affected machines. No bearer credentials in the scene |
| Result | Authoritative decision and revision, local enforcement, acknowledgments or pending status per device, surviving paths and any partial failure |

Enumerate eligible apps as well as exceptions, including blocked apps
that no longer have an open route. Join only device, program, policy,
session and invitation evidence that the viewer may inspect. Never
multiply an app list by the machine list and call every pair allowed.
On machine A and B the same app may have different local approvals.
A locked or uncontactable source can make the answer unknown. Hide
undisclosable principals even in totals. Distinguish **may use**, **in
use** and **last observed**. Do not infer historical use from a grant.

| Question | Evidence needed beyond a label |
| --- | --- |
| Can it open this mere or receive ambient material? | Admitted program and effective route, app policy and separate ambient consent. Remote use needs remote admission |
| Can it read this record, edit this graph or share it? | Operation, object and scope checked by the relevant owner, current domain authority, vault and any narrower invitation. Direct access alone proves none of these |
| Does this device hold a copy? | Replica coverage, freshness and ability to unlock. A machine may carry sealed updates while an app is closed. A remote reader may hold no full replica |
| Can it receive this live value? | Current binding, sender disclosure for this source and recipient admission. Withhold derived readings that would bypass a source restriction |
| Can it change permissions? | Independent trusted owner authority. Mere admission never grants administration |

A guest invitation to one graph is distinct from an app opening the
whole mere. A proof for one path cannot authorize another. Before
claiming access ended, re-evaluate independent paths and disclose any
coverage limits. If an operation is controlled by another owner, link
to its review. Do not invent per-record or read-only switches over a
coarser app rule.

#### Change and verify

Use a trusted owner operation. Compute a before and after answer against
the same revisions. Show affected apps, machines, active readers, live
wires and dependent grants, plus unaffected paths. Recheck authority
and revisions at commit. If anything material changed, return a fresh
preview. Serialize the update at its owner, deduplicate retries, retain
a limited owner-visible receipt and refresh from the enforcing source.
An inverse change goes through the same review.

On denial, enforce at open and on ongoing operations, including notices,
streams, queued writes and derived results. End affected sessions and
invalidate dependent caches and previews. Keep unrelated routes intact.
A policy write with failed enforcement is partial. Show which step needs
retry. Across devices, track the target policy revision separately from
each machine's last enforced revision. Do not show a disconnected
device as updated. Enforce at informed peers now and reconcile before
resuming service. Disclose any remaining offline validity. Do not
promise recall of plaintext, deletion of replicas or termination of
separately issued invitations.

**Done when** a fresh and an upgraded reservoir agree on existing
denials and ambient settings. Exercise both modes with one admitted app
on two machines, one local block, a newly joined machine and a previously
unseen app. Check the decision against actual open, ambient delivery,
record read and domain write attempts. Revoke during a stream. Restart
and reconnect an offline device, race a stale preview, repeat an accepted
request and refuse a product client attempting the same owner edit.
Verify that unavailable evidence never becomes an empty roster or a
successful revocation.

### V5. Embedded resident: consumer registration and installed startup
Library process fixtures qualify ownership, attachment and refusal. Each consumer must register the same domain in daemon and embedded composition and qualify its actual startup; installed-daemon and product qualification remain.
- Done when: a standalone application opens its mere with djinn absent; with djinn running, the same application attaches as a client and never opens the reservoir itself; an attempt to own the reservoir from both fails clearly.
- Needs: each consumer's registration; an installed Djinn.
- Rulings: -
- From: `archive_docs/2026-10-28/2026-09-23_reservoir_plan.md:7-9,135,680-693`

### C1. Cleromancy coordinated cutover
Cleromancy attaches first and embeds on genuine endpoint absence, opens no reservoir files or private snapshot store, and registers its product-owned validator in daemon and embedded composition; bounded native and mounted-witness proofs pass. Open: cross-application renewal; the complete V2b and browser wall, which is the full 164-case canonical wall (21 closed, 143 open) plus the mandatory parameter, external, accessibility, renderer and negative supplements; native publication; the graphical unlock dialog (the first real graphical attempt failed, so graphical handling is unqualified); and the first cold original epoch 8 to 10 byte failure with the release and startup database changes, recorded separately. Cleromancy owns the final verdict; V2b steps 4 and 5 and full one-tree UI qualification require the complete wall.
- Done when: the complete canonical wall and supplements pass under Cleromancy's verdict; native publication is done; V1 to V5 hold for the consumer.
- Needs: V1 to V5; V2b-5; `2026-10-28_graphshell_host_plan.md` T4.
- Rulings: 4 (validator composed into the resident)
- From: `archive_docs/2026-10-28/2026-09-23_reservoir_plan.md:136,174-178,1694-1763`

### PF. Shared personal facts domains
The `personal-facts` domain consumes Dramatis plain birth and association contracts and scoped Gaz contact resources; Djinn installs its complete-candidate validator in daemon and embedded compositions, and its client uses the admitted mere session route with checked journal transactions and resource hashes, never an application-local store or custody fallback. Cleromancy native intake, product native evidence and full browser-wall qualification remain separate gates; no completion is inferred from the supplier types or the V1 to V5 fixtures.
- Done when: valid revisions and exact associations persist across owner reopening; tampering, wrong persona, stale candidate and access revocation refuse without installing durable edits; a second application reads the same admitted values; and the consumer retains an immutable authorized snapshot without moving Chatelaine autofill or credential custody.
- Needs: Dramatis subject reference plan (`dramatis/design_docs/2026-10-16_subject_reference_plan.md`); Cleromancy's plan.
- Rulings: -
- From: `archive_docs/2026-10-28/2026-09-23_reservoir_plan.md:1765-1883`

## Open questions

- Mark, 2026-12-30: “isn't the host what determines what we can do with the data?” and “the accessibility of the data (whether it's linked in a store or not) seems a bit of a separate question)”. Distinguish finding a reference, obtaining the material, interpreting it and committing a change. D2 settles the app's choice at pairing. D5–D14 settle home identity, domain partitions and disclosure. Which domain pairs support a lossless fold remains open.

- **Cause of the expanded personal-sync reopen test hang** in the V3 lane (over two minutes); the expanded gate is incomplete until resolved. From: `archive_docs/2026-10-28/2026-09-23_reservoir_plan.md:119-120,1057-1060`
- **Telling extracted, authored and suggested relation kinds apart** waits until a mere holds Knot's catalog (ruling 43); moving Knot's notes into the reservoir is tracked, not scheduled. From: `archive_docs/2026-10-28/2026-09-23_reservoir_plan.md:300-303,954-957`
- **The checkpoint interval** (1,000 entries) is a setting to be tuned by measured replay cost. From: `archive_docs/2026-10-28/2026-09-23_reservoir_plan.md:426-427`
- **Remote access or cloning of a mere** by identifier and credentials, with clones as codicils (ambiance design section 6), and **the ambient engine registry** and a pack or mod form for engines: tracked, not scheduled. From: `archive_docs/2026-10-28/2026-09-23_reservoir_plan.md:696-701`

## Findings

- 2026-12-31: [catalog](../../../crates/system/catchment/src/store/homes.rs)
  separates HomeId from the old physical MereId. The personal home still
  derives each partition from persona and domain. Extra homes key it by
  home and that derivation. [Pandect](../../../crates/system/pandect/src/common_graph.rs)
  keeps source assertions and withdrawals apart from owner facts. A hidden
  source disappears; a hidden target is an unaddressable stub. Presence
  of a local catalog entry is not proof of remote coverage.

- 2026-12-31. A common reference distinguishes the surface occurrence
  from the owner's resource record. A selected Set can be linked even
  when it has no page on a Map. Switching the surface does not repoint
  a resource assertion, even when the UUIDs coincide.

- 2026-12-31. [Home policy](../../../crates/system/catchment/src/store/homes/policy.rs)
  tracks the live owner choices and retired decision IDs in the sealed
  catalog. The same merge runs for the personal home and additional Meres.
  Device-specific route denials continue to win over a mesh grant.

- 2026-12-31. [MereApplicationAccess](../../../crates/system/catchment/src/store.rs)
  records denial, ambient choice, author and time under mere and app.
  The [store tests](../../../crates/system/catchment/src/store_tests.rs)
  cover persisted decisions. Neither a named inclusion nor a device
  scope follows from the absence of that record. Device authorship in
  the [replica](../../../crates/system/catchment/src/replica.rs) is
  separate evidence. Dramatis `e980702`, `crates/dramatis-resident/src/approvals.rs`,
  keys local approvals by profile and machine. Its machine joining D9,
  D10 and D13 distinguish approval, sealed forwarding and downstream
  delegation. The new policy and its distribution are unbuilt.

- 2026-12-30. Dramatis `e980702`, `design_docs/2026-12-24_machine_joining_plan.md`
  D4, D6, D8, D14, D17 and §6 distinguish a listed machine, a locally
  approved program and removal. The installed broker and device tests
  remain open. Its `2026-12-04_persona_document_plan.md` W and
  `2026-12-24_identity_without_djinn_plan.md` distinguish recovery of
  control from unlocking old material and a proposed standalone keeper.
  [Domain adoption](2026-11-05_domain_adoption_plan.md) requires separate
  unlock on each device for an independently protected domain.

- 2026-12-30. The [mere and orrery entries](../../TERMINOLOGY.md)
  separate a dataspace from its spatial presentation. The
  [domain contract](../technical_architecture/2026-11-06_domain_contract.md#mere-identity-and-carriers-2026-11-10)
  separates membership and transport. Neither provides a first-run
  handoff. The [store](../../../crates/system/catchment/src/store.rs)
  has a domain lookup and a by-ID lookup. A domain alone cannot select
  between two retained homes after Keep.

- 2026-12-30. [MereId::derive](../../../crates/system/catchment/src/catalog.rs)
  uses persona and domain. The [catalog](../../../crates/system/catchment/src/store.rs)
  indexes by domain and stores access decisions by mere and application.
  `graphshell/host/ports/mere-resident/src/resident_mere.rs` checks that
  derivation and selects a registration by domain. This couples routing
  and validation, not interpretation: `woodshed/crates/music-records/src/lib.rs`
  already checks Woodshed practice and Hocket project records separately.
  A shared graph need not make one validator understand every kind of record.

- 2026-10-28: the shared root's rule is that personas and the identity wallet are family-shared and everything else is app-private; the reservoir moves only meres (`crates/system/pandect/src/shared_root.rs`).
- 2026-10-28: Eidetic's `manifest:<hash>` keys cannot use the directory backend's portable filenames, so the resident exclusively owns the Redb backend at each mere's `archive.redb`; the optional session payload extends graph codicil v2 and older payloads stay readable.
- 2026-10-28: an explicit session discloses graph and facets and only the admitted application's view; ambient routes offer graph reads only and do not mint a session in an empty mere. Complete candidate graphs are validated before installation or journal writes; rejection creates no fork.
- 2026-10-28: V1 and V2 proof is real two-process (`graphshell/host/ports/mere-resident/tests/reservoir_two_process.rs`, `graphshell/host/ports/mere-resident/tests/mere_two_process.rs`).

## Progress

- 2026-10-28: cut from the reservoir plan; nothing new landed.
- 2026-12-30: recorded the personal default and distinguished it from the implemented domain-keyed catalog.
- 2026-12-30: D2 refines D1. Added pairing choices, replica and fold checks and the reservoir's disclosure to a canvas. Implementation remains open.
- 2026-12-30: mapped pairing to device, program, transfer and recovery checks. First-party access under V4 remains unchanged.
- 2026-12-31: recorded D3 and D4. Added V4a for access decisions, device scope, enforcement and confirmation. No live permission changed.
- 2026-12-31: D5–D11, home catalog and source-owned common graph. Existing domain journals and validator registrations remain authoritative.
