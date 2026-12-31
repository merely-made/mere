# The stack's doctrine

What the stack holds and why, by area: short statements, each citing the cases
it rests on. This is the layer read during work; the cases are each plan's
Decisions section here and, for statements that came from the games wing,
isocosm's design record, cited as `isocosm:<n>`. Rules for keeping it:
`DOC_POLICY.md`, core §11. Not to be confused with the [data-oriented doctrine
brief](2026-07-02_data_oriented_doctrine_brief.md), which names a
representational discipline.

**Status, 2026-10-22:** begun with five statements moved from isocosm's
doctrine, the parts of its Stack area that bind any product on the stack
(isocosm's decision-links plan, L6d). This repository's own rulings, kept in
its plans, join in a later pass; the first, Stack 6, joined on 2026-10-25.
Within the budget in `doctrine_budget.toml`.

**Status, 2026-11-07:** the Stack area's budget rose to eight for Stack 9, two roots
by nature (engine-split D22).

**Status, 2026-10-28:** a second area, Surfaces, with four statements from
the [GUI catalog record](mere_docs/design/2026-10-26_gui_catalog_design.md)'s
rulings of 2026-10-26, placed here by Mark on 2026-10-28; the record keeps
the inventory. Its rulings have no typed keys, since the record is not a plan,
so each statement's note names them.

## The stack

### Stack 1. Build on the stack we have

A product builds on the stack it has. A crate it doesn't need or want is not
invited in, and a stale dependency of marginal benefit leaves rather than
being fetched to keep a build whole. A product's own crates are made when the
abstraction earns one, and a component is a module in its parent crate, not a
crate of its own. A crate reserved as a capability's home receives that
capability, which moves there when it is found elsewhere. A seam is reserved
for a consumer that can be named today, never for a speculative one. Code
leaves a port for the stack once a second host is planned, in a dated plan of
the host's own repository with a done-condition, not once one shows up. The
move is done when the code has moved and its first host builds on it; the
second host's adoption is that host's receipt. Try use, configure, compose and
extend before implementing the gap; a new dependency still earns its cost.

Links: draws on isocosm:600, isocosm:organs.5, house-style D1, house-style D2, house-style D12, house-style D14 · summary Build on the stack we have; try use, configure, compose and extend before implementing the gap; dependencies earn their cost, components are modules, and extraction serves planned hosts.

*Refined 2026-11-02 (house-style D14): "Add that reuse order
(Recommended)". D1, D2 and D12 continue to apply.*

### Stack 2. The stack supplies identity and trust

Protected identity and admitted connections come from the stack; a product
maps an authenticated peer to its own participant. A product never
manufactures keys, grants or trust roots to fill a missing stack
configuration.

Links: draws on isocosm:962 · summary Identity and admitted connections come from the stack; a product maps peers to its participants and never manufactures keys or trust roots.

*Moved 2026-10-22 from isocosm's doctrine, its Stack 2, worded for any product
("Reword to 'a product'").*

### Stack 3. Seams and formats

The fourth architectural commitment is component-oriented software composition
through WebAssembly, WIT and WASI. Independently replaceable services require
WIT, including native and resident ones. Prefer it for jointly shipped services
across repos if it enables a named second assembly at unchanged direct cost and
semantics. Trusted internals can call Rust directly. Keep boundaries even at
some cost. Prefer open formats, including cheap useful drafts and community
reports labeled by status; invent only where none fits. Renderers swap behind
a scene contract. Producers offer surfaces, widgets, datagraphs and dialable
endpoints. A host (Graphshell the reference) owns a graph and loads producers
at runtime; a runner carries either without a graph; a frame fixes producers
at build. Producer graph cores are contract tier: hosts consume producers,
never the reverse, in lockstep until published. Name supplier, grant and
lifetime owner per capability. Extend with data (packs own recognition: open
predicates and classes over observed axes compiled as enums carrying the rest;
unknowns follow pack fallbacks to the axis default; predicate enums are owed
to a core pack), scripts (authored rules and packs lowered by digest), components
(self-contained portable first-party features and outside code on minimal WIT
worlds) and native crates (hardware, shared-memory, beside-truth or JIT-less cores).

Links: draws on isocosm:27, isocosm:77, isocosm:78, isocosm:1000, distillery:distillery-extraction D8, distillery:distillery-extraction D9, distillery:distillery-extraction D15, house-style D15, linked-data-platform-lessons D2, linked-data-platform-lessons D4, linked-data-platform-lessons D6, linked-data-platform-lessons D7, linked-data-platform-lessons D31, linked-data-platform-lessons D32, engine-split D1, code-hallmarks D2, graphshell:stack-components D1, graphshell:stack-components D2, graphshell:stack-components D9, graphshell:stack-components D28, graphshell:stack-components D29 · replaces stack.5 · summary Compose through WebAssembly, WIT and WASI. Replaceable services have WIT contracts even when native. Run self-contained portable first-party features and outside code as components on minimal worlds; keep hardware, shared-memory, beside-truth and JIT-less fallback paths native.

*Refined 2026-12-31 (graphshell:stack-components D28, D29). Mark: “I am into 2
but curious if and where that breaks. If so, then 1.” “I'm okay with jitless
native builds linking the wit provider.” “(Recommended) Keep portable component
worlds minimal (such as Floor::Pure) so the exact same .wasm instantiates in
every app, and express medium-specific powers (like live audio/MIDI playback)
through separate typed operations or saved roles.”*

### Stack 4. Platforms and the web

Desktop is first-class; the web is a supported tier with a stated floor. Two
bindings take each platform's best capabilities where that costs nothing on
mobile or the web. Gamepads and keymapping are stack capabilities, genet's and
the standards', not one product's. Web modules run their wasm constructors
once, through cambium-genet-web-host's helper, and take the newest
wasm-bindgen as one exact pin; runners build with the repo's pinned toolchain.

Links: draws on isocosm:21, isocosm:29, isocosm:77, isocosm:532, isocosm:536, isocosm:537, isocosm:556, isocosm:567 · summary Desktop first-class, the web a floored tier; best capabilities where free; gamepads are the stack's; web modules share one helper and pin.

*Moved 2026-10-22 from isocosm's doctrine, its Stack 11, worded for any
product ("Reword to 'a product'"). Cases 532 to 567 are this repository's
burn-migration rulings as the wing recorded them; the burn plan here records
them first.*

### Stack 6. Storage follows the death condition

Data is classified by what makes it dead: a boundary (scratch, task, frame,
device epoch), an event (one entity removed from a living world) or lost
reachability. Storage and ownership follow that and the access pattern, not
allegiance to an allocator. Identity is stable; representations are
projections with their own lifetimes. Data crossing into a longer-lived domain
is copied, promoted or re-acquired through that domain's handle, never
borrowed across, and persisted state keys by durable identity, never by a
reusable slot. Each mutable state has one owner; consumers borrow within
its lifetime or carry their own handle or copy. The domains, death kinds and
crossing rule are argued in the
[data-oriented doctrine brief](2026-07-02_data_oriented_doctrine_brief.md) §7.
Prefer Git for projects revised together and native history for collections
whose members change independently. A project selects versions without
owning the collection. Each named project declares its scope in a checkout.
Git owns commits; Mere carries the project reference and private drafts of
all authored changes in scope, across editors, against a named base.
Exclude generated and machine-private files. Recovery is explicit.

Links: draws on graphshell:node-body-face-model D1, house-style D15, domain-adoption D9, domain-adoption D10, domain-adoption D11, domain-adoption D12 · summary Storage follows lifetime and ownership; Git owns project commits, Mere carries scoped drafts across editors and native collection history.

*Refined 2026-12-20 (domain adoption D11–D12). Mark: “One repo can hold
several projects.” “All authored changes in the bound project (Recommended).”*

### Stack 7. Source size

No tracked source file in an owned repository exceeds 600 physical lines,
comments and blanks included, without a technical reason listed beside it.
Tests, scripts and shaders count; generated files and imported upstream
sources are excluded by declared path, never by size. An oversize file splits
along responsibilities the code already has, not into arbitrary fragments,
and the split widens no visibility. Docs are outside the ceiling and are
deduplicated instead. Workspaces and their member crates inherit one shared
contract, visibility, safety and zero-stub lint set, and pack, config and
datasheet directories hold authored TOML with provenance rather than
hand-edited JSON. Shared house checks enforce these locally at commit and
across the full tree, with reasoned exceptions that fail when stale and leave
through named cleanup slices; the lint-inheritance and format hooks are owed
to the code-hallmarks plan.

Links: draws on isocosm:592, isocosm:1160, house-style D6, house-style D10, house-style D11, house-style D13, code-hallmarks D2, code-hallmarks D3 · summary Source files stay under 600 lines, splits widen zero visibility, workspaces and members inherit one shared lint and authored-format baseline, and local house checks enforce them with stale-failing exceptions.

*Refined 2026-12-08 (code-hallmarks D2, code-hallmarks D3): "1, but we can
raise the stack budget to 9 if needed in the future."; "(Recommended) D6 +
unreachable_pub, unsafe_op_in_unsafe_fn, dbg_macro, todo, unimplemented (warn
first, deny per repo once clean), house inheritance check, and per-crate
clippy.toml ambient-OS bans on sans-IO cores". House-style D11 and D13
continue to apply.*

### Stack 8. Bound work and distinguish its outcomes

Background work names its owner, admission bound, cancellation path and
completion condition. Queues, concurrency, retained bytes, frame pacing and
retries have explicit units-last limits supplied through configuration; a
deadline bounds waiting where the operation can stall. The owner joins
completion before retiring the resources the work can touch. Callers can
distinguish refusal, failure, cancellation and success, with enough context to
decide what to do next. Fallback and retry are explicit policy; they preserve
the cause and cannot turn missing authority or structurally invalid input into
accepted work. Boundary tests exercise all four outcomes, and invariant,
custody and budget gates carry deliberate-violation controls proving broken
states fail (seam matrices and wing budget records owed to code-hallmarks).

Links: draws on house-style D5, house-style D15, stack.6, code-hallmarks D2 · summary Work has an owner, units-last configurable limits, cancellation and joined completion; seam tests exercise refusal, failure, cancellation and success, and invariant gates carry deliberate-violation controls.

*Refined 2026-12-08 (code-hallmarks D2): "1, but we can raise the stack budget
to 9 if needed in the future." Folds four-outcome seam tests, units-last limits
and deliberate-violation controls into Stack 8; house-style D15 continues to
apply.*

### Stack 9. Two roots, by nature

A leaf goes to the root of its nature. The data root holds how a fact is
stored, sealed, witnessed and framed: the causal log and its domain interface,
container graph, store backends, pack header, state witness and record frame. The
presentation root holds how a thing is shown and acted on across a process
boundary: the projection contract, scene types and clocks, command
vocabulary and colour arithmetic. Custody and identity stand beside them.
Each owner publishes independently versioned, language-neutral WIT bundles
from its source for Cargo and other tools to use even offline. Graphshell
owns presentation and hosting interfaces, shared tooling and composition.
A package follows its subject; WIT is not a third root. Neither root names
anything above it. The engine, reading and spatial suppliers, hosts and
applications stand on both. Place a shared library that is neither contract
nor store by asking which root its consumers all sit beside; one that both
sides of the same nature link is a commons of that root, recorded there.
Folding presentation into data would save a repository and lose the
separation. Eidetic holds the data root, Graphshell the presentation root;
their repositories may change. See [domain contract C5](mere_docs/technical_architecture/2026-11-06_domain_contract.md).

Links: draws on engine-split D12, engine-split D19, engine-split D22, linked-data-platform-lessons D10, cycle-breaks D9, graphshell:stack-components D3, graphshell:stack-components D12 · summary The two roots are data and presentation. Owners publish versioned WIT bundles usable offline across languages. Graphshell owns presentation and hosting interfaces, tooling and composition. Neither root names anything above it.

*Refined 2026-12-29 (graphshell:stack-components D12). Mark: “1 on all four.”
Selected: “Publish language-neutral versioned WIT bundles from the owner's
source. Let Cargo and other tools consume the same bundles, including offline.”*

## Surfaces

### Surfaces 1. A frame hosts one presentation

A frame, a leaf of a window's frame tree, hosts one presentation: a reader's
document, or a surface producer, which is what an embedded application is. A
tile is a frame presenting a node's resource; a pane is a frame presenting an
answer to one question about the graph or the system. The two differ by what
is presented, not by whether an application is embedded: a surface producer
can be what either presents. A product does not add a pane for an application
it can present, and a node whose address names a correspondent opens the
conversation that answers for it rather than a tile.

Links: summary A frame hosts one presentation, a reader's document or a surface producer; a tile presents a resource, a pane answers a question; an embedded application is a presentation, not a pane.

*Latest outcome, 2026-10-28, applies: ruling 9 of the GUI catalog record (§10),
no Steward pane; the live-jobs monitor is distillery's embeddable half, a
presentation, and armillary's host actors show on the node and in apparatus.
Added the same day, outcome new, from the record's §8 (Mark, 2026-10-26,
refining its rulings 1 and 3) and its ruling 7; rulings 1, 3 and 7 apply too.*

