# One-version plan: every crate at one version, the latest, across the family

**Status:** 2026-11-17: in progress. P1 has started outside Mere (base64 0.23 and rcgen 0.14 in Graphshell,
Armillary, Gemot and Errand). Mere's unused AccessKit adapter is removed in a review candidate under
Graphshell's uxtree-spine D8, retaining `SurfaceId`. No fork exists yet; the fork list goes to Mark before any is created.
2026-11-28: D10 to D16 split the rule into a convergence set and a watch list (see Tiers). Nothing below P0 is built
for them yet: every hook still denies every duplicate, and no skip row is dropped by hand on the strength of them.

**For:** carrying out engine-split D144. Mark, 2026-11-13, asked "Why skips?" about the
`[[bans.skip]]` rows added for duplicates held by third-party crates at their latest release, then
ruled: "If we have to patch and fork the snot out of these crates to get them in line with a unified
stack, then we'll do it like we did wgpu. One version, latest version, no duplicates, unafraid to
patch or fork if needed to complete standards compliance or ensure the latest, unified version." And:
"Pure rust, data orientation. If no path exists with existing crates, we'll make our own. If only
inefficient paths exist, we'll make our own." On stale holders in other family repositories:
"Update freely."

This plan lives in Mere because the ruling is an engine-split decision and Mere is the crate most
repositories consume; the work is in every repository that carries a `deny.toml`.

## Where it stands

Measured on each repository's `origin/main:deny.toml`, 2026-11-13. The classification, holder by
holder, is `Code/testing/engine-split/skips_by_holder.md`; holder names there come from skip reason
text and existing locks, never from a fresh resolve, so each phase re-measures before it acts.

| Measure | Count |
|---|---|
| Repositories with a `deny.toml` | 11 |
| Skipped crate versions (distinct) | 263, over 208 crates |
| Skips per repository | Turnstone 177, Cleromancy 139, Isocosm 90, Esp 87, Knot 87, Woodshed 55, Genet 42, Mere 34, Eidetic 34, Murm 28, Dramatis 27 |
| Root holders (a crate that names an old version and is not itself skipped) | 405 |
| A: our own crate holds it | 83 holders; 21 skips need nothing else |
| B: a third-party holder has a newer release that drops it | 116 holders; 65 skips need at most this |
| C: a third-party holder still names it in its latest release | 206 holders; 177 skips need at least one |
| Crates in the cryptography domain among the 208 | 44 |
| Genet skips with no version and no reason | 62 |

A skip clears only when every one of its holders has moved, so the phases run in order and the
counts above are ceilings on what each phase clears alone.

## Tiers

D10 to D16 (2026-11-28) amend D144: "no duplicates" holds where a second copy splits types or resources, and
elsewhere a duplicate is watched, not a defect.

- **The convergence set** (D10, D13): wgpu and naga, every family crate, p2panda, the ox* crates, taffy and stylo,
  redb and turso, winit, accesskit, raw-window-handle and uuid. One list in one file that `house` reads for every
  repository. Two versions of a set crate fail the commit hook, and a skip there is Mark's to grant. Four have skips
  today and come to him when the list lands: accesskit 0.24.1 (servo), uuid 0.8.2 (ipc-channel), redb 2.6.4
  (misfin) and Turnstone's experimental taffy.
- **One source for family crates** (D14): a family crate arriving from two sources fails the hook whatever its
  version. A deliberate case (the published `turquet` beside the in-repo one, `regress` with its local patch) is a
  skip that comes to Mark.
- **The watch list** (D10 to D12, D15): every other duplicate. `house` writes its skip rows and reasons from the
  resolved graph; nobody hand-edits them. A weekly scheduled session sweeps every repository, leaves one commit per
  repository with the regenerated list, and reports the actionable rows (a holder with a newer release, a family
  holder). No GitHub workflow runs it.

## How a duplicate is removed

