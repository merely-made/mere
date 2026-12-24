# Upstream Candidates Ledger

**Date**: 2026-10-03
**Status (2026-12-04)**: open; twenty-four items, none raised. Kept by ruling 46 of
the device pairing plan: noted for a later review, raised only after a
release passes them by. Item 9 (argon2) comes from the vault lock plan's
ruling 33; item 12 (parry) from the Conatus engine plan's ruling C4; items
17 to 24 from Murm's murm_under_p2mere plan (23 and 24 by Mark's ruling of
2026-12-04). Items 20 to 22 are watch only.
**Scope**: defects and rough edges found in the stack's fastest-moving
dependencies (iroh and iroh-gossip, p2panda, and Burn's CubeCL) that the
upstream projects may want to hear about, with what we carry meanwhile.
Item 9 extends it to a security dependency, argon2 (vault lock ruling 33).
Item 12 extends it to parry, rapier's geometry library, by the Conatus
engine plan's ruling C4 (2026-10-09).

**Related**:

- [device pairing by key plan](../../archive_docs/2026-10-28/2026-10-02_device_pairing_by_key_plan.md):
  ruling 46, and the measurements behind items 1 to 6 (its §6).
- [Burn 0.22 migration plan](../../archive_docs/2026-10-28/2026-08-09_burn_0_22_migration_plan.md):
  item 7 (its §13.3).
- [vault lock plan](../../archive_docs/2026-10-28/2026-10-05_vault_lock_plan.md):
  item 9 (its ruling 33).
- [Conatus engine plan](../../archive_docs/2026-10-28/2026-08-22_conatus_engine_plan.md):
  item 12 (§1, the BodyWorld queries' assessment and ruling C4).
- Murm's under-p2mere plan (`murm/design_docs/2026-12-01_murm_under_p2mere_plan.md`):
  items 17 to 22, and the move behind the 2026-12-04 updates to items 6, 10
  and 11 (its D2, D12, D18 to D26 and Findings).

---

## 1. The rule (ruling 46)

Asked whether iroh should hear about the `remote_info` finding, Mark said:
**"Hmm. Burn, p2panda, and iroh are key dependencies developing hard. They
may appreciate a heads up in the form of an issue. But they likely get a
lot, and I would hate to be part of overwhelming them. That’s a big problem
for open source developers today: tons and tons of good faith issues and prs
that strike like a cholesterol glut in a project’s heart. So that’s part of
my reluctance. Plus every issue is so dry and technical… i would just not
write them like that unless I knew they were using LLMs to analyze the issue
anyway (like prns). Keep note of these issues for a review later. If a
(pre)release of any of the three goes by without the issue being addressed,
it is then worth bringing up in a chill way that does not demand full mental
bandwidth from stressed developers (i.e. describing the issue and why it
matters in plain english, with a few key technical points as necessary)."**

So, for each item:

- It stays here until a release or prerelease of its project ships without
  addressing it. Only then does it go to Mark, as a short plain-English note:
  what happens, why it matters to someone using the library, and a few
  technical points. Nothing is posted without Mark reading it and saying so.
- Each item records the release it was last checked against. When a release
  of iroh, iroh-gossip, p2panda or CubeCL lands in a repin, its items are
  checked again and the row updated.
- An item that turns out to be by design, or already reported, is closed
  with that finding, not deleted.

## 2. Items

### 1. iroh: a closed connection's paths stay "Active"

- **What happens:** after the last connection to a peer closes, `remote_info`
  keeps reporting that peer's paths as `Active` ("in active use") until the
  peer's remote actor idles out, 60 s after its last queued message
  (`ACTOR_MAX_IDLE_TIMEOUT`, `socket/remote_map/remote_state.rs:74`). Every
  `remote_info` call queues a message and so restarts that minute; under
  load the actor runs late and the gap stretches. Measured: a killed peer
  read active for 71 to 90 s on a quiet machine and 100 to 312 s under build
  load, the same on 1.2.0 and 1.3.0.
- **Why it matters:** "is this peer reachable now" is the obvious use of
  `remote_info`, and polling it keeps the stale answer alive.
- **Likely fix (reading):** mark a connection's paths inactive in
  `handle_connection_close` (`remote_state.rs:475-491`), which removes the
  connection without touching path status.
- **What we carry:** pairing ruling 31 (gossip decides for overlay peers);
  ruling 47's connection-event liveness for the rest.
- **Last checked:** iroh 1.3.0.

### 2. iroh: the abandon check reads only the closing connection

- **What happens:** `NoqPathEvent::Abandoned` marks an address abandoned when
  the *closing* connection's paths no longer reach it, although its comment
  says "once no connections have any path". During simultaneous dials every
  address of a peer that is still delivering can read inactive for 45 s or
  more (`remote_state.rs:600-618` in 1.3.0, byte-identical at `:595-613` in
  1.2.0).
- **Why it matters:** two peers dialling each other at once is ordinary; the
  path state then says the link is dead while it carries traffic.
- **What we carry:** pairing rulings 30 and 31.
- **Last checked:** iroh 1.3.0.

### 3. iroh-gossip: a stale pending neighbour request after a restart

- **What happens:** when a peer restarts, the side that stayed up can hold a
  pending `Neighbor` request for it from an earlier exchange, which nothing
  clears while the connection lives. `send_neighbor` sends only when its
  pending insert succeeds (`proto/hyparview.rs:745-753`), so the restarted
  peer's `Join` gets no answer and it never gains a neighbour; the survivor,
  which swaps the connection silently (`net.rs:772-801`), never sees it go.
  Measured in 12 of 12 runs: it follows whichever restart comes second, and
  data from the restarted side then arrives 17 to 113 s late, through sync
  retries.
- **Why it matters:** a device that crashes and restarts can sit half joined
  to the overlay for minutes.
- **What we carry:** pairing ruling 36's overlay-fix lane. *2026-10-04:*
  the ruled fix clears a peer's pending entry in `on_join` when it is
  already an active neighbour (pairing rulings 64, 65), but no fork is made
  while we wait for upstream (ruling 72). A `Neighbor` overtaking a `Join`
  forms the entry too, not only a one-sided join.
- **Upstream already has:** issue #172 (open, 2026-09-29) reports the same
  last step reached by another route, and PR #159 (open, outside
  contributor, conflicting, unreviewed) carries our exact `on_join` change
  inside a 2,435-line rework. A note from us would add our route (a
  killed process on one topic, message order) to #172 or #159.
- **Last checked:** iroh-gossip 0.101.0 (upstream `v0.101.0`, `2ce78afe`);
  upstream `main` `2885dd9f`, unchanged in `hyparview.rs` (2026-10-04).

### 4. iroh-gossip: a `Join` for an unsubscribed topic is dropped

- **What happens:** a `Join` arriving for a topic the receiver has not yet
  subscribed to is dropped without a reply, and nothing retries it
  (`proto/state.rs:247-275`).
- **Why it matters:** only when one side never joins back; in two-way setups
  the later subscriber's own join heals it. Possibly by design; a reading.
- **What we carry:** pairing ruling 38 (the receiver subscribes first in
  one-way tests).
- **Last checked:** iroh-gossip 0.101.0.

### 5. iroh: `close()` can stall past 10 s after simultaneous dials

- **What happens:** the endpoint's `close()` returned in 2 to 15 ms after an
  ordinary link, but stalled past 10 s three times in one suite run, and in
  2 of 10 and 1 of 10 later runs, after both sides had dialled at once. The
  cause is not determined.
- **Why it matters:** shutdown paths that wait on `close()` hang.
- **What we carry:** the transport's simultaneous-dial test logs a stall and
  moves on.
- **Last checked:** iroh 1.2.0 (seen); not yet looked for on 1.3.0.

### 6. p2panda: topic watchers miss a node's new record

- **What happens:** the address book recomputes topic watchers only when
  topics are written (`p2panda-net/src/address_book/actor.rs:131-145`, at
  `0a54ab82`; `:142-150` on upstream `main` today), not when a node's record or transport info is, which is where
  mDNS writes. A paired node tagged before any record existed is never
  joined: first contact by mDNS alone fails.
- **Why it matters:** any app that pairs devices first and lets local
  discovery find them later.
- **What we carry:** the fix (fork commit `d532713f`, pairing rulings 19 to
  21; ruling 21 kept it out of upstream "for now") now ships in Murm's
  `murm-overlay`, the crate that took p2panda-net's address book, gossip,
  discovery and mDNS when p2mere 0.13.0 dropped its net crate
  (murm_under_p2mere D12, D24). `refresh_topics_of` re-evaluates a node's
  topics on every record and transport write
  (`murm/crates/overlay/src/address_book/actor.rs:163`, called at `:227` and
  `:266`); `member_whose_address_arrives_after_subscribe_is_joined`
  (`murm/crates/overlay/src/gossip/tests.rs:852`) is its test. No family
  manifest names `p2mere-net`, `mere-p2panda-net` or the `mark-ik/p2panda`
  fork any more.
- **Last checked:** p2panda upstream `main` `5c49a742` (2026-11-30) and
  v0.8.2 (tag `5c17446b`, the same `p2panda-net`), 2026-12-04. Unchanged:
  watchers are recomputed in `set_topics`
  (`p2panda-net/src/address_book/actor.rs:142-150`), and the
  `InsertNodeInfo` and `InsertTransportInfo` arms (`:196`, `:217`) leave them
  alone. Murm main `9d948a2`.

### 7. CubeCL: `persistence` cannot be turned off without a patch

- **What happens:** `persistence` is on by default through `cubecl-wgpu`'s
  defaults (`cubecl-runtime/persistence` → `cubecl-environment/persistence`
  → `turso`), and no consumer-side switch exists; the Burn plan found four
  ways to turn it off, every one a patch (its §13.3).
- **Why it matters:** it brings a database engine and its transitive crates
  into every graph that uses the wgpu backend.
- **What we carry:** nothing yet; production is on `0.22.0-pre.2`. The pre.4
  migration will carry a manifest-only runtime patch, retired "when upstream
  makes persistence optional without the forcing edge" (§13.13, a reading
  there).
