# Domain adoption: every application's data in the reservoir

**Status: in progress, 2026-12-25.** D1 to D12 are ruled. D9 to D12
cover project history and private drafts. Their records, capture and
restore are built, the resident serves them, and the recovery passes
between two paired replicas. No editor or command uses it yet.
Every application in the table except Ringdown, which has no domain of its
own, now keeps its data in the reservoir (see Progress for what is untested).
Left: signing and approving each application's validator, then refusing
unregistered domains (M2); an interface for project recovery; and a run of the
applications on two real devices.
The plan opened on 2026-11-05. The domain
contract every move depends on was written and M0 closed on 2026-11-06
([the domain contract](../technical_architecture/2026-11-06_domain_contract.md));
M3 to M5 progress is under Progress. Everything marked *proposed* waits for a ruling.

**For:** moving each family application's own data into a mere of the
identity's reservoir, so that it follows the person to every device and any of
the identity's applications can open it. Opened by Mark on 2026-11-05, after
re-ruling Woodshed's custody: "Thinking about how it could apply to other apps,
our Cleromancies, Redshanks, Signalman, Knot Editor, the whole 9 yards, all of
those." He set the bar for replication the same day: "I would, by default, like
for even my working state to be replicated to my phone ... the chords and
whatnot that I'm working with, the progression I'm working with. I'd like for
that to definitely come with me."

**Not here:** the reservoir's own phases (V2r to V5, C1, PF), which stay in
[the reservoir plan](2026-10-28_reservoir_plan.md); device pairing, which is
`2026-10-28_device_pairing_plan.md`; each application's own move, which its
plan carries (Woodshed's is
`woodshed/design_docs/2026-11-05_woodshed_mere_plan.md`); communal records
that belong to a moot or a community rather than to a person.

Receipts from this plan's runs go to `archive_docs/<date>/`, never into this
plan (DOC_POLICY §8).

## Decisions

### D1. The store owns its lifetimes (Mark, 2026-11-05)

"The store itself" (distillery extraction D19, closing F1). Opening, durability
and closing of every mere belong to the reservoir store (pandect's reservoir
and the resident library). A Djinn-launched resident and an application
embedding the resident only execute it. A device that runs no Djinn, such as a
phone, embeds the resident.

Links: distillery:distillery-extraction D19 · summary store lifetimes belong to the
reservoir store, not to a process

### D2. Working state follows the person (Mark, 2026-11-05)

Authored data replicates to every device of the persona by default, working
state included, not only material the person has saved. Only device facts stay
local. Woodshed's custody ruling 6 applies this to Woodshed's whole domain.

Links: woodshed survey ruling 6 · summary replication is the default for
everything authored; device facts stay local

### D3. Conversations follow the identity across transports (Mark, 2026-11-05)

Answering O1: "it would be nice if conversations could follow you across
transports and devices ... not knowing the costs, being naive, i'll say all of
'em i can link to my identity or relevant derived identities." A
`conversations` domain holds every conversation the person can link to their
identity or a derived identity, whatever the transport (Murm's carriers,
Misfin, Reticulum through Outrider). It is the persistence home that
`murm/native/crates/comms` lacks. The person's copy moves; channel keys and other
secrets stay in custody, and radio, station and device journals stay local.
The costs are unmeasured.

Links: answers O1 · summary every identity-linked conversation, on any
transport, in one conversations mere

### D4. The notes mere is Knot's operation store (Mark, 2026-11-05)

Answering O2: "a notes domain sounds like a good target for clips. but why
can't that be knot's operation store?" It can. The `notes` domain is backed by
Knot's Stickleback operation store, and clips land there. Mark confirmed
on 2026-11-05 that the reservoir holds the operation store under D1.
Applications, including Knot, reach it through `mere/notes`. Knot supplies
the operation semantics for validation. The reservoir owns durable admission
and store lifetimes.

Links: answers O2 · summary notes and clips live in Knot's operation store,
held by the reservoir store

### D5. Domains by data: one music domain (Mark, 2026-11-05)