Steps 1 to 3 apply to both tiers. Steps 4 and 5 are for a convergence-set crate or a real need (standards
compliance, a blocking bug, a capability we must have), never to clear a watch-list duplicate (D16).

In this order, stopping at the first that works:

1. **Drop the holder.** A holder nothing needs (a dev-only tool, an unused feature, a second
   implementation of something the stack already has) leaves the graph.
2. **Update our own holder** (class A) in whichever repository names it.
3. **Raise the bound** on a third-party holder with a newer release (class B). Bounds are lower
   bounds, never `=x.y.z`; no lock is edited.
4. **Fork the holder** (class C): move its dependency to the latest version and adapt its calls.
5. **Write our own**, when no crate gives a path or only an inefficient one. Each case comes to
   Mark with the measurement.

A convergence-set skip names the step that will remove it and is a stopgap. A watch-list row names its holder and
stays until that holder moves.

## Forks

- One fork repository per upstream repository, under `mark-ik`, when the fork "only contains
  patches and has no greater addition being considered" (Mark). A fork that grows past patches is
  a crate of our own and comes back to Mark. `mere-rdfc` is already that case and stays in Mere.
- The fork's `main` is the upstream release tag plus our patch commits, each commit one change.
  A crate a family repository depends on directly names the fork by git in its own manifest, which
  reaches every consumer with no extra row. A transitive holder is reached through
  `[patch.crates-io]` rows that `house` writes in every root workspace from one list; nobody
  hand-writes them.
- When upstream's own main has already moved, the fork is upstream's main with no patch, and it
  retires at the next upstream release. Retiring a fork is part of its done-condition.
- Cryptography-domain crates (Mark: "Version ports with vectors"): a patch may only move
  dependency versions and adapt the calls, never algorithm code, and only when the crate's own
  test vectors pass unchanged. Without vectors the skip stays until upstream moves.
- What we find goes in the upstream ledger first; Mark reads and posts.

## Phases

**P0. Instrument.** `house` reports, per repository, each skip with its holders from a fresh
resolve and its class, and writes the fork `[patch]` rows from one list of forks. From D11 to D15 it also reads the
convergence list, checks the set and the family one-source rule in the commit hook, writes the watch-list rows, and
the weekly session runs its sweep. The plan for that work is Eidetic's to write.
Done when: the report reproduces the table above within the drift of a day's releases;
`house hooks --check` fails a repository whose `[patch]` rows differ from the list; a planted second version of a
set crate and a planted second source of a family crate each fail the hook; a watch-list duplicate does not; and
one weekly sweep has left its commits and its report.

**P1. Our own holders (A).** By repository, upstream first: P2mere, Dramatis (castellan), Armillary,
Eidetic, Mere, Genet, Netrender, Rtc, Graphshell, Gemot, Errand, then the apps.
Done when: no skip in any repository has a family crate among its holders, on a fresh resolve.

**P2. Third-party bounds (B).** Raise each bound where the holder is named; adapt call sites.
Done when: no skip has a holder whose latest release drops the old version.

**P3. Forks (C), convergence set and real need only (D16).** For each upstream repository: check steps 1 and 3
again, then fork. The oxigraph crates are forked (`mark-ik/oxigraph`); winit stays a candidate. snow, iroh's netwatch
and noq-proto, wasmtime, icu4x and the RustCrypto SSH crates left the queue for the watch list. Each fork is listed
to Mark before its repository is created. The forks manifests name today (`mark-ik` oxigraph, vello, rudof,
ssh-agent-lib, taplo, arboard, rust-bindgen, firewheel) are listed with why each exists and what retires it; one
that only clears a watch-list duplicate comes to Mark to keep or retire.
Done when: no convergence-set crate is skipped except by Mark's grant, and the fork list has been read by him.

**P4. The watch list.** Target-only duplicates (windows, objc2, jni, embedded), `syn` 1 against 2, Genet's 62
unversioned skips and every other duplicate outside the set become rows `house` writes.
Done when: no `deny.toml` in the family carries a hand-written watch-list row.