- **Last checked:** Burn 0.22 pre.4 and its CubeCL, per that plan.

### 8. iroh-mdns-address-lookup: per-interface multicast (watch only)

- **What happens:** upstream PR #7 (per-interface multicast sockets) is
  unmerged, last active 2026-07-28; on this laptop both it and our port of
  it fail upstream's `mdns_subscribe` test while stock passes.
- **Why it matters to us:** multi-homed machines (the WSL adapter) can bind
  the wrong interface. This is someone else's open PR, so there is nothing
  of ours to raise; the item records our Windows failure for when the PR
  moves (pairing ruling 26 holds the diagnosis).
- **Last checked:** `iroh-mdns-address-lookup` 0.6.0.

### 9. argon2: working memory freed uncleared

- **What happens:** `Argon2::hash_password_into` allocates the algorithm's
  memory blocks (about 19 MiB at our parameters) and frees them without
  clearing. In 0.5.3 the `Vec<Block>` drops uncleared even with the
  `zeroize` feature (`src/lib.rs:229-232`); in 0.6.0-rc.8 `Blocks`'s `Drop`
  deallocates without zeroizing (`src/block.rs:190-200`). The final blocks
  suffice to recompute the derived key. Read in source, not measured.
- **Why it matters to us:** the vault lock's passphrase unlock derives its
  key through argon2, and a lock should leave no key material behind.
