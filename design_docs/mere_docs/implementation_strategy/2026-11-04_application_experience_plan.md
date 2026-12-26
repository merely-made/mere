# Application experience: link-first sharing and the browser companion

**Status:** 2026-12-25. P0, S1 and B1 have partial implementation. The browser
half of [B2](#browser-companion) runs in headed Chrome and Firefox. So does
[B3](#b3-smolweb-retrieval-and-search-through-replaceable-gateways), against a
local gateway and site, and through Djinn on the same computer or a friend's. A fresh extension
has no Gemini pages until one of those is there ([D5](#decisions)). [S2](#s2-copy-a-link-to-an-owned-retained-edition) opens signed clips and
folders in Turnstone, in the extension and in a plain page.
[S3](#s3-audience-restricted-and-live-links)'s links for named people and links to
a live graph work in Turnstone. Headed Chrome and Firefox runs cover
bounded capture, restart, writer handover and read-only follower paths. S1's
reference copy and open path has a headless Chromium run. N2's local Woodshed
fixture passed on macOS desktop and in Chrome. Android, iOS and offline reopen on a
phone moved to the [phone hosts plan](2026-12-25_phone_hosts_plan.md) on 2026-12-25. N2's live
peer access passes in both browsers against a tune on another computer. Q1's speed
targets are met in Chrome and still open in Firefox. See [Progress and evidence](#progress-and-evidence)
for the scope of each run.

On 2026-11-18, the [native B2 slice](#native-turnstone) reached a local
Turnstone implementation with automated coverage of passage traversal.

**Design:** [portable application experience brief](../../2026-11-04_portable_application_experience_brief.md).
**First delivery:** a useful browser extension with no resident installed:
copy a source link, relate consented browsing, Fleece the current page, inspect
its link cloud with source context, open a node in the attached browser, and
reopen the local workspace. Add smolweb reads through replaceable gateways and
owned-release links without making either depend on a new transport system.

This is the cross-application integration plan in Mere. Graphshell's shared
library and web port supply the browser presentation; Turnstone supplies its
browser experience and native consumer. Do not create a second graph engine,
capture ledger or extension framework under the Turnstone name.

## Decisions

- **D1, begin with link-first sharing and the browser companion (2026-11-04):**
  **New delivery order; applies the brief and release-log D9–D11.** Mark:

  > alright, let's turn the application brief into an implementation plan, starting with link-first sharing and the browser companion. reuse what's already in the stack.

  Portable delivery precedes a contact workflow. Keep references, owned access
  and independent exports distinct. Start with the existing browser/capture
  and content seams; new glue must have a concrete missing boundary.

  Links: area applications · draws on release-log D9, release-log D10, release-log D11 · plans application-experience · summary begin with portable links and the browser companion using existing stack owners

- **D2, answer pending edits on self-takeover (2026-12-12):**
  **Refines P0, followers queue edits.** Mark:

  > Resubmit unchanged through normal Rust admission and show its answer

  The submitting view retains its sender across remount. When its own
  writer is ready, it resends each unanswered request with its original
  id, view, base and edit. The new writer uses the same admission checks as
  for another tab. Show each answer, including a stale refusal and its
  reason, outside the replaced follower mount.

  Links: area applications · plans application-experience · summary retain unanswered edits across self-takeover and show the writer's verdict

- **D3, who runs the two public Gemini gateways (2026-12-22):**
  **Refines B3, independently operated alternatives.** Mark accepted this
  recommendation:

  > I'd have you run one and someone you trust run the other.

  The bundled list names a gateway only once its operator has it running and
  gives its address. The second operator is not named yet.

  Links: area applications · plans application-experience · summary Mark runs one public Gemini gateway and someone he trusts runs the other

- **D4, holding clips on another own computer (2026-12-23):**
  **Refines N1, holding from the extension.** Asked "should a computer you leave
  on accept any clip your own named devices send, up to a size limit?", Mark
  answered, relayed by the project's coordinator:

  > Number 1, I say yes.

  Links: area applications · plans application-experience · summary an always-on computer keeps any clip its owner's named devices send, up to a size limit

- **D5, no public Gemini gateways (2026-12-23):**
  **Contradicts D3 and B3's first-install read; refines B3.** Asked "can a fresh
  extension go without them until someone installs Djinn or adds a gateway
  address? I'd say yes, since nobody then has to run a public server", Mark
  answered:

  > Sure.

  On who else may read for a person, he had said, relayed by the project's
  coordinator: "I would rely upon one's own devices, or you would be able to
  designate a friend", and that the friend's permission must be tied to the
  service. In the same answer he accepted one action for each new certificate,
  with a UCAN-style name; here that is `/gemini/fetch`.

  Links: area applications · replaces application-experience D3 · plans application-experience · summary nobody runs a public Gemini gateway; a person's own computers read for the extension, or a friend's Djinn they designate under a certificate for one action

## Ownership and reuse

| Existing owner and seam | Reuse here | Missing integration |
|---|---|---|
| Graphshell `handlers`, Chirograph advertised actions and `OpenAddressV1` | Typed address action, host offers and explicit acceptance | A narrow Copy link action and an attached-browser handler; keep native OS dispatch separate |
| Graph-kernel resource/access identity and the [link model](2026-10-28_link_model_plan.md) | Canonical resources, attributed assertions, link inspection, arrangements and promoted relations | Present occurrence context and copy/open actions; do not serialize derived pair links as new authority |
| Extension `background.js`, `capture-model.js`, `extension-profile.js`; Graphshell `capture.rs` | Consent, bounded capture queue, source scope, commit-before-ack and encounter-ledger admission | Browser lifecycle qualification, document-scoped page acquisition and a production local profile |
| Muniment IndexedDB and Graphshell's existing product/viewer split | Local graph, encounter persistence, persistence-state reporting and shared renderer | Production mount without fixture seed; concurrent panel/workspace admission |
| Genet Fleece, Inker document sessions and the existing capture/retention path | Extraction, canonical text/selectors, source evidence and selected clips | Per-hyperlink occurrence context and browser-acquisition adapter |
| `page-load`, `genet-host-api`, native `mere-fetch` and Errand | Request/outcome vocabulary, typed prompts, Stop/supersession, protocol fetch and parsing | Bounded gateway wire profile and asynchronous browser transport realization |
| Stickleback drops and the [release-log plan](2026-11-03_release_log_plan.md), R2/R4/R6 | Content identity, verified payloads, protected drops, release/reader authority and portable addresses | Product adapters for preparing, copying, opening and retaining selected owned content |
| Djinn/AppConnection, capability door and projection offers | Native/remote provider admission, leases, viewer authority and cancellation | Optional companion realization of the same actions, not a replacement local browser store |

The current site model is `crates/domain/site`; the
[source homes map](../technical_architecture/2026-10-28_source_homes_map.md#site-and-small-repository-scope-refinement-2026-11-04)
assigns the general static-site/serving library to Gemot. Implement against the
qualified owner at the time of the cut, without creating a second site model
or making ordinary publication require Moot membership.

Protocol-specific retrieval remains with Errand and host fetch composition;
Murm owns carriers and their observations. A gateway is a fetch-service
adapter, not a new Murm transport. Gaz/Gazette supply purpose-specific contact
and endpoint evidence later; Signalman can present routes later. Neither is a
prerequisite for copying a link or installing the companion extension.

## Contracts and constraints

These are implementation requirements, not new compile-ready APIs.

**Share preparation.** One small host action contract distinguishes:
reference; retained edition; and access to an owner-controlled live scope.
Its result exposes the canonical target, edition/live semantics, audience and
delegation scope, verification anchor where applicable, availability and
independent-retention status. The concrete types belong beside existing
address actions and release profiles, not a new sharing registry. UI state is
derived from the domain result; clipboard success is not publication success.

An ordinary URL needs no publication, signer, recipient or contact lookup.
An owned resource needs its selected export/grant and a reachable provider
before a peer-openable link is claimed. Do not copy a device-local resource ID
and label it shared. Unsupported modes are visibly unavailable. Contact
delivery is an adapter after link preparation; an email address is not proof
of the cryptographic audience.

**Resource versus delivery link.** Keep R4's canonical resource/edition
address independent of how another application opens it. Proposed browser
delivery is a replaceable HTTPS launcher carrying the public target/anchor in
its client-side fragment, plus paste/open inside the extension. Reuse the
existing web viewer and its self-hosted static distribution; do not require
every browser or OS to recognize the canonical custom scheme. The launcher
is neither a holder nor source authority, and need not receive the target at
its server. This is not an anonymity guarantee: its page code and the browser
handle the displayed target. Credential-bearing invitations need S3's own
reviewed delivery rules, not an arbitrary secret query/fragment. Freeze this
delivery encoding with R4 rather than adding a competing address grammar.

**Source and evidence.** Source URI, immutable acquired representation, exact
occurrence/selector, access identity, appearance and fetch route remain
separate. Preserve several hyperlink occurrences to one target. Fleece text
positions refer to its normalized text, not arbitrary browser DOM offsets.
A local observation is not an author's signed assertion. An inferred relation
does not replace the observed link or traversal that supplied its evidence.

**Identity and persistence.** Use a browser-local unassociated provenance
scope for local work without claiming custody-backed identity. Replace the
fixture mount; do not mint a fallback persona when a paired vault is locked.
Signing, private credential use and owner grant issuance require an admitted
provider until a separate browser custody profile is qualified. Public
reference copying, capture and public reading remain available without one.
Commit the IndexedDB transaction before acknowledging capture; prove reopen
in the separate restart gate.
Distinguish browser-local retention, eviction protection and a durable copy
on another device; `storage.persist()` is not a backup.

**Execution and network.** Packaged extension code owns privileged APIs.
Acquired content is data, parsed by the selected reader; it never becomes
remote executable code in a privileged extension page. Ordinary pages receive
no injected Mere APIs. Capture and gateway calls carry only their selected
inputs, never the full history or graph. Retention does not enable serving.

## Delivery order

```mermaid
flowchart LR
  P0[Production profile and contracts] --> S1[Copy and open references]
  P0 --> B1[Local browsing capture]
  S1 --> B2[Page link clouds]
  B1 --> B2
  P0 --> B3[Smolweb retrieval and search]
  S1 --> S2[Owned retained editions]
  S2 --> S3[Restricted and live access]
  B2 --> Q1[Browser product qualification]
  B3 --> Q1
  S2 --> Q1
  Q1 --> N1[Optional native providers]
```

The first reference/capture/link-cloud increment is independently useful.
Native B2 follows the existing Turnstone acquisition path. The shared Fleece
occurrence record feeds both hosts, and the engine read contract follows P8.
S2 consumes release-log R2/R4/R6 as they qualify; it does not reimplement
them. R1's fork publication, off-iroh carriage, anonymous overlays, generic
applets and browser-engine parity do not block S1/B1/B2. N1 may proceed earlier
for private issuing/hosting, but absence of N1 cannot disable those increments.
Performance and accessibility are gates in every browser phase, not a final
optimization pass.

## Phases

### P0. Production local profile and bounded action contracts

**Owner:** Graphshell shared host/web port; receiving Turnstone profile.

Separate normal extension startup from scenario seeding in
`turnstone/ports/graphshell/src/web_tree/product.rs`. Give the installed profile a
stable local provenance/store identity and explicit lifecycle; retain fixture
identity only in fixture entry points. Reuse the existing product/viewer
feature split rather than pulling authoring, native engines or custody into
every browser surface.

Freeze thin host adapters for Copy link, attached-browser open and page
acquisition, using the advertised-action and address-kind machinery. Validate
message sender, tab/document generation, operation correlation and byte limits
at the extension boundary. Page-supplied labels, URLs and messages cannot
authorize a host action. Define profile/epoch invalidation for pending work.

Panel and workspace views must share committed state under one writer or the
existing owner transaction/admission mechanism. Do not assume multiple Wasm
mounts may independently seed or overwrite one database. Reuse request
sequencing and transactions; a new general event bus is unnecessary.

**Done when:** a fresh install opens empty production state without the native
host or fixture persona; close/reopen preserves its local scope; scenario
fixtures still use separate stores; a second simultaneous view observes the
same committed graph without lost edits; stale or wrong-document messages
cannot mutate it; identity-gated operations name the missing provider.

### S1. Copy a reference and open it in the attached browser

**Needs:** P0. **Owner:** shared Graphshell actions plus extension host adapter;
native Turnstone adopts the shared preparation result.

Make Copy link primary for a selected resource. Reuse kernel address parsing
and source resolution, preserve the actual target/query/fragment rather than
silently substituting a tracking-cleaned history identity, and show what is
being copied. An explicitly selected cleaned reference is a separate result.
Delivery uses the host clipboard on a user gesture; refusal leaves selectable
text and a visible failure, not a false success. OS share delivery is optional.

Realize the existing address-intent family through an attached-browser
handler. Ordinary HTTP(S) nodes use the current browser's tab API; smolweb
nodes route to the extension reader when supported. Keep the native
`system.default` handler and its reviewed OS dispatch distinct. Unknown,
executable, internal and unsupported schemes are refused, not passed to a
shell. No display or hover alone dispatches navigation.

**Done when:** copying an external reference works without identity/contact
access or a resident; a second clean client can open the exact address;
forwarding changes no source permissions; two occurrences copy the selected
target correctly; clipboard denial and unsupported schemes are reported; open
lands in the attached browser without launching another browser/application.

### B1. Relate browsing locally, with the resident absent

**Needs:** P0; exercise S1 as soon as available. **Owner:** extension capture
adapter, Graphshell capture host and Eidetic encounter ledger.

Reuse `capture.status/configure/pull/ack`, source profile/history generation,
parent evidence and the existing atomic graph/access/trace/ledger transaction.
Preserve sanitization, excluded origins, private-window policy, bounded queues,
coverage reports and permission removal. History permission is for visits;
it does not grant page DOM access. Revoke stops future intake and pending work;
forget uses the existing ownership-aware removal rather than deleting a
canonical resource another owner retains.

Mount the same workspace through Chrome's side-panel and Firefox's sidebar
adapters, with the existing extension tab as the full workspace/fallback.
Keep browser-specific panel lifecycle out of graph semantics. User-selected
new-tab/home entry is additive; PWA delivery later shares the presentation,
not extension permissions. MV3 worker globals are never the only durable
capture queue. Native bridge failure does not fail local startup.

**Done when:** headed Chromium and Firefox each capture a consented traversal,
show its actual evidence, restart the background worker/browser and reopen
the same local graph without a resident; duplicate delivery is absorbed;
failed transactions do not ack; out-of-order/missing-parent intake retains
honest coverage; permission removal and source-generation change reject stale
events; private/excluded browsing stays out of the retained/exportable set.

### B2. Fleece a page into an inspectable link cloud

The extension delivery needs S1 and B1. Native Turnstone starts from its
existing document sessions and source admissions and can proceed independently.
Genet Fleece extracts evidence, Mere interprets linked data and Graphshell
provides the common graph and inspector. Each host owns acquisition and consent.

#### Native Turnstone

Use the native reader and canvas already in Turnstone. Open **Panes →
Document connections… → Explore resource neighborhood** from the current
document. Browse a one-hop neighborhood from that document or, with a
passage selected, start with the links in that passage. Clicking a resource
recenters the neighborhood and reveals its incoming and outgoing observations
within the available sources. Clicking a link inspects its evidence. Opening
the focused address is a separate action through the existing browser route.

1. **Use the existing first slice.** Turnstone's local implementation at
   `2784b73d` uses the Cambium graph swatch, the active graph's settled HTML
   source admissions and Inker's `DocumentSession::clip`. It uses Fleece for
   title, anchors and embedded JSON-LD blocks and Mere's offline JSON-LD parser
   for named-resource relations. Its temporary projection records the source
   address, capture hash and anchor or block context. It bounds source count,
   capture size, relations and displayed evidence and reports partial coverage.
   The native build check and passage-to-resource regression passed. Headed
   keyboard and pointer behavior remain to be checked. This cut is session-only
   and has an inline evidence panel.
2. **Share the occurrence and inspector path.** Extend the
   [Fleece preservation contract](https://github.com/merely-made/genet/blob/main/design_docs/2026-09-05_fleece_preservation_contract_plan.md)
   with one ordered record per hyperlink containing the raw href, rel, anchor
   text and its canonical text range or an explicit unanchored status.
   Include source-relative text quote and position selectors wherever a range
   resolves. Reuse the supplied effective address and document base. Bind
   passage links to the clip's observed representation and selected occurrence
   keys. Page-level JSON-LD keeps its own block evidence. Move extraction off
   the paint path, cache by capture, base and extraction profile, and drop
   results from superseded or revoked admissions. Have the native canvas open the
   common link inspector with the selected edge and its individual evidence
   rows. Those rows keep their direction even when one stroke represents a
   pair. Expose source, acquisition kind and any coverage limits.
   Genet `206d67a33e3` adds the occurrence record and passes the selected
   anchor orders through the Livery and scripted clip selectors. The native
   neighborhood can match Livery's source response against its admission and
   inspect the exact hyperlink order with Graphshell's observation reader.
   Moving extraction off the paint path and applying the same evidence reader
   in the browser companion remain follow-up work.
3. **Adopt the post-split read and retain path.** Use the
   [P8 link-cloud contract](2026-11-07_engine_split_plan.md#link-cloud-consumer)
   for resource neighborhood and evidence reads. A Resource is the addressed
   thing. A capture is a particular representation with an acquisition record.
   An occurrence picks out part of that capture. The host's content node and
   layout remain Surface state. Offer session-only discovery by default and
   separate choices to keep a reference or keep the evidence and its source
   representation. Show what each choice stores and which supports offline
   evidence. Reuse the existing capture, retention and source-owned removal
   paths. Clearing a session source removes its temporary observations.

The native slice is ready when a document with repeated links and an embedded
statement can be explored by pointer and keyboard, without leaving the reader
until an explicit open. Selecting a passage reveals its links alone, and
moving to a neighbor finds evidence from other available sources. Inspection
can distinguish repeated occurrences and shows whether evidence is an anchor
or a JSON-LD block. Test a changed or forgotten source while extraction is
pending and verify the result cannot reappear. Offline reopen is a later gate
for explicitly retained evidence.

The [shared milestone](2026-11-07_engine_split_plan.md#shared-milestone-a-pages-claims-to-a-shacl-finding)
(2026-11-19) takes this slice's kept-source path on to a SHACL finding and back
to the claim. Offline reopen of that one kept source is the milestone's
condition; this slice's own gate stays as written.

#### Browser companion

Start with a user-invoked current-document acquisition using the browser's
`activeTab`/scripting model. Ongoing DOM observation is an additional
per-origin opt-in. Restricted pages, inaccessible frames, closed shadow roots,
truncation and changed documents produce explicit coverage, not invented
complete snapshots. Bind the bounded snapshot to the actual sender document,
final source/base URL and acquisition kind; an observed DOM snapshot is not
an original network response. Do not refetch through a gateway to pretend it
is the browser's authenticated current page. Respect the existing capture
policy and exclude credential/form-control values from the default acquisition;
permission to observe visits is not consent to capture every page input.

Consume the same Fleece occurrence record as the native path. The existing
`extract_links()` keeps repeated anchors and their text. The new occurrence
record supplies the surrounding text and selectors, through the shared
normalizer and quote resolver.

Project assertions into the existing graph. Hover and keyboard focus expose
the selected occurrence, source and evidence; several contexts remain
selectable for one target. Reuse the existing link inspection and arrangement
machinery. Automatic updates preserve manual placement/pinning and selected
context. Fields/tags use the existing curation/dynamics owners; do not create
extension-only physics or save transient path geometry as source truth.

**Done when:** repeated links to one target retain distinct contexts; base
resolution, Unicode/combining text, changing DOM and unavailable subframes have
positive/refusal fixtures; hovering/focusing after offline reopen shows the
captured context rather than requerying the live page; URL deduplication does
not merge occurrence evidence; observed, traversed and inferred relations are
distinguishable; pan/drag/open remain responsive during acquisition/layout.

**Browser progress (2026-12-22).** The toolbar button or context menu reads one
page, once, by the person's action. Each link keeps its own text range and
surrounding words. The page and its links are kept in the local profile, reopen
offline, show in a second view, and are forgotten with the page's address. A
newer capture of a page replaces the older one. Sixty-four linked addresses are
drawn by default, and the person can change that. Form fields, hidden parts
(including closed `<details>`), frames, excluded sites and private windows are
left out, and the inspector counts what was left out on the page. `activeTab`,
`scripting` and `contextMenus` became install-time permissions. See the
[browser receipt](../../archive_docs/receipts/2026-11-04_application_experience_plan_receipts.md#2026-12-22--b2-page-links-in-chrome-and-firefox).

Pointing at a kept link, or moving to it with Tab, shows the page, time,
surrounding words and address it was seen with, offline too. A page that keeps
changing is read as one moment (Turnstone `f3e27c5a`).

**Every time on this site** keeps a chosen site's pages by itself, after the
browser's own prompt for that site. A page is read when it loads and again after
it changes, at most every 30 seconds, until the person presses Stop or takes the
permission away. No site starts with it on.

A page's JSON-LD is read and listed as the page author's own statements, apart
from its links. Remote contexts are not fetched.

Still open in the browser: pan, drag and open under load, which Q1 measures.
Captured text has a stray space where punctuation directly follows a link. The
space comes from Fleece's text extraction. Turnstone checks kept clips against
freshly extracted text, so removing it would break saved clips until extraction
carries a version.

### B3. Smolweb retrieval and search through replaceable gateways

**Needs:** P0/S1; independent of release-log R1 and anonymous carriers.
**Owners:** portable `page-load` vocabulary, browser async fetch adapter,
native `mere-fetch`/Errand service composition, existing Nematic readers.

Add a versioned, bounded wire realization beside the existing sans-IO
`page-load` vocabulary, with a transport-free optional codec. Feed it through
the existing request IDs, typed outcomes, Stop and supersession. The browser
uses asynchronous HTTPS; it must not import the blocking `Fetch` handle or
its Tokio runtime. Native gateway composition reuses the existing protocol
fetchers. This wire adapter is new work, not an existing API claim.

First qualify public Gemini reads and the existing gemtext reader. Responses
carry original bounded bytes, requested/final canonical source, media type,
native protocol status/prompt/redirect facts and route/observer facts. HTTP
gateway failure is distinct from origin protocol failure. Preserve typed input,
client-certificate and certificate-change outcomes; gateway-observed TLS is
labelled as such. No shared client identity, silent certificate acceptance,
POST-to-GET conversion or implicit submission. Sensitive input and private
credential operations require an explicitly capable route; the public profile
refuses them. Add Gopher/Micron only through the same profile and their own
protocol tests, not by labelling rendered HTML as original bytes.
Adapt Nematic's portable document output to the existing Graphshell reading
presentation in `turnstone/ports/graphshell/src/web_tree/reading.rs`; native Pelt/window
hosting is not the browser retrieval implementation.

Bound decoded and encoded bytes, metadata, redirects, time, concurrency and
parser work; cancel superseded requests. A shared gateway's deployment policy
must prevent unintended private/loopback/link-local fetching, including after
DNS resolution and redirects, and bound client resource use. An admitted own
device can have a distinct explicitly configured local-network policy.

**Supplier progress (2026-12-22).** `mere-pageload` has the wire format behind
its `wire` feature (Inker `32d0f6d`). Errand can fetch over a connection the
caller already dialed (`571d8ca4`) and can parse without its networking
(`2a03f752`), so Nematic compiles for a browser (Inker `9fe09a1`). The gateway
service is `host/crates/system/smolweb-gateway` in Graphshell (`5111056c`).

**Browser progress (2026-12-22, Turnstone `f3e27c5a`).** A `gemini://` address or
a few words in the search bar asks the gateways in the person's list, in order.
A failing gateway is passed over, and the last good one is asked first next
time. The original bytes are kept and reopen offline. The inspector names the
gateway that read a page and any it passed over, and says the browser did not
check the site's certificate. Links, a site's questions, Stop and search work.
Private questions, client certificates, images and text that is not UTF-8 are
refused with a reason. See the
[browser receipt](../../archive_docs/receipts/2026-11-04_application_experience_plan_receipts.md#2026-12-22--b3-gemini-pages-in-chrome-and-firefox).

The bundled list names no gateway, by [D5](#decisions). Both bundled search
addresses, Kennedy and TLGS, answered a search on 2026-12-23.

**A friend's Djinn (2026-12-24).** A browser with no Djinn holds a key of its own.
It saves a request file; the friend answers it in their Mere window, under
**Reading for friends**, with a permission file. That is a Dramatis certificate
for one action, `fetch` on `/gemini`, held by the browser's key, for one computer
and with an end date. The two meet over iroh at the friend's relay, which cannot
read the pages, so the friend needs no public address. The friend's Djinn checks
the certificate on every read, so withdrawing it takes effect at the next one. By
default it allows 30 pages a minute for each friend, four at once in all, and 30
days. A relay must be named in Djinn's `coop_relay_urls`, which is empty by default;
without one, turning this on is refused with that reason. Gopher pages do not go
this way. (Graphshell `928f7741`, Turnstone `926e2047`.)

**Micron (2026-12-24).** The extension opens a NomadNet address such as
`<node>:/page/index.mu`, keeps the original bytes and follows links to the same
node. The gateway or Djinn that reads it needs the IP address and port of a
Reticulum TCP interface in its settings. Neither has a default, and one without it
is passed over. Each read uses a new Reticulum identity. Form fields and request
links are shown as text and nothing is sent. A friend's permission does not cover
Micron. It has been tested against Retinue's own node on one laptop, not a public
Reticulum network or stock NomadNet. (Graphshell `310936f8`, Turnstone `ef739801`.)

**Gopher (2026-12-23).** The gateways and the extension also read Gopher menus,
text files and searches. Text is shown exactly as it was sent. Gopher has no
certificates or encryption, and the inspector says so.

Ship a replaceable provider catalog; endpoint hints are not resource authority.
Prefer admitted own devices, then a designated friend's. No public default ships
([D5](#decisions)); an extension with no route says what would give it one.
The catalog is bundled/cached and does not receive every requested URL. Keep
route choice stable within policy and inspectable; refuse a privacy/credential
downgrade. Never upload history/graph for selection.

Search retained resources through the existing
`turnstone/ports/graphshell/src/web_tree/product/query.rs` and retained-content query
seams. A remote
smolweb search provider is separately configured and receives the submitted
query only; its results are references opened through the selected reader
route. A fetch gateway is not implicitly a search index.

**Done when:** a fresh extension says that Gemini pages need Djinn or a gateway
address; with either, it reads and searches supported smolweb, preserves native
status and canonical identity, and survives one configured provider's loss
without a mandatory central resolver; a friend's Djinn reads only for a holder of
its certificate, within its limits and until the end date; late replies
cannot replace a stopped/newer load; malformed/oversize answers fail within
bounds; original bytes render and reopen offline; gateway translation is not
called end-to-end origin verification; route changes and credential refusals
are visible. Test client-verifiable signed-release evidence separately in S2.

### S2. Copy a link to an owned retained edition

**Needs:** S1; qualified release-log R2/R4/R6 supplier work.
**Owners:** release/reader domain, selected-export adapters and receiving hosts.

Reuse `fleece::portable_clip::export_selected_clip`, `ClipPackageV1` and the
existing source/part/selector model for clips. Reuse site snapshot V1 for
sites, and Stickleback's selected export/drop/chunk verification where the
release carries operations/blobs. Apply a domain selection before traversal;
neither export the whole graph nor follow source URLs/private backing as
implicit dependencies. A local clip package is not yet a discoverable release.
Use the receiving `ClipExportScope` and reading/export lifecycle rather than
adding a second selection/review implementation in the extension.

Bind the selected bytes/provenance to the release-log plan's authority and
address grammar. Provider hints remain hints; local readers verify the
original bytes/evidence before admission. A capable extension uses the same
portable verifier and remembered-history rules as native readers; no native
transport is pulled into that verifier. Preserve authenticity versus limited
freshness. Missing objects remain pending, never a falsely complete edition.

Supply the browser's missing read realization: a holder/gateway can return
the original bounded release evidence and manifest/blob objects over HTTPS,
using the same drop/blob identities and codecs. Native iroh availability alone
does not make a browser-openable link. An admitted WebRTC provider is an
additional route, not a mandatory first-install dependency. Keep this original
byte path distinct from R9's translated-HTML publication view. Open/paste and
the HTTPS launcher must resolve the same canonical target and verify the same
edition; a launcher domain change does not change resource identity.

Prepare/publish through the owning domain. Copy link becomes available when
its selected availability condition is met. Distinguish prepared, verification
failed, replication pending, available, retained locally and serving. Reuse
holder acknowledgements and configured completion policy; a transport/drop
receipt is not a new durable holder promise. The receiver explicitly keeps
the edition under its own local retention policy.

**Done when:** an ordinary browser delivery link and extension paste/open
reach the same edition; browser/native clients exchange one selected annotated clip
with only approved parts, verified content and original provenance; a cold
reader succeeds without contacting the author when a holder remains; tampered,
truncated and known-rollback material refuses; an older authentic release
states freshness limits; an independent copy reopens after the publisher and
gateway disappear; edits acquire recipient lineage without original-author
authority; no private history, grants or undeclared backing leaks into export.

**Status, 2026-12-22: partial.** A clip travels as one static file, a
Stickleback drop holding the signed edition and its payload, so no server
program is needed. The link is `https://host/open.html#knot://…`. The browser
keeps the part after `#`, though the host still sees which clip file is
fetched. `gemot-site`'s `clip_file` packs and verifies it on every client.

- Turnstone's **Share newest signed clip** writes the file and copies the link.
  Signing follows the profile as it unlocks and locks.
- **Share a signed folder** signs a whole folder as one file and leaves hidden
  files out. A folder link opens as one page listing its files, in all three readers.
- After sharing, Turnstone asks the link's web address for the file. If it is not
  there, or something else is, Turnstone says what to upload before it copies the link.
- Turnstone opens the link itself, checks the file and shows the clip with its
  source and key. If the file is missing or changed, it says so. It keeps each
  file it opens, up to 256 MB in all, and opens that copy when the site is gone.
- The extension opens the link or the bare address, tries listed clip hosts
  when the first is gone, keeps the clip and reopens it offline.
- `ports/graphshell/web/clip-page` opens the same link without the extension.
  That page comes from the clip's own host, so it cannot vouch for itself; it
  says so and gives the address to check elsewhere.

Open:

- Turnstone has no host to ask for a bare `knot://` address.
- Links between files in a shared folder do not work in the one-page view.
- Availability is checked once, at sharing. Holders and replication are not shown.
- The associated clip key signs every clip as its first edition, so a second
  associated clip looks like a rival history and is refused. That tier is off
  by default and belongs to the release log.

### S3. Audience-restricted and live links

**Needs:** S2 plus the applicable domain's grant/credential provider.
**Owners:** domain authority, Dramatis custody/admission, Gemot for governed
sharing; Graphshell/Turnstone supply the receiving presentation.

Extend the same preparation/open result for a named persona, selected kin/kith
subset and an explicitly public/bearer mode where the owner supports it.
Reuse existing delegation and protected drops in governed cases; ordinary
sharing needs its own qualified issuer/verifier adapter and stays usable
without an obligatory Moot. Do not infer that a contact endpoint is the
audience key or that a signed package grants access to a mere.

Live co-op uses the existing admitted host/projection session; governed Moot
exposure and static site publication retain their existing owners. Forwarding
an identity-restricted link conveys no grant. Revocation/expiry/disconnect stop
future admitted access as specified by the owner, without claiming erasure of
independent plaintext already retained. Namespace-following replicas are
explicitly different from independent exports; adopting Willow is not part
of this plan.

**Status, 2026-12-23.** `gemot-site`'s `named` module seals a clip or folder to
the device keys of chosen people. The key comes from a key card, a small file
each person saves from Turnstone and sends.

- **Share a signed folder with people** seals the folder to the chosen cards and
  to its author. Someone else who opens the link is told it is not for them.
- The extension asks Djinn on the same computer to unlock the file, as
  [N1](#n1-optional-native-providers-and-later-application-profiles) describes.
  The plain page has no such route. It says who can open the link and to use
  Turnstone.
- A live link carries the invitation Co-op writes for one guest, sealed to that
  guest, so the owner's network address is not in the public file. **Share a live
  graph invitation** makes it and **Join live graph** accepts it.
- The page says the link is not a copy, until when it can be used, and that
  joining shows each side the other's network address.
- A joined graph keeps its own pane, which tries to connect again after a
  restart. Ending access removes the graph from the guest's screen, and the pane
  then says why it cannot connect.

Open:

- A live link names one device. A person with several devices sends a contact
  file from the one they will use.
- The device that made a key card must open the link. A new device needs a new card.
- Sharing with a Moot or a kith group is not offered. People are chosen one by one.

Runs: [app receipt](../../archive_docs/receipts/2026-11-04_application_experience_plan_receipts.md#2026-12-23--s3-links-for-named-people-and-live-links).

**Done when:** the intended persona opens a restricted link and a third persona
cannot after forwarding; the same delivery path can carry a public reference
without claiming audience control; stale sessions/grants refuse after the
owner's authority change; an exported copy remains independent; live links
report an offline host instead of masquerading as an offline retained edition.

### Q1. Product and performance qualification

**Needs:** B2/B3 and the S2 receiving path for the combined release; qualify
the earlier reference/capture increment independently. **Owners:** Graphshell
web host, shared rendering/dynamics suppliers, Turnstone receiving profile.

Extend existing `web_timing`, scenarios, browser capture smoke fixtures and
host tests. Do not add a parallel benchmark or synthetic-browser framework.
Keep native, API-simulation, Wasm compilation, headed extension behavior and
physical device evidence separate. Test Chromium and Firefox, native provider
absent, and declared old/new supported hardware. Browser-store distribution
and installed release IDs need their own install/update/revoke receipt.

Proposed initial stress fixture: 10,000 retained encounters, 500 visible
resources and 1,000 displayed relation pairs; repeated occurrence contexts;
continuous capture/layout updates, plus a 1,000-visit queued replay and bounded
page extraction during pan, drag, hover/focus and node opening. Freeze input
sizes, queue caps and actual browser/display configuration before measuring.
Use projection/visibility bounds rather than loading/drawing every retained
resource. Extend timing with p99, missed-refresh and input-to-visible latency.

At a 60 Hz display, target p95 presented-frame interval within 1.1 refreshes,
p99 within two refreshes, fewer than 1% missed refresh opportunities, and p95
input-to-visible response within 50 ms across the active fixture. Record long
stalls and memory/queue high-water marks. These are proposed acceptance
thresholds, not measured performance. Averages, stopped dynamics or a hidden
panel do not pass. Browser scheduling/GPU traces are not proof of native
physical scanout. Fix repeated work at its shared owner after profiling.

**Done when:** the applicable increment passes headed browser lifecycle,
keyboard/focus/readability and active-load pacing gates with frozen workload
and source/bundle identities; denial, provider failure, restart and offline
reopen are exercised; any reduced supported workload is explicit in the
release profile rather than hidden by a headline 60 fps claim.

**Progress, 2026-12-25.** The full stress fixture meets all four speed targets in
Chrome on the Windows laptop. Firefox misses them so far, and has had no run on a
quiet machine since it went back to WebGPU. Its canvas showed black areas because
it puts a canvas on screen before the GPU has finished drawing it. The extension
now draws each frame aside in Firefox and copies it across when it is done.
Typing speed is unmeasured. See the [speed receipt](../../archive_docs/receipts/2026-11-04_application_experience_plan_receipts.md#2026-12-25--speed-and-black-areas).

### N1. Optional native providers and later application profiles

**Needs:** the corresponding local action/reader contracts; does not block
S1/B1/B2 or public B3. **Owners:** existing Djinn/capability door, domain
providers and product shells.

Reuse AppConnection, native messaging, provider permission/viewer grants,
generation leases and bounded request framing. Native/paired providers add
direct smolweb, custody-backed issue/decrypt, publication and holding. Preserve
the local browser store and resource identity when routes attach/detach;
invalidate late results without dropping independent local data. Serve only
after an explicit retention/serving choice. Existing WebRTC admission and
carrier qualification remain in the [browser carrier plan](2026-10-28_browser_carrier_plan.md).

**Done when:** attaching a native provider changes available operations/routes
without changing canonical resources or requiring data migration; locked
custody and disconnect have bounded refusals; ordinary capture/copy/read still
work after detaching; holding uses release-log R5's custody/availability gates.

**Status, 2026-12-23: reading, unlocking and signing.** The extension can use Djinn on the
same computer, over its existing native messaging connection.

- **Read through this computer** adds the computer to the top of the person's
  list of gateways. Djinn then reads public Gemini and Gopher addresses itself,
  eight at a time, and refuses private ones. The gateways below it stay as they
  were, and one of them answers when Djinn does not.
- A link locked for named people opens when it names the profile Djinn is using.
  The extension sends the file's lock, which holds none of the content, and gets
  the key to that one file. The reader's own key stays with Djinn.
- **Sign these words as a clip**, in the menu for words picked on a page, shows
  them in the extension first. **Sign and keep** sends the words, title and address
  to Djinn, which builds the clip and signs it with a new key that names no
  profile. The extension checks that the result holds what it asked for and keeps
  it like any other signed clip. **Save its file** gives the file to put on a site,
  and a `share_page` line in the settings makes copied links point there.
- With Djinn stopped, a locked vault, or a link for someone else, the extension
  says which. Pages already kept do not need it.
- The panel for these pages says whether Djinn is running, which computer it is
  on, and whether pages are read through it (2026-12-25). Djinn sends the name the
  person gave the computer, or else the computer's own; an older Djinn sends none.
  A page's details say what read it.

**Holding from the extension (2026-12-23).** **Keep on my other computers**, in a
clip's details, leaves a copy with the person's paired computers through Djinn.
Another of their browsers then opens the clip's link from there when its site is
gone. Release-log R5 was met, but a holder took only the logs its owner lists by hand, and each clip signed
here has a key of its own. Mark's answer (D4) is that a computer accepts them from
the person's own named devices, up to a size limit. Murm's holder has that rule
(`8ea3ffa`) and Djinn turns it on (Graphshell `c388f630`): by default up to 1,024
logs, 64 MiB each and 1 GiB in all, under `own_devices` in the holder's settings.
Two paired test devices pass it, over a restart and after unpairing.

Open: a stranger still needs the holder's ticket to read a held clip, and no app
offers one yet.

Runs: [browser receipt](../../archive_docs/receipts/2026-11-04_application_experience_plan_receipts.md#2026-12-23--browser-companion-chosen-sites-page-data-gopher-and-this-computer).

N2 owns focused mobile receiving. A PWA must declare its actual permission/storage
profile and needs no browser-history APIs. Shareable applets need packaging,
instance grants and upgrade/revoke gates over existing mods/contributions.
These require separate bounded implementation cuts before execution. General
applet ABI, OHTTP/anonymity services, WPT/Widevine, other-platform app runtimes
and Distillery enrichment do not enter this first delivery's dependency cone.

### N2. Portable surfaces across hosts

**Needs.** Reuse the Woodshed guest block's scene and vector sheet (`graphshell/design_docs/graphshell_docs/technical_architecture/2026-11-06_guest_blocks.md`)
and Graphshell's existing projection offers and revision-checked actions. Take
the reference product and supplier boundary from [engine split P3 and D23](2026-11-07_engine_split_plan.md).
The portable view can be exercised with a local fixture before peer and replica
suppliers are ready.

**Owners.** Woodshed supplies the tune presentation and domain actions.
Graphshell owns the shared presentation and session contract. Turnstone owns
the reference interaction and its return to the original passage. Each host
supplies platform navigation, input, accessibility and lifecycle handling.

Use one fixture: open a Woodshed tune from a passage, show its chart revision
and provenance, invoke one permitted action, and return to the passage. Record
the following gates independently:

1. **The same tune on each host.** Desktop and web render the same provider's
   tune and offer the same permitted action. Verify the resource identity,
   revision and source, the action's result, and the restored reading position.
   Record the actual host and platform for each result. Android and iOS are
   [phone hosts P5](2026-12-25_phone_hosts_plan.md#p5-the-four-host-tune-n2-gate-1).
2. **Live peer access.** Run the interaction over an admitted connection to a
   peer that owns the tune. Exercise disconnect and re-admission, then verify
   that stale or revoked intents leave owner state intact and get a clear
   response. Reuse the [browser carrier plan](2026-10-28_browser_carrier_plan.md)
   for WebRTC and record the actual carrier and reachability path for each
   live run. Phones repeat it in [phone hosts P7](2026-12-25_phone_hosts_plan.md#p7-a-peers-tune-on-a-phone-n2-gate-2).
3. **Offline reopen.** Moved whole to
   [phone hosts P6](2026-12-25_phone_hosts_plan.md#p6-the-persons-music-offline-n2-gate-3).

**Progress on gate 1.** The local fixture passed in the Graphshell Blocks
window on Intel macOS and in headed Chrome on the same Mac. Both hosts used the
same signed Woodshed guest, wrote the same chart revision, and restored focus
to the originating passage link. Turnstone integration is a separate run. See the
[N2 desktop and web receipt](../../archive_docs/receipts/2026-11-04_application_experience_plan_receipts.md#2026-11-10--n2-woodshed-on-desktop-and-web).

**Gate 2 passes in the browser extension (2026-12-25).** Chrome and Firefox on one
computer opened a tune owned by another over WebRTC on a home network, and changed
it. An ask that came too late, one after the permission was withdrawn, and a
disconnection all left the owner's tune as it was, and the page said why. The owner
was the test host `c4_webrtc_host`, and the offer reached it through an SSH tunnel.
No run has used Turnstone's native window, a relay, or two separate networks. A
Windows computer with its usual firewall was not reached as the owner. See the
[live tune receipt](../../archive_docs/receipts/2026-11-04_application_experience_plan_receipts.md#2026-12-25--a-tune-owned-by-another-computer).

The full live-editor handoff follows the portable-view gate. Qualify each
platform's editor mount and return behavior separately.

## Findings — source inspection, 2026-11-04

- Mere `a9fa5c85c`: the extension manifests install storage/native messaging and
  make history/tabs/webNavigation optional; they do not yet declare the panel,
  active-document acquisition or gateway-host permissions above. The action
  currently opens `graph.html`; `bridge.js` owns native connection separately.
  `loader.js` prepares capture then mounts the Wasm portal. Sources:
  `turnstone/ports/graphshell/web/extension/README.md`, manifests/background/bridge and
  `turnstone/ports/graphshell/web/loader.js`.
- The current product mount opens IndexedDB but constructs
  `SelectedPersonaRef` with `FIXTURE_PERSONA_ADDRESS` and calls
  `GraphshellApp::open_or_fixture`: `turnstone/ports/graphshell/src/web_tree/product.rs`.
  That is a reusable reference host, not qualified production profile identity.
- Address offers already exist in `ports/graphshell/src/handlers.rs`; the
  receiving native web-only dispatch is
  `turnstone/ports/graphshell/mere/src/browser.rs`. Neither proves a browser clipboard
  or attached-tab realization exists.
- `inker/crates/fleece/src/page_links.rs` resolves/deduplicates targets. Genet's
  `genet/components/fleece/src/lib.rs` has a rect-free `Link` with href/text/rel
  and canonical-text selector facilities, but no full per-link context record.
  This shape was also checked on fetched Genet main `55f3908edff`.
- `inker/crates/fleece/src/eidetic_bridge.rs` preserves caller-supplied capture
  evidence; `inker/crates/fleece/src/portable_clip.rs` exports approved part closure
  without traversing private backing or external source URLs.
- `inker/crates/system/page-load/src/lib.rs` already gates outcomes by request and
  carries typed input, client-certificate and certificate-change failures.
  `graphshell/host/crates/system/fetch/src/handle.rs` is explicitly blocking and refuses
  unsupported rich requests. Reuse the former in Wasm; reuse the latter only
  behind the native adapter.
- `genet/components/genet-host-api/lib.rs` has portable request/response
  contracts. They do not alone encode smolweb prompt and route-observer facts.
  A bounded gateway codec remains new work, not a generic serialization of an
  HTTP-looking success response.
- Eidetic `171f7892`: `eidetic/crates/stickleback/src/drop_io.rs` has domain
  `DropExportSelector`, budgets, staged import and verified chunks. Transport
  carriage or a drop receipt does not itself establish audience or retention.
- Turnstone `b14538d9` keeps native-browser completion in
  `turnstone/design_docs/2026-11-02_browser_surface_implementation_plan.md` and
  protocol adoption in
  `turnstone/design_docs/2026-11-02_unusual_protocols_browser_plan.md`. Those
  native engine/platform gates are not extension-only delivery prerequisites.
  The historical extension-companion plan remains archived; this plan owns
  the current forward integration, not its obsolete companion-mandatory model.

Browser constraints checked against primary documentation on 2026-11-04:
[activeTab](https://developer.chrome.com/docs/extensions/develop/concepts/activeTab),
[Chrome side panel](https://developer.chrome.com/docs/extensions/reference/api/sidePanel),
[Firefox sidebar](https://developer.mozilla.org/en-US/docs/Mozilla/Add-ons/WebExtensions/API/sidebarAction),
[MV3 worker lifecycle](https://developer.chrome.com/docs/extensions/develop/concepts/service-workers/lifecycle).
Exact browser versions and packaged permissions are frozen per qualification;
an API being documented is not a passing receiving test.

## Progress and evidence

- 2026-11-04: plan written from the application brief and current source seams;
  D1 records delivery order. No implementation phase or runtime gate closed.
- 2026-11-04, first P0/S1/B1 cut (Graphshell port; not qualified):
  - **P0.** `graphshell::local_profile` and `GraphshellApp::open_local`: the
    extension mints a `graphshell.local-profile/v1` record; the page opens
    `graphshell-local-v1` (latest session or empty, never seeded) and attributes
    work and capture to `graphshell://local-scope/<id>` and its browser, not the
    fixture persona/device. `?fixture=` routes keep their stores. One writer per
    profile: a page-lifetime Web Lock; other views stand by and hand over only
    while `data-writer-busy` is false. `background.js` answers only its own
    pages and refuses messages over 64 KiB.
  - **S1.** `prepare_reference` keeps the exact address and names this-device
    reach; graph ids, inline data and internal schemes refuse. `browser.attached`
    opens accepted HTTP(S) addresses through `tabs.create`; other schemes refuse.
    In the local profile, `system.default` names the missing native host.
  - **B1 (partial).** The capture consent panel, lost with `component.html`,
    returns in the extension's own `graph.html`; Chrome side panel and Firefox
    sidebar declared.
  - Checked: graphshell lib tests (321 pass), extension Node smokes, and an
    unpacked load in headless Chrome for Testing 1234: empty fresh open, second
    view standby and handover, reopen with the saved object, Copy link resolved
    by the clipboard, Open in this browser landing on the exact URL.
  - Open: headed Chromium and Firefox runs (Firefox not loaded); busy-handover
    refusal and clipboard denial in a browser; capture while a view stays open
    (intake still happens at page open); simultaneous co-viewing rather than
    handover; smolweb open awaits B3's reader; the object-details drawer is
    clipped by the controls strip at 720 px, worse in a panel. The web lock moved
    netrender to `b14e8452b` for its WebGL `FramePlan` import fix.

- 2026-11-04, B1 live intake (Graphshell port; not qualified):
  - Admitted live visits wake the open writer view (`capture.available`). It
    pulls one numbered batch at a time through the existing capture
    transaction and acknowledges only a committed batch. A failed or
    malformed batch is answered with its error and stays queued. A batch
    holds the graph like any save, so edits and handover wait for it.
  - Checked: the extension Node smokes, and an unpacked load in headless Chrome
    for Testing 1234 with `history` granted in the test build:
    - With the view left open, a→b→c browsing in another tab appeared within
      about 0.5 s per visit.
    - Revisiting a gave one new visit and one absorbed duplicate.
    - A reload reopened all three objects.
    - A malformed batch returned its error unacknowledged.
  - Open: the consent prompt and live capture in headed Chromium and Firefox;
    a transaction failure in a real store; a hidden writer tab takes batches
    only when shown, because the frame loop pauses; each batch reloads the
    capture's access records, a cost that grows with history.

- 2026-11-05, B1 headed runs (Graphshell port; not qualified):
  - Chromium: Chrome for Testing 1234, headed, with the unpacked build. The
    run used the Chromium test switch that auto-accepts the permission prompt.
  - Firefox: Firefox 159.0.1, headed, with the build installed as a temporary
    add-on through WebDriver BiDi. Optional-permission prompts were
    auto-granted by pref, and the event page was set to suspend after 3 s.
  - Both browsers passed the same steps:
    - an empty first open;
    - a real click on **Enable capture**;
    - a→b→c in another tab appearing in the open view, in Firefox across a
      suspended event page;
    - after a browser restart, the same graph reopened and kept capturing;
    - a saved excluded origin stayed out of the queue and the graph;
    - the side panel or sidebar opened while the tab kept the one writer
      (Chromium showed it on standby);
    - **Stop capture** removed `history` and admitted nothing more.
  - Fixes from the runs:
    - In Firefox, the workspace never finished opening on a new profile. The
      mount waited on `navigator.storage.persist()`, which Firefox holds until
      a person answers its prompt. That wait is now bounded, and the extension
      declares `unlimitedStorage`.
    - In Firefox, a page message that reaches the event page while it
      suspends is refused. The page now retries that error.
  - Open:
    - Firefox needed test-only plumbing: BiDi cannot open `moz-extension:`
      pages, so the test copy opens the workspace on install; scripts in the
      page need system access; and a temporary add-on keeps its storage across
      a restart only through the keep-on-uninstall prefs. A signed install
      and the real prompts in both browsers remain unrun.
    - Private windows were not exercised.
    - Chromium reports `persisted()` false despite `unlimitedStorage`, so the
      storage line may understate how durable the store is.
    - An exclusion saved after a visit is already queued does not remove it:
      exclusions apply only to visits queued later.
    - Captured nodes land overlapping until the layout settles.

- 2026-11-05, P0 co-viewing (Graphshell port and pandect; not qualified):
  - A second view of the installed profile now follows the writer rather than
    standing by.
  - `GraphSession::observe` makes a handle that refuses every edit before it
    runs (`SessionError::Observing`) and is never stored.
  - `MereHost::observe` opens the latest session that way, without advancing
    the epoch or migrating. Its `persist` stores nothing and refuses
    anything pending; its candidate commits and staging are refused.
  - The follower hands no store to documents, panes or retained content, and
    takes no capture.
  - The writer posts `committed` when a save finishes; followers reread the
    store then, and when shown.
  - **Edit here** takes the lock and remounts that view as the writer. The
    old writer reloads into a follower. A closed writer's lock is taken by a
    follower within about 2 s.
  - Checked:
    - pandect and graphshell lib tests (299 and 322 pass), including an
      observer that sees the writer's commits, refuses an edit before it
      lands, and leaves the stored bytes unchanged.
    - Headed Chromium and Firefox with two views of one profile:
      - captures made by the writer appear in the follower, at once if it is
        shown, otherwise when it is shown;
      - **Edit here** reverses the roles, and capture continues in the new
        writer;
      - closing the writer promotes the follower;
      - a new view joins as a follower;
      - reloads agree;
      - dragging and wheeling the follower's canvas raised no refusal.
    - The `history` grant was made in the test copies for these runs.
  - Open:
    - Follower documents, panes and retained content are unavailable rather
      than read-only. Muniment's `IndexedDbBackend` has no read-only handle
      to give them; one in eidetic would let the panes read and refuse saves.
    - Each refresh reopens the whole session.
- 2026-11-05, P0 follower UI (Graphshell port; not qualified):
  - A follower offers nothing that would store a change. It drops session
    undo and redo, **Add an object**, link and assertion hiding, and
    assertion withdrawal.
  - Its details show address, title and tags as text, with **Copy link** and
    **Open in this browser**.
  - Its command menu says "Viewing only" and lists storing commands disabled
    with that reason: domain-truth commands other than opening details, plus
    saving projections or scenes and opening a codicil. It records no menu
    choices.
  - The same refusal guards each storing path behind those controls.
  - The follower bar moved to the bottom of the page; at the top it covered
    the document tools strip, including **Open details**.
  - Checked: the Wasm build, and headed Chromium with a writer and a
    follower, through the accessibility tree and page screenshots:
    - the writer kept every control;
    - the follower lacked them;
    - the follower's details were read-only;
    - its menu showed **New node**, undo, redo and **Save scene** disabled.
  - In a follower, the projection editor arranges and compares drafts but
    offers no save, undo-save or redo-save, and says "Viewing only". The
    coupling editor does not open.
  - The bar is centred with insets, so the 360 px side panel gives it its
    whole width.
  - Also checked:
    - the same follower run in headed Firefox over BiDi, with the same
      results;
    - the Chrome side panel as a follower of a writing tab: it shows the
      graph, has no edit controls, catches up on a new visit, and **Edit
      here** makes it the writer while the tab follows.
- 2026-11-05, P0 writer reload (Graphshell extension page; not qualified):
  - A writer announces `reloading` on the views channel at `pagehide`,
    unless it is handing over. Followers then leave a vacant lock alone for
    3 s, so a reloaded page keeps the role.
  - A closing writer looks the same, so takeover after a close comes about
    3 s later.
  - Checked: `smoke-writer-handover.mjs` covers reload, close and **Edit
    here**. It fails without the change.
  - Open: no real browser reload was run; the smoke fakes Web Locks and the
    channel.
- 2026-11-05, P0 followers queue edits (Graphshell port; not qualified):
  - Decision (Mark, 2026-11-05): a follower holds a read-only store and hands
    its edits to the writer, which admits them. The writer lock stays in
    Graphshell; muniment gains no helper.
  - A follower now opens its store through `IndexedDbBackend::read_only()`
    (Eidetic `1da8d5a`). Documents, panes and retained content get that
    handle, so they read; a save through it is refused by the store and shown
    by the pane, never dropped. `forme_source` and `retained_store` hand on
    only a handle that reports itself read-only. This closes the earlier open
    item above.
  - Queued from a follower: **Add an object** by address, and **Send changes**
    for a title and tags. Everything else stays "Viewing only": choosing a
    file, the command menu's storing commands, link and assertion hides and
    withdrawal, item role, relations and facets, projections, couplings,
    scenes and session undo or redo.
  - `graphshell::follower_edit` holds the request, the reply and the writer's
    ledger. A request is `{id, view, base, edit}`; `base` is the session id
    and projection epoch the follower last read, and an edit of an object also
    carries the title and tags it read. The writer refuses, with a reason, a
    request whose session or epoch has moved on (a new session, or any writer
    reopening), one whose object has since changed, one for a missing object,
    and one from a view that is itself following. It admits through
    `create_address` with `persist_intake`, and through `save_metadata`: the
    functions its own forms call, stored before the answer.
  - Transport is on the existing views channel: `edit`, `edit-received`,
    `edit-reply` and `writer-ready`. `follower-queue.js` sends a request once,
    once to each writer that announces itself afterwards, and once more if
    nothing acknowledged it. The page and the Rust app exchange the messages
    as DOM events. The follower shows the edit as sent, then admitted or
    refused with the reason, and reads again after a refusal and after the
    writer's `committed`.
  - Dedupe: the writer answers an id once from its ledger of the last 256 and
    replays that answer for a repeat. The page keeps an edit it has handed to
    the app and does not hand it over twice. A writer that reloaded has no
    ledger, and a repeat is still safe: an address already held is returned,
    and a title and tags already equal to the request's are admitted as
    already applied.
  - A writer with an edit in hand answers a handover request with `busy`, as
    it does for a save. A writer that closes mid-request answers nothing; the
    follower that takes the lock announces itself when ready. Each sender,
    including that view itself, resends its waiting edits once (D2).
    A follower closed before the answer loses
    only the answer.
  - Checked:
    - graphshell lib tests (330, eight new): a writer admits a follower's new
      object and title and tags; a stale epoch, a changed object and a missing
      object are refused with the stored bytes unchanged; a repeated id is
      admitted once, also when it carries other content; a follower admits
      nothing; a write-refusing store handle cannot open as the writer or
      store, and its bytes do not move; the wire shapes refuse unknown fields.
      pandect lib tests (299) pass.
    - `smoke-writer-handover.mjs`, extended: queue, answer, duplicates while
      stored and after, a silent writer (one resend, then a refusal),
      a writer that dies mid-request with the other follower taking over and
      answering once, and no handover while an edit is held.
    - The Wasm build, and headed Chromium (the Browser pane, three tabs of one
      origin, with the extension runtime stubbed by a test page, a real Web Lock
      and `BroadcastChannel`): a follower's address went to the writer, was
      stored there, and appeared in the follower with an `admitted` answer; the
      follower opened the workbench pane on the read-only store without error
      and the IndexedDB contents were unchanged.
    - Closing the writer with an edit waiting: the submitting follower took the
      lock, and its edit was lost (see Open).
  - Open:
    - A follower that takes the writer with its own edit unanswered drops it,
      with only a console warning: the new writer's epoch makes it stale.
      Resending to a different follower after a writer closes was run only in
      the smoke, not in a browser.
    - The command menu's **New node** stays view-only though **Add an object**
      is queued.
- 2026-11-05, P0 hidden writer:
  - The 0.9 family repin brings in the read-only IndexedDB handle. Refresh the
    standalone web lock to resolve the same p2mere cohort.
  - Queue delivery and storage completion wake the application through the
    Cambium browser host, even if the document receives no animation frames.
    The normal save path still owns the store and the writer lock stays with
    the same Graphshell view. Replies follow storage completion; an unanswered
    request still does not tell the follower whether the write committed.
  - Adding an object, updating its title and tags, refusing a stale edit,
    and reopening the accepted metadata in a fresh process passed in the
    installed Chrome and Firefox extensions. Both also refused **Edit here**
    during a pending IndexedDB save, transferred the sole writer lock after
    the commit, and reopened the saved object in a fresh process. See the
    application experience receipts.

- 2026-11-06, B1/P5 keep page text (Graphshell extension; Chrome, not
  qualified for Firefox):
  - An optional **Page text** control, off by default and separate from live
    remembering. Enabling requests optional `scripting` and `<all_urls>`
    access; refusal leaves it off, removal later turns it off and drops queued
    text. On a tab finishing load, the worker injects an extractor with
    `scripting.executeScript` (visible `main`/`article`/body text; no content
    scripts, no fetches), bounds it in UTF-8 bytes (32/128/256 KiB), skips
    private windows, unaccepted schemes and the history panel's excluded
    origins, and queues it beside the visits. The writer view hands a delivery
    to the app, which records each page with `eidetic::PageTextStore` (version
    is the BLAKE3 of the text; `kept_text.rs`) and only then acknowledges it.
    Store failures stay queued and show in the panel with kept, unchanged,
    waiting, failed, omitted, cut and skipped counts and browser storage state.
    Forgetting an address forgets its kept text.
  - Checked: graphshell lib tests (325 with `web,goal-surface`, seven new:
    record layout, idempotence per version, size and policy bounds, full-store
    error and retry, forget, and a goal that only the kept body matches citing
    its passage); `smoke-keep-text.mjs` (queue, drain, ack, failure, bounds,
    permission removal, extractor) and the existing smokes; the Wasm build; a
    headed Chrome 156 run with a local server and a cold reopen, receipt
    `ports/graphshell/docs/receipts/keep_content_20261106/` *(historical citation)* <!-- doc-audit: historical-path -->.
  - Open: the native access prompt was not driven (the run pre-granted it in the
    manifest); Firefox; real data; the drain waits for a visible writer tab.
- 2026-11-07, P0 follower panes (Graphshell port):
  - A follower's document pane reads through `block_pane::ReadOnly` storage.
    It offers no save, undo, redo, inserts, guest commands, apply, rhyme
    pattern field or block command search. It shows the source as text under
    a visible "Document source" label (an `aria-label` hid the text from
    readers), and reads the document again after each follower refresh
    (`PaneHost::refreshes`).
  - Workbench and presentation-rule controls hide their saves for a
    read-only store. The rules reload on refresh; the workbench arrangement
    does not.
  - The writer reports document, workbench and rules saves as busy, so
    followers refresh after them and handover waits for them.
  - Checked: graphshell (330) and mere-view (38) lib tests, the Wasm build,
    and headed Chrome and Firefox on main after Rootstock `220d67b6f` (the
    Graph controls panic): the follower's pane is read-only and shows each of
    the writer's two saves; its rules pane shows no rule or saved-change
    controls.
  - Open: the workbench arrangement does not reload on refresh; an open
    follower workbench has not been seen headed.

Run evidence from implementation belongs in
`archive_docs/receipts/2026-11-04_application_experience_plan_receipts.md`, created
when the first run is recorded, with workspace artifacts under `Code/output`.
Supplier changes qualify before their receiving pins; only scoped lock updates
are made. Cargo builds/checks/tests use the workspace build-storage launcher
and a stable lane. No broad dependency refresh or transport rewrite is implied.