**P5. Close.** Any carried patch left in a family repository moves to a fork or is argued to stay.
Mere carries none today (`support/patches` is empty at 198e1e967): D143's rudof patch was never
built, so engine-split P6's SHACL lane builds it as a `mark-ik` fork named directly by git, listed
to Mark before its repository is created; `mere-rdfc` is Mere's own crate (D144).
Done when: each `deny.toml` header states the two tiers in place of D144's stopgap wording.

## Decisions

- **one-version D1** (Mark, 2026-11-13). Third-party crypto holders at their latest release:
  "Version ports with vectors". Links: draws on engine-split D144 · governs P3.
- **one-version D2** (Mark, 2026-11-13). Where patched crates live: "2, in mark-ik. If it only
  contains patches and has no greater addition being considered" (option 2: a fork repository per
  crate, as with wgpu). Links: draws on engine-split D144 · governs Forks.
- **one-version D3** (reader, listed to Mark). The fork unit is the upstream repository, not the
  crate: wgpu is one fork of many crates, and oxigraph's five holders are one repository.
  Links: applies one-version D2.
- **one-version D4** (reader, listed to Mark). Dropping a holder is tried before forking it.
  Links: applies engine-split D144.
- **one-version D5** (Mark, 2026-11-16). Mere's `hashbrown` 0.15.5, held only by `petgraph 0.8.3` (for `mere`,
  `mere-kernel` and Eidetic's `periplus`), whose master is 0.9.0 on `hashbrown` 0.17 without the `serde-1` feature
  all three use: "Measure upstream master first (Recommended)", the no-patch default when upstream main has moved,
  with a 0.8 port the alternative if the migration is too wide; against porting the 0.8 line and waiting. Mark
  added: "My preference, of course, remains the newest versions." Evidence:
  `Code/testing/engine-split/one_version_mere/report.md`. Links: applies engine-split D144 · governs P3.
- **one-version D6** (Mark, 2026-11-16). Mere's `syn` 2 holders, all third-party proc macros with no release on `syn`
  3 (`async-stream-impl`, `curve25519-dalek-derive`, `enumn`, `munge_macro`, `strum_macros`, `zerocopy-derive`,
  `zeroize_derive`, and `enum_dispatch` and `postcard-derive` outside the main trees): "Keep it, queue forks in P3
  (Recommended)", each holder's step named, the two crypto holders under D1; against forking the non-crypto holders
  now and waiting. `peg-runtime`'s two entries are one package (proc-macro and normal contexts), not a duplicate.
  Links: applies one-version D1, engine-split D144 · governs P3, P4.

- **one-version D7** (Mark, 2026-11-18). Of the `syn` 2 holders our own crates bring in, after the first reader confirmed each
  chain to the crate that turns it on: `rkyv` (`munge_macro`) is derive-only in `mere`, `mere-kernel` and Eidetic's `hodograph`,
  with no production archive read or write in any repository and F3 ruling out a third binary format; `personae` turns on
  `zeroize_derive` for 8 derives; `strum` enumerates and decodes relation kinds. "Drop rkyv only": `rkyv` leaves all three crates
  (also taking `rkyv_derive`, `bytecheck_derive` and `ptr_meta_derive` off `syn` 3); `zeroize_derive` and `strum` stay. Against
  dropping `rkyv` and `zeroize_derive`, and all three. Revises D6. Links: applies engine-split D144, data-formats F3.
- **one-version D8** (Mark, 2026-11-18). `petgraph`: the three consumers request `serde-1`, which master (0.9) lacks, and
  `periplus` stores `StableGraph`'s serde form; Mark: "They're in mere! We own it!" and, of staying on 0.8.3, "This also seems
  daffy". "Own the format, take master (Recommended)": `periplus` writes its own versioned graph records (old bytes still read),
  `serde-1` is dropped, and all three crates take petgraph master by git, clearing `hashbrown` 0.15 on native and wasm. Against
  owning the format and waiting for 0.9, and dropping petgraph. Revises D5. Links: applies engine-split D144.