Answering O3 ("yeah") and Woodshed's domain name ("music, i guess"). Woodshed
and Hocket share one `music` domain, since both record phrases through
`hocket-model`. Mark also floated a music library ("we've no musicbee library
or anything (i guess redshank could do something like that???)"): if one is
built, it joins `music`. Redshank's podcast listening stays `listening` until
then.

Links: answers O3 · summary Woodshed and Hocket share the music domain; a
future music library joins it

### D6. Sealing in two layers (Mark, 2026-11-05)

Answering O4: "persona key is non negotiable for identity-associated access
... but the vault key is. so there should always be that personal encryption,
but you can have that additional domain-level protection? but maybe you don't
need to encrypt and protect your notes, and maybe you do." Every mere is
sealed under the persona's key, always. The persona also scopes the
reservoir: it lives under `personas/<persona>/reservoir/`, so the persona is
the index as well as the key. A domain may add its own vault key on top, and
each domain chooses whether to. Notes may or may not.

Links: answers O4 · summary persona sealing always; a domain-level key is
optional per domain

### D7. Settings follow the person; device choices stay (Mark, 2026-11-05)

Answering O5. Settings about the person replicate with the rest of their
data: theme, accessibility, tuning and pedal bindings. Settings about the
machine stay on it: audio and MIDI ports, window geometry and layout, and
other device choices.

Links: answers O5 · summary person settings move; device settings stay

### D8. Every application's authored store is held by the reservoir (Mark, 2026-11-05)

Mark, on D4's generalisation: "so wait, then every app would need their store
in the reservoir, yes? i'm fine with that, but have we prepared for that
contract?" Yes: D1, D2 and D4 together mean each application's authored data
lives in a reservoir mere, and the application becomes a client of it. Device
facts stay in device-local stores. The contract this needs is not prepared
yet; M0 writes it.

Links: generalises D1 and D4 · summary every app is a client of its domain's
mere; M0 writes the contract

- **D9. Choose history by what changes together (Mark, 2026-12-20).**
  Asked where Git fits alongside native collections, Mark said “It's a
  standard for a reason” and, on the project/collection distinction,
  “Okay, so I agree.” Prefer Git for an authored project reviewed and
  restored as a whole, including a site. Prefer the domain's native
  history for a living collection whose members change independently.
  These are conventions, not restrictions by product or file type.
  A project can select a particular recording from a collection. Restoring
  the project restores that selection; it leaves the collection alone.
  Blob storage and the choice of release format are separate decisions.
  Outcome: refines Stack 6.

  Links: area The stack · draws on domain-adoption D8 · summary Choose project or collection history by what changes together, independently of media storage and distribution.

- **D10. Private drafts travel separately from commits (Mark, 2026-12-20).**
  “Carry the project reference and private drafts (Recommended). Git owns
  commits. Mere keeps uncommitted edits against a named base for explicit
  recovery on another device.” This applies D2 to Git-backed projects.
  The reservoir's existing log (O8) carries the reference and the person's
  draft. Git remains the authority for committed project history. Receiving
  a draft neither changes a checkout nor publishes anything. Outcome:
  refines Stack 6.

  Links: area The stack · draws on domain-adoption D2, domain-adoption D9 · summary Git owns commits; Mere carries private drafts against a named base for explicit recovery.

- **D11. A checkout can contain several projects (Mark, 2026-12-20).**
  “Named projects within a checkout (Recommended). Open the application,
  its declared files and dependencies; expose the wider repository
  separately. One repo can hold several projects.” Outcome: refines
  Stack 6. Repository visibility does not enroll every file in a project.

  Links: area The stack · draws on domain-adoption D9 · summary A named project declares its scope within a repository.

- **D12. Draft scope follows authorship (Mark, 2026-12-20).**
  “All authored changes in the bound project (Recommended). Include
  external editor changes, deletions and new source files within declared
  scope. Exclude generated and private machine files.” Outcome: refines
  Stack 6. D2 includes unsaved work. File membership and authorship,
  rather than which editor wrote a change, determine eligibility.

  Links: area The stack · draws on domain-adoption D10, domain-adoption D11 · summary Retain in-scope authored changes across editors; exclude generated and machine-private files.

## The pattern every domain follows (proposed)

A domain is a kind of data, not an application (reservoir ruling of
2026-09-23: "two browsers should share a mere"). Each adoption needs:

1. **A pure domain crate** with no I/O that the resident can depend on. It
   holds the record types and one complete-candidate validator, as
   `cleromancy-core` supplies `validate_divination_graph`.
2. **Globally unique ids and real revisions.** Per-device counters and
   positional indices collide once two devices write.
3. **A split of what moves from what stays.** Authored content moves. Device
   facts stay local: window geometry, audio, MIDI and radio devices, caches,
   search indexes, file catalogs and anything re-fetchable.
4. **Large media as content-addressed blobs** beside the graph, fetched on
   demand, so a phone does not have to mirror every take or enclosure.
5. **Registration** in both the daemon and the embedded composition, through
   the shared registry (M1), never by editing hard-coded call sites.
6. **A migration ruled per application.** No application invents one. The
   proposed shape: a one-time import of the existing store, with the source
   kept read-only until the imported mere is verified.
7. **No downgrade at rest.** Every mere is sealed under the persona's key
   (D6, M3); a domain may add its own key.
8. **Communal data stays with its community.** A personal mere holds the
   person's own slice: their copies, roles and references.

## Mere's shared work (proposed)

### M0. Write the domain contract (D8): done 2026-11-06

Today the contract is implicit. A mere is one pandect graph
(`pandect::reservoir::MereRecord` has no store kind), and a domain adds a
`GraphValidator` and optionally a `GraphAdmissionValidator` through
`ResidentMere::with_domain_validator`. Cleromancy is the only domain written
against it. Missing:
- How an application's records map to graph nodes, facets and edges. No
  application other than Cleromancy has a mapping.
- Store kinds (O8). Knot's operation store is a Stickleback operation log
  that the resident keeps beside the reservoir (`resident_knot.rs`, with its
  own vault root), not a graph mere. D4 needs either a second store kind or a
  graph projection of the log.
- The client side: how an application attaches to `mere/<domain>` or embeds
  the resident, opens, edits and observes its domain, and what it does while
  the mere is locked or unreachable.
- Device-local stores: one shared place for what stays (D7), so applications
  stop carrying their own.
- Drafted 2026-11-06:
  [the domain contract](../technical_architecture/2026-11-06_domain_contract.md).
  Mark ruled one kind of store for every mere (O8) on 2026-11-06.
- Done when: one contract document names what a domain supplies and what a
  client may do, and Cleromancy conforms to it unchanged or with recorded
  changes. O8 is ruled.
- Needs: nothing. M1 to M5 build against it.

### M1. A domain registry for both compositions: done 2026-11-06

Landed as the cycle breaks plan's P1b (`022560ff1`):
`mere_resident::domain_registry` (`DomainRegistry`, `DomainRegistration`,
`Authority::{Graph, Guest, Declared}`), read by both compositions through
`MereRoutes::with_registry`, with `personal-facts` installed by
`mere_defaults` and divination still registered by Mere until that plan's
P3. The text below is the original statement.

Before P1b, the daemon (`graphshell/host/ports/mere-resident/src/bin/djinn.rs`, around line 1406)
and the embedded reservoir (`embedded_reservoir.rs`, around line 250) are
hard-coded to install Cleromancy's authority. Replace them with one registry
that both compositions read, where each domain names its id, its validator
and its owning application.
- Done when: Cleromancy's domains are served from the registry in daemon and
  embedded modes with the existing two-process tests passing, and a second
  domain is added without editing either composition.
- Needs: nothing new.

### M2. Validators required by registration: interim since 2026-11-06

P1b removed the hard-coded list from `serve`: reserved domains
(`divination`) are refused with the typed `domain-not-registered` error when
not registered, and any other unregistered domain is still served under
generic graph authority (`Unregistered::ServeGeneric`). Left: flip to
`Unregistered::Refuse` once the applications register. On 2026-11-30 Mark confirmed
that existing unregistered routes, including browsing and notes, stay available until
their validators ship. On 2026-12-25 every application had a validator, but
none is signed with the owner's key or approved on a device. Until they are,
refusing would stop those applications from saving. The three
`"divination" | "personal-facts"` name checks (projection actions,
node-targeted writes, notes) were replaced on 2026-11-07 by
`MereShared::domain_bound`, true for any mere under product authority, with
the test `any_validated_domain_refuses_node_targeted_writes_and_actions`.
The text below is the original statement.

Before P1b, `serve` refused a domain without a validator only for `divination` and
`personal-facts` (`resident_mere.rs`, around lines 357-364). Every other domain
is served under generic graph authority, which breaks the no-bypass
constraint. Make every registered domain require its validator, and refuse
unregistered product domains.
- Done when: an unregistered or validator-less product domain is refused in
  both compositions.
- Needs: M1.

### M3. Meres sealed at rest

The resident seals the reservoir catalog and per-mere storage through the
persona custodian. Existing plaintext Graphshell reservoirs migrate in place
with recovery after interruption. Mark chose preservation on 2026-11-30.
This migration and the eventual fresh Cleromancy causal log (contract C1)
are independent operations.

A registered domain may bind an independent vault identity when it is first
enrolled. `reservoir.domain_vaults` maps the domain to a custodian client
file on this device. On 2026-11-30 Mark ruled that each device must unlock
its own vault. Pairing carries ciphertext only. A missing or locked domain
custodian makes the protected material unavailable on that device.
- Done when: a mere's durable files are unreadable without the persona's
  released key; a domain that chose its own key also needs that key; and a
  locked vault refuses reads and writes as Woodshed's `Custodied` backend does
  today.
- Needs: nothing beyond D6.

### M4. Replication across the persona's devices

D2 makes this a requirement, not a nicety. It is listed in the reservoir plan
as "Sync, branch and merge of meres across the identity's devices, which rides
Stickleback personal sync and codicil lineage (tracked, not scheduled)". When this plan opened,
personal sync served only `mere.graphshell/personal-graph/v1` and its expanded reopen
test hung. The local personal-sync reopen regression now passes. The isolated
two-machine run below checks domain replication, not the D1 directory or D2 installed fleet.
The resident's daemon and embedded owner can serve a registered graph from a
fresh signed log on its usual `mere/<domain>` route. A product declares this storage in its domain registration with
`with_causal_history()`. A device owner may also select the first cutover through
`reservoir.causal_domains`. The presence of the
causal store keeps the route on that authority on restart. It must have the
installed validator and its configured personal sync host. Prior linear
journals stay on disk. Each operation carries its writer attestation, causal
parents and explicit graph bases. The installed Dramatis custodian grants attest
and sign for `mere/domain-writer/v1/` under protected consent. Writers keep their
derived signing keys in custody. The sessions projection exposes concurrent
heads, pending history and rejected edits. This initial route covers the
session and graph operations needed to exercise M4. Cleromancy's complete
session, view and archive vocabulary is a separate cutover requirement.
- Done when: an edit to a registered domain on one paired device appears on a
  second, concurrent edits from both merge or surface as a branch, and the
  reopen hang is resolved.
- Needs: M1; `2026-10-28_device_pairing_plan.md` D1 and D2.

### M5. Blobs fetched on demand

**Document consumer (2026-12-13):** [Document checkpoints](2026-12-12_document_checkpoints_plan.md)
P3 applies C8. At origin, durably stage and protect the complete required
bundle before admitting the attributed reference operation. A replica may
receive the operation first. Prove that it reports recorded but unavailable,
then verifies the entire required set before promising offline reopen. A
source write or an observed file revision alone does not imply retention.
Under D5–D7, follow v2 manifest references under the correct custody scope.
Test a cold peer fetching selected interpretation evidence and a distinct
saved base, eviction and refetch, and a reference-only observation with
no origin lease. Only the complete retained set qualifies as a kept version.
Verify an authorized new physical copy can replace an old seal without
changing any historical reference.

D9–D12: sync document identity and Save As lineage without treating a local
path as portable authority. The origin must be able to resume a pending
capture without its tile. Replicate the admitted root and event-specific
releases; device eviction stays local. Test two devices applying duplicate
releases and a concurrent manual keep in different arrival orders. The
surviving root still fetches. Preserve the recorded selection even when the
receiving device has different profile settings.

D13–D14: replicate pending document review within the persona, separately
from the document and its sharing scope. Recheck grants and revision when
deciding. Verify that joining a group cannot reveal the personal queue or
old history by default. Exercise a narrow history grant after rotation, loss
of current access and recovery for an authorized offline device.

D17–D22: test the same document on two devices with different local paths.
Fold each claimant's releases independently of the receiving device's clock.
Concurrent identical decisions converge by proposal; opposing decisions
surface a conflict with both records and any existing commit. Exercise both
arrival orders and a separately authorized reversal. A missing history
claim after a quota-limited save is not a pending transfer.

A content-addressed blob store per mere, replicated by reference, with bodies
fetched when opened and an eviction budget per device.
The explicit route exposes `djinn.mere/v1/media`. A recording application
streams parts, finishes the upload, and writes its returned reference in a
validated graph edit. Opening a reference checks the mere and fetches the
ciphertext from its paired origin. The reference authenticates both the wire
and clear sizes and digests. The resident's `content.domain_cache_bytes`
bounds fetched ciphertext across domains (256 MiB by default). Zero allows
an uncached open. Eviction does not release the origin's durable lease.
- Done when: a take or enclosure recorded on one device opens on another
  after a fetch, and evicting it locally loses nothing.
- Needs: M4.

### Git-backed projects and private recovery (D9–D12; built 2026-12-22)

**Built 2026-12-22.** `crates/domain/projects` (`mere-projects`) holds the
pure records of the `projects` domain and its complete-candidate validator:
`ProjectReference` (with its scope and dependency selections), `GitBase` and
`PrivateDraft`. Records are immutable and addressed by content, so concurrent
drafts stay separate heads until one follows both. `crates/system/checkout`
(`mere-checkout`) is the local project owner: capture, review, merge and
restore. It reads Git through the `git` command and never writes the index
or refs. `crates/domain/records` (`mere-records`) holds the record writing
shared with personal facts.

- A repository is named by its root commits. A shallow clone cannot be
  named, and says so.
- Ignored files are treated as generated. Private names (`.env`, `*.key`
  and the like) are withheld and reported unless the scope lists the file.
- Files are compared as Git would store them, so line-ending conversion is
  not an edit. The bytes kept are the exact bytes on disk.
- A path edited in the target is never replaced. The person supplies the
  reconciled text, and the earlier bytes stay in the recovery's folder.
- Graphshell's registry installs `projects` with causal history
  (`host/ports/mere-resident/src/domain_registry.rs`). `ProjectsClient`
  (`src/projects.rs`) captures and saves through the application route, and
  carries bodies through M5. Because the domain has causal history, a device
  without personal sync configured cannot serve it and says so.
- The application route now offers `mere.session.resolve-heads` when a line
  has concurrent edits. The client reads every head at one revision first,
  and starts again if another arrives, so a resolution drops no record.
- An embedded application starts personal sync for `projects` only when it
  opens that domain or already holds such a mere.
- **Open:** an interface. Nothing yet captures on an editor's behalf or shows
  a review. Executable modes and symbolic links have not run on Unix.

**Proposed record boundaries.** Keep these records in the project
domain, usable across applications. Names here describe responsibilities,
not a committed wire format.

| Record | Portable data | Remains local |
| --- | --- | --- |
| Project reference | Stable project ID, source identity, declared root and scope revision, named dependency selections | Checkout, path mapping, access and credentials |
| Git base | Repository identity, object format, exact commit and project subtree at that commit | Branch, remote and cache locations. A branch name cannot recover the base. |
| Private draft | Draft ID, project, base, predecessor heads, changed paths with before and after content references or explicit absence, relevant file modes and owned buffer state | File handles, watchers, write authority and recovery transaction |
| Dependency selection | Source identity, exact version and role in the project | Live access, availability and local materialization |

Project, application, checkout and [persona/domain identity](../../../crates/system/catchment/src/catalog.rs)
are distinct. Moving a checkout need not change the project. Opening
another project in that checkout cannot inherit its neighbor's drafts.
A fork acquires its own identity and provenance. A reference to another
project or a collection grants neither ownership nor permission to copy it.

**Capture.** The bound source owner compares the declared files against
the Git base. Preserve new files, changes, deletions and both sides of
moves. Track staged, on-disk and unsaved versions distinctly when they
differ. An editor buffer and a competing disk edit both survive. A scope
change must not silently enroll unrelated files. Rescan after missed
events. An unreadable path is not a deletion. Preserve exact bytes,
including binary assets and line endings; use M5 references for bodies.
Keep an unbased draft identifiable if a project has no first commit.

Use [Pandect's multipart source and baseline](../../../crates/system/pandect/src/document.rs)
for the document-level distinction. The last saved source can itself
differ from the Git base. A change to either is visible during recovery.
Use the domain's complete-candidate checks for membership, unique
relative paths, reference consistency and draft ancestry. Validate from
the record, independent of the receiving device's checkout. M4 replicates
private revisions through the existing reservoir log. Git parents and
M4 causal parents answer different questions. Keep concurrent heads
until reconciled. A received record alone does not establish that its
base and all required bodies are available.

**Recovery.** Mere supplies the selected private revision and its
availability. The local project owner compares base, draft and actual
target, shows differences and asks for explicit recovery. Resolve the
target within the bound root, checking link escapes, path aliases and
collisions. Extend the [restore guard](../../../crates/system/pandect/src/document/restore.rs)
to recheck the selected draft, checkout, base and every affected path
(including expected absences) before writing. Reconcile divergent changes
rather than replacing a dirty target. A partial write must identify
completed paths and preserve material for recovery. Reopening must not
apply a completed edit twice. Recovery does not stage, commit, push,
install or grant access.

**Done when:** recover a private edit in a different checkout of the same
project on a paired device by explicit choice. A moved branch, missing
base, different project or intervening file edit must be visible without
losing either version. Sync alone leaves files, index and Git refs alone.
Exercise an external rename, new source, deletion, concurrent buffer edit
and missing body. Exclude generated output, machine-private files and
another project in the same checkout. Interrupt a multi-file recovery
and reopen it. Restoring a project that selects older media retrieves the
named revision or reports it unavailable, without changing the collection.

### From private project to portable application (open)

D12 decides what follows a person, not what another person receives.
An application workflow is authored source. Its invocations, resolved
sources, private overrides, grants and pending effects are not. Neither
replicating a draft nor opening a working project requests publication.

Graphshell W8 D11–D12 specifies an immutable application codicil with
editable sources and optional, separately verified companion packages
(`graphshell/design_docs/graphshell_docs/implementation_strategy/2026-12-19_pane_workspace_plan.md`).
Forking gives the recipient an editable project; the received edition
remains unchanged. Providers retain their own admission requirements.
Graphshell C7 owns the dependency walk and application schema
(`graphshell/design_docs/graphshell_docs/implementation_strategy/2026-12-14_command_surfaces_plan.md`).
Mere supplies exact retained inputs and checks whether each selected
member may travel. A portable dependency must be an approved version,
a reviewed disclosed replacement or a declaration for a local binding.
The last carries the requested kind and role, not the original subject.
Return an unresolved requirement when the project allows local binding.
Refuse export when a mandatory embedded member cannot be supplied.

**Proposed reuse.** [Pandect's document disclosure](../../../crates/system/pandect/src/document/disclose.rs)
checks the exact role set and authorized substitutions, verifies the
outgoing bundle under limits and reopens it for comparison. Use these
checks with the application reader and its own root type. The existing
[graph-selection decoder](../../../crates/system/pandect/src/product_codicil.rs)
checks a different payload. An application is neither a graph backup
nor a new site or clip entry in the [release log](2026-11-03_release_log_plan.md).

**Done when:** on a fresh store, reconstruct the reviewed selection with
only its approved members and declared external requirements. Distinguish
an external requirement from a missing embedded body. Reject an altered
child program, extra private member, forbidden replacement and truncated
asset before admitting a candidate. A reopened application acquires
neither the sender's source rights nor a route back to private drafts.

## Applications

| Application | Domain (proposed) | What moves | Stays local | Readiness | Validator source | Blockers |
|---|---|---|---|---|---|---|
| Cleromancy | `divination`, `personal-facts` | Already in: readings, charts, reflections | Scrubber and UI selection, sync consent | Replay-checked revisions | `cleromancy-core` | Its plan's O1, O2, O7 |
| Woodshed | `music`, shared with Hocket (D5) | Sets, working Sets, progressions, song, history, relationships, takes | Window, audio and MIDI devices, view state | Per-Set counters, positional song bars, `Revision(0)` overview, non-canonical history JSON | `woodshedding` plus checks carved out of `woodshed-core` | Moved 2026-12-22; its plan has the open checks |
| Hocket | `music`, shared with Woodshed (D5) | Projects: session, history DAG, media | Audio device | Best: UUIDs, content-hashed media, mergeable history | `hocket-model` (`ProjectBundle::validate`) | Moved 2026-12-23 |
| Redshank | `listening` | Library, subscriptions, notes and voice notes, progress, pins, transcripts | Enclosure cache, budget, volume, rate | Weak: timestamp note ids, whole-model JSON | `redshank-model` (pure, typed errors) | Moved 2026-12-23 |
| Ringdown | none of its own | Presets and bindings ride Woodshed's settings | BLE pairing, MIDI ports | Positional bank slots | `ringdown` profile checks | Instrument has no read-back |
| Knot Editor | `notes`, backed by its operation store (D4) | Sealed document vault, retained captures, clips and relations | Search index, file catalog, `knot-sync.json` writers | Stable ids with revisions | `knot-document` and its operation semantics | Moved 2026-12-23 |
| Turnstone | `browsing` | Session graphs, trails, recycle bin, retained clips | Cookies (persona custody), windows, workbench, page bytes over budget | UUID sessions | `browsing`, in Turnstone | Moved 2026-12-24; its plan has the open questions |
| Signalman / Murm | `conversations` (D3) | Every conversation linked to the identity or a derived identity, any transport; contacts | Radio and device journals, station grants, channel keys | Journal-counter ids | `conversation-records`, in Retinue | Moved 2026-12-24; its plan has the open questions |
| Isocosm | `worlds` for personal saves | Campaigns with their versions. Later: Mesocosm and Eponym saves; a GM's own secrets | Session network state | Pure `isocosm-core`; revisions unclear | `campaign-records`, in Isocosm | Moved 2026-12-25; its plan has the open questions |
| Gemot | `communities`, the person's slice only | Roles, standing and membership references | Relay, pool, cache | Operation hashes; deterministic folds | `community-records`, in Gemot | The list moved 2026-12-25; roles and standing stay in the moot |

## Order (proposed)

1. M0, then M1 and M2, since every new domain needs them.
2. M3 before any sealed store moves in.
3. Woodshed as the first new consumer, as its owner has ruled.
4. Redshank next: its model crate is already pure.
5. Hocket, into the same `music` domain (D5).
6. Knot's operation store as the `notes` mere (D4).
7. Turnstone, Signalman's `conversations` (D3), then the personal slices of
   Isocosm and Gemot.

M4 and M5 run beside steps 3 to 7. No application's move is accepted until
its data reaches a second device.

## Open questions

- **O1 to O4** were answered on 2026-11-05 by D3 to D6.
- **O5** was answered on 2026-11-05 by D7.
- **O6. Linking derived identities to conversations (D3).** How a transport
  identity (a Reticulum or Misfin address, a station key) is attested as
  or otherwise linked to the persona, so its conversations can be claimed.

  Two enrollment paths are proposed.

  1. **Persona-derived accounts.** At issuance, record a persona-signed
     binding to the protocol and account identity, including the transport
     key or destination the account uses.
  2. **Existing accounts.** Verify control with a fresh, transport-specific
     challenge, then have the persona authorize the binding. Retain the
     proof alongside the binding.

  Both paths give conversation admission a verified account binding to
  check. Imported records retain their original transport account and
  message identity. Grouping threads across transports remains a separate
  decision.
- **O7. Optional vault protection is available to any domain (D6).** Mark
  confirmed on 2026-11-05 that any domain may add a vault key. Persona sealing
  remains the base layer for persona-associated data. Mark confirmed on
  2026-11-05 that the optional vault has an independent unlock. Opening the
  persona leaves the vault locked.

  **Proposed unlock and recovery.** Generate a random vault key at creation.
  On a supported device, a PIN can authorize release through device-backed
  custody with enforced retry limits. For portable passphrase unlock, derive
  a wrapping key with Argon2id and use it to seal the random vault key.
  Recovery uses a separate high-entropy credential that can recover the
  vault key. A persona-associated vault still needs persona access to open
  its base layer. An anonymous vault has its own recovery credential and
  uses it to recover access without a persona. The exact recovery format
  and enrollment ceremony remain open.

  **Proposed lifetime.** Locking clears access while leaving the vault on
  disk. A disposable vault can use the same format with an explicit
  retention or wipe policy. Wipe scope must account for recovery copies
  and replicas separately.

  **Authority grants (Mark, 2026-11-05).** Use Meadowcap as the model for
  scoped delegation. An owner can sign a grant naming a recipient, the
  permitted operations and the covered resources. For example, a grant can
  let an app read a particular Set in the music mere. If policy permits
  onward delegation, each signed step can preserve or narrow its parent's
  authority. The reservoir verifies the chain, the requesting recipient
  and the requested operation and resource before honoring the grant.
  [Meadowcap specification](https://willowprotocol.org/specs/meadowcap/)

  Authorization and vault unlock are separate checks. The reservoir can
  honor a valid grant through its admitted route when custody permits it
  to open the data. On 2026-11-30 Mark chose independent unlock on each
  device. Pairing transfers ciphertext only. Each device must separately
  enroll custody of the same vault identity before it can open its offline
  copy. The recovery ceremony, revocation of enrolled devices and the
  delegated grant format remain open.

  **No domain has chosen one yet (Mark, 2026-11-05):** "this is less of a
  thing to decide now and an opt in feature to create". The optional vault
  is built as an opt-in feature; no domain is scheduled to use it.
- **O8. Store kinds (M0).** Is every mere a graph, with Knot's operation log
  projected into one, or does the reservoir hold a second kind of store for
  operation logs? D4 depends on the answer. Mark, 2026-11-05: "I'm ok with a
  second kind, but then are there gonna be other kinds? Isn't a graph a
  log…?" The contract proposes neither: every mere becomes one Stickleback
  causal operation log, with the graph as one fold over it, as Graphshell's
  personal replica already does. That also carries M3 and M4. **Ruled by
  Mark on 2026-11-06: "Yes, one kind."** Cleromancy's existing meres start
  fresh rather than convert (contract C1).

## Findings

- 2026-12-22: `git diff-files` misses files marked assume-unchanged or
  skip-worktree, so capture reads those paths itself. An absent
  skip-worktree file is a sparse checkout, not a deletion.

- 2026-12-20: [MereId](../../../crates/system/catchment/src/catalog.rs)
  derives from persona and domain. [Pandect's document capture](../../../crates/system/pandect/src/document.rs)
  already separates working source, baseline, assets and dependencies;
  [restore](../../../crates/system/pandect/src/document/restore.rs)
  rechecks the reviewed state. These are document-level precedents, not a
  multi-file Git recovery implementation.
- 2026-11-05: data inventories of all ten applications (from fresh clones)
  found only Cleromancy in the reservoir; no reservoir sealing; replication
  limited to Graphshell's personal graph; validator composition hard-coded to
  Cleromancy in both compositions.
- 2026-11-05: no written domain contract exists. `MereRecord` carries no store
  kind, so every mere is a graph; Knot is resident in Djinn as its own route
  over its own vault, beside the reservoir rather than in it.

## Progress

- 2026-11-05: plan opened. D3 to D6 recorded the same day; D7, D8, M0 and O8
  added after Mark asked whether the contract was ready.
- 2026-11-06: M0's contract drafted. Mark ruled O8 (one kind of store) and
  contract C1 to C5: Cleromancy's meres start fresh; sessions are lines in
  one log; full checks where an edit is made and again where it is
  received; out-of-order operations wait; the contract interface lives in
  Stickleback and the graph fold in pandect.
- 2026-11-06: M0 done. Cleromancy checked against the contract: it conforms
  through the route, with Mere-side changes for session, codicil and view
  operations and one Cleromancy-side move (appearance to person settings).
  Mark ruled C6 to C8: receiver checks read only the log; arrangements
  follow and attention stays; a codicil is a snapshot blob plus an
  operation.
- 2026-11-30: M3's native store and interrupted-migration tests passed.
  The M4 and M5 integration test paired two loopback residents with separate
  stores and local vault locks. A locked receiver synchronized ciphertext.
  After unlock it opened a 600,000-byte take, evicted it, waited for physical
  collection and fetched it again. Concurrent signed edits produced two heads
  on both residents, followed by the same explicit resolution. After reopening
  through the app route, a second streamed take appeared in the other graph
  and opened by reference. Both devices reconstructed identical graph material.
  The two-machine fleet run and the full Cleromancy vocabulary cutover remain open.
- 2026-12-12: M4/M5 crossed two machines, T-PC and Y-PC (Fedora 45), in
  temporary profiles. Each resident had a fresh identity, a separate store
  and a custodian serving Djinn's signing policy over a Unix socket. The
  controller exchanged public pairing material, synchronized the two edit
  attempts and compared the resolved heads. Group key distribution, signed
  changes and recording bytes used the residents' own paired connections.
  The reader had no copy of the 600,000-byte take, fetched and compared it,
  evicted it, waited for physical collection and fetched it again. Two edits
  of the same base left two heads on each host. Both accepted the same
  explicit resolution. The first run missed the reader's key update and
  timed out. After driving that update, both host directions passed.
  Reproduce with Graphshell's `host/scripts/domain_fleet.py` and the ignored
  `paired_domain_peer` test.
- The separate loopback test exercises the optional vault lock, reopen and
  roster withdrawal. An ungated domain lane failed the withdrawal control.
  Domain reconciliation now checks the personal graph's roster on entry
  and closes active sessions on removal; the removed peer's redial was
  refused. A locked signing custodian refused the first edit without
  appending it. These runs use a synthetic music validator. They do not
  exercise Woodshed's product grammar or migrate existing applications.
- 2026-12-22: project recovery's records, validator, Git capture, review and
  resumable restore landed (`mere-projects`, `mere-checkout`,
  `mere-records`). Tests stop a six-file recovery at four points on every
  file, reopen it, and check that a finished file is not written again.
- 2026-12-22: the resident serves `projects` (Graphshell `f3055a10`). In
  `mere-resident/src/sync/project_recovery_tests.rs` a draft with a changed
  file, a new 150 kB file and an unsaved buffer crosses to a paired replica.
  Capture and sync leave both checkouts byte-identical, `.git` included. A
  missing body blocks only its own file. Only the chosen files are written,
  and nothing is staged. Two concurrent drafts reach both replicas and stay
  separate. Both replicas ran on one machine over live sync.
- 2026-12-23: Mark accepted the order after Woodshed (Redshank, Hocket, Knot,
  Turnstone, Signalman, Isocosm, Gemot) and the domain names. Each application
  starts fresh and leaves its old files on disk, except Knot, which keeps its
  documents.
- 2026-12-23: the shared pieces landed. `mere-records` holds keyed records and
  their three-way merge; Graphshell's `domain-store` opens a domain through
  Djinn or on its own, saves, combines other devices' changes and fetches
  bodies. An application whose declared access grew asks its owner once.
- 2026-12-23: Knot's operation store is served as `notes` by the resident
  (Graphshell `3d96d72f`, Knot `c5e9953`). Woodshed's `music` combines records
  and takes from other devices, Hocket keeps projects in `music`, and Redshank
  keeps its library in `listening` (Woodshed `9d58e47c`).
- 2026-12-23: Graphshell's paired-device test keys a second device over live
  sync, reads what was sealed before it joined, and neither device undoes the
  other's edits. It uses a test domain on one machine. No application has been
  opened on screen against the installed Djinn, and none has run on two real
  devices.
- 2026-12-24: a domain that syncs opens as a plain store until this device
  holds the group key, then carries its sessions across at the next start. The
  plain store stays on disk (Graphshell `059f39a7`).
- 2026-12-24: `djinn --approve-domain` installs an application's signed
  validator, and a tool signs one with the owner's key (Graphshell `57c45035`).
  A domain with a guest validator does not sync on a device until that is done
  there. The command has not been run against a real vault.
- 2026-12-24: Woodshed, Hocket and Redshank ask for sync (Woodshed `c3bf02c1`).
  Turnstone keeps sessions, bin, clips and saved sources in `browsing`
  (Turnstone `6d04574b`, `f07998c9`).
- 2026-12-24: Djinn sealed synced domain data and kept document bodies under
  the local profile name. Pairing lets each device choose that name, so two
  devices with different names received each other's operations and could not
  read them. The seal now names only the lane and the person (Graphshell
  `ffa7f67e`). A device still opens what it sealed the old way, but its other
  devices cannot.
- 2026-12-24: Turnstone's two-device test passes (Turnstone `5fc4dd95`): a
  session edited together and apart ends the same on both. It uses two stores
  and two test vaults on one computer.
- 2026-12-24: Signalman keeps messages and contacts in `conversations`
  (Retinue `d7d0d9d98e3`). An account is claimed by two signatures, the
  station's and the person's, which answers O6 for stations. On 2026-12-25 Mark
  accepted that a stock Meshtastic or MeshCore radio, which cannot sign, is
  confirmed by its person alone.
- 2026-12-25: a save is checked by what it changes, so a history too large for
  the resident's 16 MB check still saves (Mere `03d24b297`, Graphshell
  `ca8f3c97`). 20,000 messages save, at 1.9 seconds for one more. Turnstone's
  sessions, Hocket's projects and Knot's documents still get the whole check.
  The same landing stores 1,000 short records in 4.8 MB where they took 34 MB.
  An older Djinn cannot read a store written this way.
- 2026-12-25: Gemot's list of a person's communities is `communities` (Gemot
  `d1741b84`), kept by Turnstone and by Isocosm when it hosts. Isocosm's
  campaigns are `worlds`.
- 2026-12-25: project recovery ran between two machines, Y-PC (Linux) and
  iMac-M4 (macOS), both ways. The draft arrived, the chosen files and the
  unsaved edit were restored, nothing was staged, and two later drafts made
  apart both survived. Its 30 tests pass on both systems.
- 2026-12-25: the applications' own two-device tests run both devices on one
  computer. Signalman's passes on Windows, Isocosm's and Turnstone's on Linux.
  All three fail on iMac-M4 (macOS), where the second device receives nothing.
  They find each other over the local network; tests that connect over loopback
  pass there. The iMac's firewall is a likely cause and has not been confirmed.
- 2026-12-25: landed as Woodshed `2589b464`, Retinue `85c5f86e078`, Turnstone
  `847c73e0` and Isocosm `7cb96f9d`. Confirmed stock radios (Signalman) have
  been tested with written journals, not with a radio.