### Surfaces 2. A catalogued surface is an emitting one

A surface in a product's catalog is one with an open and dismiss seam, an
emission site that diagnostics and the accessibility tree can hear. An
intended surface is recorded in the design record that intends it, not
declared in code before it is built, and nothing stored references it. The
state a surface's shell keeps, open, side, width, focus, context binding, has
one owner, and the surface renders what that owner holds.

Links: summary A catalogued surface has an open and dismiss seam; an intended one stays in its record until built; shell state has one owner, and the surface renders it.

*Added 2026-10-28, outcome new, from the GUI catalog record's ruling 2 (Mark,
2026-10-26). Rulings 4 and 5 apply under it: cards are kinds of content the
focus-card slot summons, and the dock contract is Cambium's shell's.*

### Surfaces 3. A bundle declares its contributions

What a pack or mod adds to a product's GUI is a presentation (a reader or a
surface producer, which a node's resource opens into), a pane adapter (a feed
into an existing pane), a pane (a new question), a servitor (a participant
under a grant), or a command (an invocable operation). One bundle may
contribute several. The loader treats a Lua command pack as a mod.
A manifest declares contributions in a typed list beside its dependency
names. Activation must refuse undeclared registrations. Graphshell C7
tracks the remaining enforcement gaps. A presentation's declaration is
one type, owned by the reader layer and carried by the manifest: what it
presents, how it reaches the screen, what it accepts back, and which
operations it exposes. Trust stays with the manifest's capabilities and the
pack's requested scopes; leaves and clips stay graph facts that the
operations act on.