- **one-version D9** (Mark, 2026-11-18). `curve25519-dalek-derive` (x86_64 only, absent under the `serial` or `fiat` backend) and
  `zerocopy-derive` (through `half` under `ciborium` for CBOR and COSE, and `ppv-lite86` under `rand_chacha` for HPKE): "Measure
  both": sign, verify and x25519 timed with the SIMD backend against serial, and a CBOR and COSE stack without `half` and HPKE
  without `rand_chacha` assessed, before either moves. Against measuring Dalek and keeping zerocopy, and keeping both.
  Links: applies one-version D1 · governs P3.
- **Priority** (Mark, 2026-11-18): "Size these moves, sure, but they aren't the immediate priority; finishing cutover work is."
  D7 to D9 are sized and queued behind engine-split P8.
- **one-version D10** (Mark, 2026-11-28). Measured on the root `deny.toml` of each working checkout under `repos/`: 17
  repositories deny duplicates and carry 860 skip rows over 229 crates; `wgpu`, `naga`, `oxrdf` and `p2panda-core` have
  none, and the most skipped are `hashbrown` (33), `windows-sys` (24), `syn` (24) and `getrandom` (22). "Two tiers
  (Recommended)": a short named convergence set (wgpu and naga, family crates, p2panda, the ox* crates, taffy and stylo,
  storage engines, winit and accesskit) stays denied, and a skip there comes to Mark; every other duplicate is on a watch
  list, moved to the latest when its holder allows and not a defect. Against keeping one rule, and a third exempt tier
  for proc-macro, build-only and target-only crates. The set's exact membership is not ruled yet.
  Links: amends engine-split D144 · governs How a duplicate is removed, P4.
- **one-version D11** (Mark, 2026-11-28). `deny.toml` changed in 24 of 157 Turnstone commits since 2026-11-12, 13 of 40
  in Knot and 9 of 25 in Cleromancy, most as riders on feature commits. "Scheduled sweep (Recommended)": the commit hook
  checks only the convergence set; a periodic sweep reports the other duplicates and updates the list in a commit of its
  own. Against staying in the hook, and a hook that warns while the sweep denies.
  Links: applies one-version D10 · governs P0.
- **one-version D12** (Mark, 2026-11-28). Skip rows are hand-written at exact versions; their reasons say "latest" 557
  times, "drops it" 181 and "family" 63, so most rows name nothing anyone can do. "house generates them (Recommended)":
  a `house` command writes the rows and reasons from the resolved graph and prints only the actionable ones (a holder
  with a newer release, or a family holder) as the work queue; nobody hand-edits rows. Against hand-written rows that
  match a release line, and leaving them as they are.
  Links: applies one-version D10 · governs P0.
- **one-version D13** (Mark, 2026-11-28). Of the candidates, skip rows exist today for accesskit 0.24.1 (servo), uuid
  0.8.2 (ipc-channel), redb 2.6.4 (misfin), an experimental taffy, petgraph (three old lines), skrifa and read-fonts
  (two each), bitflags 1.3.2 (7 repositories) and png 0.17 (4); wgpu, naga, ox*, p2panda, winit and stylo have none.
  "Seam set (Recommended)": crates whose types or resources cross family seams (wgpu and naga, every family crate,
  p2panda, ox*, taffy and stylo, redb and turso, winit, accesskit, raw-window-handle, uuid), one list in one file
  that `house` reads for every repository; accesskit, uuid, redb and taffy come to Mark on day one. Against a narrow
  set (wgpu and naga, family, p2panda, ox*) and a wide one adding petgraph, the font crates, bitflags, png and
  image, serde, glam, euclid and kurbo.
  Links: applies one-version D10 · governs Tiers.