- **What we carry:** vault lock ruling 33. We call argon2's own public
  `hash_password_into_with_memory` with a buffer we zeroize, with argon2's
  `zeroize` feature on. That is a public API, not a patch.
- **Last checked:** argon2 0.5.3 (in the lock) and 0.6.0-rc.8.

### 10. iroh: a bind's builder, secret key included, stays in its future

- **What happens:** `Endpoint::builder(..).secret_key(..).bind()` takes the
  builder by value, so the `SecretKey`'s bytes sit in the bind future's
  state and the caller's task frame. When those are freed the bytes are
  not cleared: 7720 bytes (the tokio task cell, key at offset 808) and
  7736 (tokio's debug-build box of the large future, offset 5736). The
  same holds further in:
  - `iroh::socket::bind` (3464 bytes, offsets 2792 and 3112);
  - `RelayTransport::new` in `Transports::bind` (4520, offset 704);
  - `endpoint::Builder::address_lookup` (240, offset 208);
  - `portmapper::Client::new` (3400, intermittent, freed on a nat_pmp
    error);
  - iroh-gossip's `net::Builder::spawn` (5512, offset 4072).

  `SecretKey` clears itself on drop; only moved copies remain. Measured
  with a test-only tracking allocator.
- **Why it matters to us:** the vault lock (rulings 49 to 51) wants no
  key material left after a lock. These copies are freed, not live, but
  their contents survive until reused.
- **Bind-time copies on worker stacks (2026-12-02, murm_under_p2mere D18).**
  - On iroh 1.5.0, `Endpoint::bind` leaves 43 to 44 copies of the seed in
    the binding worker thread's dead stack, and one on another worker,
    written by tasks iroh spawns during bind. Measured on Windows by
    `murm/crates/transport/tests/bind_stack.rs`.
  - Code that later boxes a message on those threads copies the stale bytes
    into the heap. Murm's overlay residue test saw freed blocks of 280, 376
    and 1,824 bytes holding the seed, which the carrier alone never shows:
    1 in 120 idle runs, then 0 in 1,100; under load, 2 of 8 processes. The
    boxing seen was ractor's, when a gossip handle drops. Item 11's
    untraced 1824-byte block has the same shape.
  - Neither binding on a short-lived thread nor wiping a stretch of stack
    after bind reached zero copies (three runs of 20 binds each); the copy
    on the second worker stays.
- **What we carry:** nothing that clears them. Murm measures against an
  iroh-only baseline (`murm/crates/transport/tests/seed_residue.rs`), and
  `IrohTransportBuilder` has `bind_on_own_thread` and `wipe_after_bind`,
  both off by default (D18; `murm/crates/transport/src/iroh_transport/builder.rs:209`,
  `:217`).
- **Last checked:** iroh 1.3.0, iroh-gossip 0.101.0, portmapper 0.19.3 for
  the freed blocks; iroh 1.5.0 for the stack copies (2026-12-02). iroh 1.6.0
  (2026-12-02) is not yet measured.

### 11. p2panda-net: the signing key moves through actor futures

- **What happens:** p2panda-net's by-value `signing_key(SigningKey)` API
  leaves the key's bytes in futures and actor state that are freed
  uncleared:
  - `iroh_endpoint::Builder::spawn` (2360 bytes, offset 200);
  - `gossip::Builder::spawn` (3680, an `Endpoint` clone's args, offset
    680);
  - ractor start and run futures for the `IrohEndpoint` actor (448, 544,
    736) and for `GossipManager` (648, 744, 2584).

  An actor call that boxes the 392-byte `ToIrohEndpoint` enum copies
  uninitialized bytes from a caller stack that still held key bytes from
  bind (offsets 120 and 280). A 1824-byte block goes with it, untraced.
  Measured.
- **Why it matters to us:** as item 10.
- **What we carry (to 2026-12-04):** mere's transport kept iroh's endpoint
  handle from bind and asked the actor nothing afterwards (vault lock rulings
  52 and 54), so the 392 and 1824 blocks no longer appeared in transport
  runs. The other blocks were p2panda-net's own and remained.
- **What we carry (from 2026-12-04):** p2panda-net is no longer a family
  dependency. p2mere 0.13.0 dropped its net crate, no family manifest names
  `p2mere-net`, and the modules Murm kept live in `murm-overlay`
  (murm_under_p2mere D12, D24). That crate holds no key: address records are
  signed through a closure the carrier builds over its own copy (D2;
  `murm/crates/overlay/src/addrs.rs:467`, `sign_with`), and Murm's
  `IrohTransport` replaces the endpoint actor that took the key. So the
  blocks above no longer reach a family build. They were not re-measured on
  upstream.
- **Where the residue question sits now:** Murm's two halves of the seed
  residue test, the carrier (`murm/crates/transport/tests/seed_residue.rs`)
  and the overlay (`murm/crates/sync/tests/seed_residue.rs`, which fails on
  a block in every overlay run and no baseline run). What the overlay half
  still sees comes from iroh's bind (item 10). The overlay half does not
  mount mDNS, so the mDNS shape below is unmeasured on `murm-overlay`.
- **With mDNS on (2026-10-08, vault lock ruling 60).**
  - Spawning `MdnsDiscovery` (Active, after the endpoint and before gossip,
    as Mere's default host policy does) adds 4 more blocks freed
    uncleared: 472, 568, 784 and 2424. They appear in every run of
    p2panda-net alone.
  - Measured as not iroh's: iroh's `MdnsAddressLookup` 0.6.0, built the
    same way from the public id with no p2panda actor, adds nothing beyond
    iroh alone. The lookup is never handed the key.
  - So the copies come from p2panda-net's `MdnsActor` layer, presumably the
    same ractor boxing of a key-bearing stack as above. That is inferred,
    not traced.
  - mere-transport's `seed_residue.rs` now runs this shape.
- **Last checked:** measured on mere-p2panda-net 0.7.5 and p2panda-core
  0.7.1 (fork tag `mere-p2panda-net-0.7.5`, `1bec457`), ractor 0.16.5.
  Read 2026-12-04 on p2panda upstream `main` `5c49a742` and v0.8.2 (tag
  `5c17446b`): the builder still takes the key by value
  (`p2panda-net/src/iroh_endpoint/builder.rs:42`). Murm main `9d948a2`.

### 12. parry: voxel contacts honour less than half the prediction

- **What happens:** `contact_manifolds` finds candidate voxels from the two
  shapes' bounding boxes, each loosened by half the prediction, over a
  half-open cell range. A shape above a voxel grid is found only when its
  gap is below half the prediction, and at prediction 0 exact touching is
  missed, convex pairs included. Measured over all 25 pairs of sphere, box,
  capsule, cylinder and voxel grid: 28 of 350 edge cases missed at the
  requested prediction, 12 at twice it, none at twice plus 1/1024. Points
  beyond the prediction are also returned (a capsule at prediction 0 gave
  one at +0.3). The single-contact `contact()` and `distance()` return
  `Unsupported` for voxels.
- **Why it matters:** a query asked for contacts within a margin silently
  drops some of them, and whether a boundary case is found turns on f32
  rounding.
- **What we carry:** Conatus's `BodyWorld::contacts` asks parry for twice
  the prediction plus 1/64 and drops points beyond the prediction (ruling
  C4). A unit test (`parry_still_needs_the_compensated_margin`) fails when
  parry changes, prompting a re-measure.
- **Last checked:** parry3d 0.31.1 (through rapier3d 0.36.0).

### 13. personae (dramatis, our own): `Ed25519Keypair::from_seed` takes the seed by value

- **What happens:** `from_seed([u8; 32])` copies the seed onto the caller's
  stack, and the copy is not cleared. A later, unrelated struct copy can pick
  those stale bytes up: the audit's castellan residue harness found 16 seed
  bytes in the uninitialised part of a `None` `Option<String>` inside the
  `Vec<SlotSummary>` that `public_profile_of` builds (audit plan, R4).
- **Why it matters:** the seed outlives its owner in dead stack and can reach
  a long-lived heap block through any bulk copy of a temporary.
- **Proposal:** `from_seed(&[u8; 32])`, so a caller can keep the seed in
  zeroizing storage and never move it. A breaking signature change in
  dramatis, not an upstream issue; it is ledgered here because no dramatis
  ledger exists and Mark reads this one (R4: "B now, A logged against
  dramatis"). Nothing is raised or changed in personae.
- **What we carry:** castellan builds the slot summary field by field into a
  vector sized up front, which stops this copy. It does not prove the stack
  is clean.
- **Last checked:** personae 0.3.0 at dramatis `cf562f4`.

### 14. Burn and CubeCL (carried patches): success claimed without the check

- **What happens:** the full-source audit found eleven places in the copies
  carried under `support/patches/` where a test, gate, benchmark or
  validation reports success it did not check (register
  `Code/testing/mere/support/receipts/authority-success-audit/review_notes.json`, evidence in
  each finding's `verification` receipt):
  - burn-remote Q427: the server-survival test's `finishes_within` swallows
    a failed read or value assertion and still reports completion.
  - cubecl-runtime Q432: roofline helpers admit negative and tiny peaks their
    docs say are refused; Q433: throughput ranking narrows the iteration
    count to `u32` and reports a wrong per-iteration time; Q435: autotune
    calls a refused, never-run candidate the settled winner.
  - cubecl-wgpu Q440: a write-only `flush` returns `Ok` without submitting
    the queued writes.
  - cubek-matmul Q445: benchmark column layouts time a different physical
    layout than correctness checked; Q453: the split-cube correctness gate
    passes NaN output; Q454: the atomic split-cube benchmark accumulates
    across warmups and samples; Q456: broadcast helpers skip silently on a
    wrong numeric baseline.
  - cubek-reduce Q458: axis validation admits `axis == rank`; Q462: zero
    top-k is admitted, then panics.
- **Why it matters:** each makes a green run or an `Ok` stand for a check
  that did not happen; Q453 lets a NaN matmul be timed as proved.
- **What we carry:** the patches as they are. Not yet split between upstream
  source and our own carried edits; that split comes before anything is
  raised. Ruled ledger-only by the ownership repair plan (§5.4); on
  2026-10-20 Mark extended it to all six patch directories: "Ledger all 11
  (Recommended)".
- **Last checked:** audit basis `7c718105`; `support/patches` unchanged
  through main `c25c2d441`.

### 15. CubeCL: `cubecl-runtime` 0.12.0-pre.2 does not compile for wasm

- **What happens:** `crates/cubecl-runtime/src/tune/mod.rs` declares
  `mod sampler` under `#[cfg(not(target_family = "wasm"))]`, while
  `tune/tuner.rs` imports `crate::tune::sampler::measured` unconditionally
  and calls it in the profile pass the wasm build keeps. The crate fails with
  E0432 on `wasm32-unknown-unknown`. Upstream `main` read the same on
  2026-11-20 (`ed9f1fbb8a`, not compiled).
- **Why it matters:** Burn 0.23.0-pre.2 with the wgpu backend cannot be built
  for a browser at all. In Distillery it went unseen for eight days after
  the move to that cohort (`d563e42`, 2026-11-12), because the browser probe
  was still pinned to 0.22.1.
- **What we carry:** the fork `mark-ik/cubecl`, branch `mark-ik/0.12`: tag
  `v0.12.0-pre.2` (`ca011104`) plus one commit (`fbfd084a`) that defines
  `measured` beside its use on wasm, with the same body. A workspace that
  patches `cubecl-runtime` from the fork must take every CubeCL crate in its
  graph from it (15 in Distillery's browser probe), or six siblings resolve
  from two sources and their types disagree. With it the probe passes headed
  (Chrome 157, WebGPU on an RTX 4060 Laptop GPU, 2026-11-21). Detail:
  `distillery/design_docs/implementation_strategy/2026-10-28_distillery_models_plan.md`,
  Findings of 2026-11-20 and 2026-11-21.
- **Last checked:** 2026-11-28. CubeCL 0.12.0-pre.2 (published 2026-11-09)
  is still the newest release. Upstream `main` (`027e0455`) has restructured
  the tune module (`tune/adaptive/`), and `tune/tuner.rs`, the file the fork
  patches, no longer exists there; whether `main` compiles for wasm is
  untested. Recheck by building at the next cohort.

### 16. iroh-blobs and blake2_simd: `constant_time_eq` held at 0.4 beside blake3's 0.6

- **What happens:** blake3 1.8.8 takes `constant_time_eq` 0.6.2. iroh-blobs
  0.103.1 holds 0.4.2, and its `main` (0.105.0) caps the requirement at
  `"<0.6.2"` with the comment "pin to avoid MSRV bump". blake2b_simd and
  blake2s_simd 1.0.5 ask for `0.4.2`, and their master reads the same. The
  last two arrive through multihash-codetable and rust-unixfs. A fresh
  resolve of Graphshell's host carries both versions and fails `cargo deny`
  bans.
- **Why it matters:** two copies of a constant-time compare in one binary,
  and a bans failure on every fresh resolve of a workspace that links blake3
  beside iroh-blobs or the blake2 crates.
- **What we carry:** a `constant_time_eq@0.4.2` skip row in Graphshell
  `host/deny.toml` (`90412d1d`, mod projects D58), a stopgap until patch-only
  forks. Dramatis's own holders moved to 0.6 (`2e1c1a5`): personae and
  castellan directly, and totp-rs through a patch row to its master, which
  took 0.6 in PR #92 (`f1bccbb6`, unreleased after 6.0.0).
- **Last checked:** iroh-blobs 0.104.1 (released 2026-11-04) and `main` at
  0.105.0; blake2_simd 1.0.5 and master; 2026-11-26.

### 17. p2panda-net: a failed topic manager hangs the sync manager

- **What happens:** when a topic manager actor fails, the sync manager's
  supervision handler sends `ToSyncManager::Close` to itself and awaits the
  reply (`p2panda-net/src/sync/actors/manager.rs:546-560`). The actor
  handles one message at a time and is still inside that handler, so the
  `Close` never runs and the manager handles nothing else again. The code
  has been there since the modular net API (`a0e2f55b`, 2026-01-14), through
  v0.8.0 and v0.8.2. Found by reading; no test, ours or upstream's, covers
  it.
- **Why it matters:** the handler's comment says a failed topic manager only
  loses its own topic. Instead sync stops on every topic of that node, with
  one warning in the log.
- **What we carry:** `murm-overlay` drops the topic state directly in the
  handler (`murm/crates/overlay/src/sync/actors/manager.rs:572-586`, since
  `f6628cb`). Untested there too.
- **Last checked:** p2panda upstream `main` `5c49a742` and v0.8.2 (tag
  `5c17446b`, the same `p2panda-net`), 2026-12-04.

### 18. p2panda-net: sync shutdown returns before the topic managers release the store

- **What happens:** `LogSync` has no call that waits for shutdown. Dropping
  its last handle stops the sync manager without waiting
  (`p2panda-net/src/sync/log_sync/api.rs:123-128`). Closing a topic drains
  its topic manager without waiting for it to end
  (`sync/actors/manager.rs:161`), and the manager's `post_stop` waits for
  each topic manager's `CloseAll` reply, not for its end (`:311-315`). Each
  topic manager holds a store handle, so the store can still be held after
  the caller is done with sync.
- **Why it matters:** a single-writer store (redb, in the fork's case) stays
  locked after the caller has let sync go, so reopening it fails. SQLite,
  upstream's default, hides it.
- **What we carry:** the fork's `157b3998` (a `LogSync::shutdown` that
  waits), `3800c259` (shutdown joins the topic actor tasks) and `436da84f`
  (closing a topic waits for its manager), re-ported onto upstream's sync
  rewrite in `murm-overlay` (`ed0a5c5`;
  `murm/crates/overlay/src/sync/log_sync/api.rs:135`). On the rewrite
  without them, `shutdown_releases_topic_manager_store_immediately` passed 0
  of 3 runs and `shutdown_waits_until_topic_managers_release_the_store` 2 of
  3 (`murm/crates/overlay/src/sync/log_sync/tests.rs:172`, `:131`;
  murm_under_p2mere D26 outcome). Both tests call the fork's `shutdown`,
  which upstream lacks.
- **Last checked:** p2panda upstream `main` `5c49a742` and v0.8.2 (tag
  `5c17446b`), 2026-12-04.

### 19. p2panda-net: a sync manager that joins an active gossip overlay never syncs with its current neighbours

- **What happens:** a sync manager subscribes to gossip events, then joins
  its topic's gossip overlay (`p2panda-net/src/sync/actors/manager.rs:193`,
  `:198`), and starts sessions only on `Joined` and `NeighbourUp`
  (`:213-217`). If the overlay is already active on that node, because
  another `LogSync` holds the same topic or one is recreated before the old
  overlay is left, `stream` reuses it and neither event comes. The new
  manager never starts sync with the peers already in its active view.
- **Why it matters:** data written before the second manager started
  reaches it only when a neighbour changes. Turnstone's partition test hit
  it when its host dropped and recreated its sync lanes (2026-09-11).
- **What we carry:** the fork's `85f88345`, re-ported into `murm-overlay`
  (`da2b93c`): a gossip call returns future events and the topic's current
  neighbours from one actor turn, and the manager starts sync with each
  (`murm/crates/overlay/src/sync/actors/manager.rs:224`, `:275`).
  `late_manager_syncs_over_an_active_gossip_overlay`
  (`murm/crates/overlay/src/sync/log_sync/tests.rs:387`) passed 0 of 3 runs
  without it (D26 outcome). The test's late manager runs under a second
  protocol id, a fork builder option upstream lacks; the fork's original
  regression also covered recreation under the same id.
- **Last checked:** p2panda upstream `main` `5c49a742` and v0.8.2 (tag
  `5c17446b`), 2026-12-04.

### 20. iroh-blobs: one failed collection run ends collection (watch only)

- **What happens:** `run_gc` logs an error from a collection run and leaves
  its loop (`src/store/gc.rs:276-279` in 0.105.0, `:292-295` on `main`), so
  nothing is collected again until the store is reopened.
- **Why it matters:** a store that hits one transient error grows until
  restart, with one log line to show for it.
- **Upstream already has:** issue #291 (open since 2026-10-17, an outside
  reporter, no fix). We read it in source and did not hit it, so there is
  nothing of ours to add; the item tracks it as item 8 does.
- **What we carry:** nothing. Murm adds no watchdog (murm_under_p2mere
  Findings, 2026-12-02) and requires 0.105 for the collector race fix (D19).
- **Last checked:** iroh-blobs 0.105.0 (2026-11-13, the newest release) and
  `main` `b798eea7`, after the collector rewrite (#349); 2026-12-04.

### 21. iroh: Windows replies lost with segmentation offload when peers connect both ways (watch only)

- **What happens (reported):** on Windows with segmentation offload on,
  iroh's default, replies on an accepted connection are lost when the two
  endpoints also hold a connection the other way. The reporter's loopback
  repro on iroh 1.5.0 (Windows build 26200) lost 246 of 300 rounds with
  offload on and 0 with it off; Linux lost none.
- **What we found:** not reproduced on Windows 11 build 26320. Murm's
  `murm/crates/transport/tests/both_ways.rs` lost 0 of 300 replies in every
  mode, release build, through `IrohTransport` and through the issue's own
  bare-iroh setup. Whether Windows did segmented sends in those runs is
  unknown: noq's I/O count read 0 throughout.
- **Why it matters:** Murm's overlay connects both ways by design.
- **Upstream already has:** issue #4708 (open, no comments, no fix in any
  release). A note from us would add the non-reproduction on a newer build.
- **What we carry:** `IrohTransportBuilder::segmentation_offload`, off by
  default on Windows (murm_under_p2mere D23;
  `murm/crates/transport/src/iroh_transport/builder.rs:225`).
- **Last checked:** iroh 1.6.0 (2026-12-02; its notes name other offload
  fixes, #4645 and #4736, not this one) and the issue, 2026-12-04. Our runs
  were on 1.5.0.

### 22. iroh and irpc: merged fixes waiting on release (watch only)

- **What happens:** three upstream fixes, merged by the time of
  murm_under_p2mere D22 (2026-12-02), which the family takes by release, not
  by patch:
  - iroh #4729, endpoint maps keyed with a random hasher. **Closed:**
    released in iroh 1.6.0 (`6509803a`).
  - iroh #4645, connections keep failing after the kernel refuses one
    segmented send. **Closed:** released in iroh 1.6.0 (`c2f8338e`).
  - irpc #180, a length prefix alone commits 16 MiB of receive buffer per
    stream. Merged 2026-11-20 (`c0dd5ea1`), after irpc 1.0.0, the newest
    release. Murm exposes no remote irpc channel.
- **Why it matters:** these are upstream's own fixes, so there is nothing to
  raise. The item records which release each arrives in.
- **What we carry:** nothing (D22: no manifest changes).
- **Last checked:** iroh 1.6.0 (2026-12-02); irpc 1.0.0 and `main`
  `f62bc7b7`; 2026-12-04.

### 23. p2panda-net: a second LogSync on one endpoint silently takes the first one's sync

- **What happens:** every `LogSync` registers the same protocol id,
  `p2panda/log_sync/v1` (`p2panda-net/src/sync/log_sync/mod.rs:13`, used by
  the builder at `log_sync/builder.rs:73`), and the endpoint keeps one
  handler per protocol id with a plain map insert
  (`iroh_endpoint/actors/endpoint.rs:237`). The last `LogSync` spawned gets
  every inbound sync session; the earlier one stops converging. Neither
  spawn returns an error, and the endpoint logs each registration at debug
  level without noting that it replaced one.
- **Test:** a scratch probe built against upstream `5c49a742`, using its
  `test_utils` `TestNode`. Two nodes, Alice and Bob, each run TestNode's own
  `LogSync`; Bob must receive Alice's operation on a topic of that instance,
  with sessions started by gossip, within 30 s. Control (one `LogSync` per
  node): delivered in 10 of 10 runs. Clash (each node then spawns a second
  `LogSync` on the same endpoint, with its own store): the first instance
  delivered in 0 of 10 runs, and the second, on its own topic, in 10 of 10.
  Each run was its own process. The probe was deleted after the run; it is
  not in any repository.
- **Why it matters:** an app that runs two sync instances on one node, such
  as several spaces with separate stores, loses all but the last with no
  sign of it. The fork first met it in Mere's Moot lanes (2026-07-31), where
  one host joined five sessions on one endpoint.
- **What we carry:** the fork's `c880761e`, `Builder::protocol_id`, which
  names each instance's protocol id, defaulting to the old constant. It
  moved into `murm-overlay` with p2panda-net (murm_under_p2mere D26 kept it);
  no test in `murm-overlay` or `murm-sync` detects its loss.
- **Last checked:** p2panda upstream `main` `5c49a742` and v0.8.2 (tag
  `5c17446b`, the same `p2panda-net`), 2026-12-04.

### 24. p2panda-net: `e2e_log_sync` can hang waiting on the wrong session (test flake)

- **What happens:** the test waits, with no timeout, for Alice's live
  message to reach Bob on session 0
  (`p2panda-net/src/sync/log_sync/tests.rs:176-187`). Gossip can start
  further sync sessions between the same two peers; the live message then
  arrives on whichever session delivers it first, and the others drop the
  duplicate. When that is not session 0, the test hangs. The test's own note
  says a second session can start (`:52-54`), but every wait still names
  session 0. `e2e_three_party_sync` asserts that Bob's next event is the
  live message (`:346-353`), so it fails when another session's event comes
  first.
- **Rate:** measured on the test as ported into `murm-overlay`, not on
  upstream itself: 1 in 150 runs on upstream's sync rewrite and on the
  build before it, and 17 in 150 once signing was made faster in debug
  builds (murm_under_p2mere D30, D32).
- **Why it matters:** a hang in upstream's own suite with no timeout to name
  it, more often on faster machines or builds.
- **What we carry:** Murm's copies wait up to 10 s until each expected event
  has arrived from one of its expected peers, in any session and order
  (D32, `ba9aef6`; `murm/crates/overlay/src/sync/log_sync/tests.rs:297`,
  `:528`, helper `expect_all` at `:648`): 150 of 150 each on the faster
  build.
- **Last checked:** p2panda upstream `main` `5c49a742` and v0.8.2 (tag
  `5c17446b`), 2026-12-04.

### 25. CubeCL: `cubecl-metal` turns on `cubecl-cpp`'s defaults, and SQLite with them

- **What happens:** `cubecl-metal` 0.12.0-pre.4 names `cubecl-cpp` with
  `default-features = true`. Those defaults turn on `cubecl-runtime`'s, whose
  `persistence` now always brings in `rusqlite` 0.41 (in pre.3 it was a
  separate feature). Any Burn build with `std` reaches it, and no consumer can
  switch it off. Cargo counts the crate while resolving on every platform,
  though only macOS builds it.
- **Why it matters:** Servo 0.9 needs `rusqlite` 0.38, and Cargo allows one
  `links = "sqlite3"` crate in a graph, so Burn pre.4 and Servo cannot be
  resolved together. A fresh resolve of Turnstone failed on it on 2026-12-23.
- **What we carry:** `turnstone/vendor/cubecl-metal` (`57c312a8`), the published crate with
  that one line set to `false`. With it Turnstone resolves with `rusqlite`
  0.38 alone, and the crate compiles on macOS (15.8.3, Intel). Related: item 7.
- **Last checked:** 2026-12-23. 0.12.0-pre.4 is the newest release, and
  upstream `main` still has the line.

## 3. Progress

**2026-10-03.** Opened with items 1 to 8 from the pairing plan and the Burn
plan. None raised.

**2026-10-05.** Item 9 (argon2) added from the vault lock plan's ruling 33.
Not raised.

**2026-10-06.** Items 10 (iroh) and 11 (p2panda-net) added from the vault lock
plan's rulings 49 to 52. Not raised.

**2026-10-08.** Item 11 extended with p2panda-net's mDNS blocks (vault lock
ruling 60), measured apart from iroh's mDNS lookup. Not raised.

**2026-10-09.** Item 12 (parry) added from the Conatus engine plan's ruling
C4. Not raised.

**2026-10-18.** Item 13 (personae `from_seed`) added from the full-source
audit plan's ruling R4. Not raised.

**2026-10-20.** Item 14 (Burn and CubeCL carried patches, eleven
misleading-success findings) added from the ownership repair plan's lane L6.
Not raised.

**2026-11-22.** Item 15 (CubeCL 0.12.0-pre.2 does not compile for wasm)
added from Distillery's models plan. Carried by the `mark-ik/cubecl` fork.
Not raised.

**2026-11-26.** Item 16 (`constant_time_eq` held at 0.4 by iroh-blobs and
blake2_simd) added from Graphshell's mod projects plan, D58. Carried by a
skip row. Not raised.

**2026-11-28.** Item 15 rechecked: no new release; upstream `main` has
restructured the patched module, wasm build untested. Tracel archived
`burn-lm` on 2026-09-04 and `tracel-ai/models` no longer holds `llama-burn`
(Distillery's Burn shape brief, F4). Not raised.

**2026-12-04.** Items 17 to 22 added from Murm's murm_under_p2mere plan:
three p2panda-net sync defects that upstream `main` (`5c49a742`, v0.8.2)
still has and `murm-overlay` carries fixes for (17 to 19), iroh-blobs #291
(20), iroh #4708 with our non-reproduction (21), and D22's merged fixes (22;
iroh #4729 and #4645 closed, released in iroh 1.6.0). Items 6 and 11
updated for the move of p2panda-net's modules into `murm-overlay` and the
end of p2panda-net as a family dependency; item 10 extended with D18's
bind-time stack copies. Not raised.

**2026-12-04 (later).** By Mark's ruling, items 23 (two `LogSync` instances
on one endpoint; a probe against upstream `5c49a742`: control 10 of 10,
first instance 0 of 10 beside a second) and 24 (the `e2e_log_sync` flake)
added. The fork's `sink` fix (`b6899c09`) was checked and not added:
upstream `p2panda-sync` with `test_utils`, built alone at `5c49a742`,
compiles, because `sqlx-sqlite`, reached through `p2panda-store`'s default
`sqlite`, enables `futures-channel`'s `sink`. Why the fork's packaged build
failed on 2026-11-05 was not traced. Not raised.

**2026-12-23.** Item 25 (`cubecl-metal` forces SQLite into every Burn pre.4
resolve) added from Distillery's move to Burn 0.23.0-pre.4. Carried by a
vendored copy in Turnstone. Not raised.