Links: draws on stack.3, graphshell:command-packs D1 · summary Packs and mods declare contributions including commands beside dependency names; verify each at activation.

*Refined 2026-12-21 from Graphshell command-packs D1 (2026-11-24):
“In the existing mod.toml (Recommended)”. Commands joined the four
contribution kinds of the GUI catalog record §8–9.*

### Surfaces 4. A surface names its five authorities

A surface is a projection of a node set under a scope, a ring, a keeping
level and a build profile: the node decides what is shown, the scope which
part and from where, the ring who may see or act, the keeping level whether
it is in focus, kept or ambient, and the profile whether the engine behind it
is linked. A surface is catalog-complete when each of the five has a line for
it, including its refusal, and a catalog says which profile it was read
under.

Links: draws on stack.2 · summary A surface projects a node set under scope, ring, keeping level and build profile; it is catalogued when each authority has a line for it, refusal included.

*Added 2026-10-28, outcome new. The GUI catalog record's §5 read the five
authorities from the stack on 2026-10-26 and left their home unruled; Mark
ruled on 2026-10-28 that the rules live here and the inventory stays in a
document.*

### Surfaces 5. A document checkpoint reopens the source and its context together

Every editable document in a tile can be checkpointed. Open observes;
first accepted edit or explicit Keep establishes identity. Follow proven
moves, confirm uncertain ones. Save As creates a descendant. Save normally
secures the write and capture inputs, then finishes retention asynchronously.
At retention quota preserve the guarded native save and report missing history.
Manual Keep does not save. Each claimant controls its own retention. Replicate
releases. Thin automatic history by domain, protecting manual and newest
versions. Keep the source, any distinct draft base and immediate context
including passages and neighbor identities. Profiles and overrides select
evidence; incidental inference and attention stay local. Restore owned facets
with source and reconcile links separately. Paired review converges on equal
decisions and exposes disagreement. Preserve attribution and authorized
history through rotation. Canonical CBOR must preserve faithful RDF export,
reimport and graph behavior. Native files carry guarded intent; the host
controls execution. Knot is the application; retire .knot outright.

Links: draws on document-checkpoints D1, document-checkpoints D2, document-checkpoints D3, document-checkpoints D4, document-checkpoints D5, document-checkpoints D6, document-checkpoints D7, document-checkpoints D8, document-checkpoints D9, document-checkpoints D10, document-checkpoints D11, document-checkpoints D12, document-checkpoints D13, document-checkpoints D14, document-checkpoints D15, document-checkpoints D16, document-checkpoints D17, document-checkpoints D18, document-checkpoints D19, document-checkpoints D20, document-checkpoints D21, document-checkpoints D22, stack.3 · summary Reopen native documents with historical context and preserve RDF meaning through storage and exchange.

*Refined 2026-12-13, document checkpoints D17–D22. Mark: “agreed. i'll take the recommendations”*