- **one-version D14** (Mark, 2026-11-28). Turnstone skips `regress` 0.11.1 "from crates.io and merely-made/genet";
  local locks of 2026-11-16, possibly stale, show `light-file-dialog` 3.21.3 from both crates.io and Graphshell's git
  in Cleromancy and Knot. "Family crates, one source (Recommended)": a family crate from two sources fails the commit
  hook whatever its version, a deliberate case is a skip that comes to Mark, and third-party crates follow their
  tier. Against one source for the whole set, and checking versions only.
  Links: applies one-version D10 · governs Tiers, P0.
- **one-version D15** (Mark, 2026-11-28). 137 of 1625 family commits since 2026-11-12 touched a `deny.toml` (18
  repositories, 29 files); no repository has a scheduled workflow. "Weekly scheduled session (Recommended)": a weekly
  scheduled task runs the `house` sweep over every repository, leaves one commit per repository with the regenerated
  list and reports the actionable queue to Mark; no GitHub workflow, no CI mail. Against on demand only, weekly plus
  on demand, and a GitHub Actions cron.
  Links: applies one-version D11 · governs Tiers, P0.
- **one-version D16** (Mark, 2026-11-28). P3 queued forks for snow, netwatch, noq-proto, wasmtime, icu4x, winit and the
  RustCrypto SSH crates; manifests name `mark-ik` oxigraph, vello, rudof, ssh-agent-lib, taplo, arboard, rust-bindgen
  and firewheel. "Close it, list existing forks (Recommended)": P3 keeps only convergence-set crates and forks with a
  real need, the watch-list candidates leave the queue, and each existing fork is listed with why it exists and what
  retires it; one that only clears a watch-list duplicate (rust-bindgen for itertools 0.15 looks like one) comes to
  Mark to keep or retire. Against closing the queue without the list, and keeping it deferred.
  Links: applies one-version D10 · governs How a duplicate is removed, P3.

## Open questions

- The `house` work for D10 to D15 is planned in Eidetic's
  `design_docs/eidetic_docs/implementation_strategy/2026-11-30_convergence_plan.md` (convergence D1 to D8: `house`
  checks the set itself, the list and Mark's grants are compiled into it, family is a `merely-made` git source or a
  path in a family checkout, the watch list is `duplicates.toml` beside each `deny.toml`, the check covers every
  shipped workspace with every feature, and the weekly sweep runs on the laptop, pushes to main and brings the
  fleet's `house` installs current). Still open there: the day and hour of the weekly run.
- ssh-key 0.6.7 takes part in 29 skips and its 0.7 line is still a release candidate. Fork 0.6.7
  forward, take the candidate, or wait: a fork for Mark when P3 reaches it (it is a crypto crate).
- Whether holders such as turso_core, tch, tokenizers, rav1e and mockito are needed at all: each
  comes to Mark with its users when P3 reaches it.

## Findings

- The oxigraph duplicates (rand 0.9 under oxrdf 0.3.5, quick-xml 0.37 under oxrdfxml 0.2.5) entered
  every consumer with P6 L1 and were skipped in Mere, Isocosm, Woodshed, Turnstone and Knot.
- rcgen was not stuck: 0.14.10 takes pem 4, which takes base64 0.23.
- 2026-11-17: a fresh Mere resolution identifies `enumn` 0.1.14's only holder as
  `accesskit` 0.25.2, held only by `mere-kernel`, on native and wasm. The kernel's
  `accessibility::descriptor_for`, `AccessibilityDescriptor`, `apply` and three tests are the
  entire adapter; no production caller exists. Graphshell's `ux-events` still re-exports
  `accessibility::SurfaceId`. Graphshell's `design_docs/graphshell_docs/implementation_strategy/2026-11-11_uxtree_spine_plan.md`,
  D8 and P8, authorize the independent Mere deletion while preserving that type.
  This holder takes step 1 (drop unused support), rather than the fork queued by D6.
- 2026-11-17: after that deletion, native and wasm workspace trees with all features contain
  neither `accesskit` nor `enumn`. Normal dependency trees retain five direct `syn` 2 holders
  on native (`curve25519-dalek-derive`, `munge_macro`, `strum_macros`, `zerocopy-derive`,
  `zeroize_derive`) and four on wasm (all except `curve25519-dalek-derive`); the split remains.
  `SurfaceId`'s definition, derives, variant order and public module path are unchanged.

## Progress

- 2026-11-13: plan written; classification in `skips_by_holder.md`; D144 recorded (6839c3138).
- 2026-11-13: first reader's review: direct dependencies name a fork by git, `[patch]` rows only
  for transitive holders; P5 corrected, since Mere carries no patch today and the rudof patch is
  built as a fork by P6's SHACL lane. Landed on Mere main.
- 2026-11-16: Mere's own duplicates measured at `43322122a` (two fresh resolves, identical package IDs):
  `hashbrown` 0.15/0.17 and `syn` 2/3 are splits, `peg-runtime` is not; no class A update clears either (D5, D6).
  Also seen outside the main trees: `hashbrown` 0.14.5 under `dashmap`.
- 2026-11-17: review candidate removes the unused kernel accessibility descriptor adapter and
  Mere's AccessKit dependency. Native workspace tests and Graphshell's `ux-events` tests pass;
  default workspace libraries and `ux-events` compile for wasm. Broader wasm gates have
  separate fixture and optional personal-sync blockers; details and raw-output locations are
  in the [receipt](../../archive_docs/receipts/2026-11-13_one_version_plan_receipts.md).
- 2026-11-18: `async-stream-impl` left Mere's graph with P2mere 0.11.1 (`async-stream` behind the store's `sqlite` feature);
  `enumn` left with the AccessKit adapter's removal (`13a084dde`). D7 to D9 rule the rest, queued behind the cutover.
- 2026-11-20: a fresh resolve of Mere main failed `cargo deny check bans` on `windows-sys` 0.52.0 (ring 0.17.14 via iroh,
  aarch64-windows only) beside 0.61.2 (dirs-sys 0.5 under the Rudof fork that `mere-shacl` brought on 2026-11-19). Mark,
  2026-11-20: "Skip 0.52 like Graphshell (Recommended)": a stopgap skip with Graphshell's reason, gone when ring moves to 0.61.
- 2026-11-20: jiff 1.0 arrived through servo's env_logger 0.11.12 beside jiff 0.2 in Turnstone and cleromancy-sky; both
  moved to 1.0 (Turnstone `70a1b4cc`, cleromancy `6298721`). jiff-tzdb 0.1.10 stays under timezone_provider 0.2.6 (its
  latest, via boa_engine and temporal_rs) beside jiff's 1.0.0. Mark, 2026-11-20: "Dated skip now, ledger it (Recommended)":
  Turnstone skips it until timezone_provider moves to jiff-tzdb 1.0; the alternative was a patch-fork of timezone_provider.
- 2026-11-30: re-measured on every `origin/main` two days after D10 to D16. A stale-row pass on 2026-11-28 (nine
  commits in eight repositories) had dropped about 80 rows: the 17 root files hold 780 rows over 205 crates, and all
  29 `deny.toml` files 940 over 206. The reason mix (556 "latest", 180 "drops it", 62 "family") and the four set
  crates skipped are as D12 and D13 record. `deny.toml` now rides in 160 of 1824 commits since 2026-11-12. D16's fork
  list was short: manifests also name `mark-ik` cubecl, serval and gc-arena (the first scan read only root and
  `crates/*` manifests), so the list for Mark is eleven forks.
- 2026-11-21: the `windows-sys` 0.52.0 skip and the `shlex` 1.3.0 skip matched nothing once the query CLI left Mere for
  Graphshell (`0ce1c267b`, Graphshell's `2026-11-21_mere_cli_plan.md`), and both are gone; Mere's bans check passes with
  no duplicates.
