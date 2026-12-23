# Code Hallmarks Plan

**Date:** 2026-12-08
**Status (2026-12-08):** plan; D1 to D4 ruled; doctrine updates and H1-H11 archive cut landed; phase C1 partly done (2026-12-23), C2 to C6 open.
**Scope:** stack-wide rollout of the static checks, sans-IO core lints, seam verification matrices, and local workload records defined in the [code hallmarks brief](../../2026-12-08_code_hallmarks_brief.md). Succeeds the completed [house-style plan](../../archive_docs/2026-12-08/2026-10-30_house_style_plan.md) (`H1` to `H11` complete). Doctrine lives in [doctrine.md](../../doctrine.md).

## Origin

With `H1` through `H11` of the 2026-10-30 house-style plan complete across all 25 owned repositories, a 2026-12-08 review measured live manifest and source geometry across the family to identify what testable hallmarks of good code belong next. Generic external rules that clashed with `stack.1` or arena/DSP code (80-line module-root caps, 12-file directory caps, blanket `clippy::pedantic`, standalone `utils.rs` linters) were rejected against a 9,158-file sample, leaving five stack-native layers that directly back `stack.2`, `stack.3`, `stack.6`, `stack.7`, `stack.8`, `stack.9`, `surfaces.2`, `surfaces.3`, the [data-oriented doctrine brief](../../2026-07-02_data_oriented_doctrine_brief.md), and the [data formats brief](../../2026-10-06_data_formats_brief.md).

## Decisions

- **D1. Document form and successor plan (Mark, 2026-12-08):** "Brief plus a new dated rollout plan in mere_docs/implementation_strategy/: writes the brief, cuts a done-conditioned plan for the house/lint/seam checks, and archives the completed 514-line 2026-10-30_house_style_plan.md", over a brief alone without a rollout plan or a plan alone without a cross-cutting brief. Outcome: applies to `stack.7` and `house-style D4`.

  Links: draws on stack.7, house-style D4 · summary Record the cross-cutting code hallmarks brief at design_docs/ alongside this rollout plan and archive the completed 2026-10-30 house-style plan.

- **D2. Doctrine consolidation and future budget headroom (Mark, 2026-12-08):** "1, but we can raise the stack budget to 9 if needed in the future." Option 1: "Refine Stack 7 and Stack 8 in place, and tighten Stack 3 from 21 to <=18 lines: folds lint/format inheritance into Stack 7 and four-outcome + negative-control gates into Stack 8, clearing the budget warning", over leaving `doctrine.md` untouched or raising `"The stack"` budget to 9 today. Outcome: refines `stack.3`, `stack.7`, and `stack.8`.

  Links: amends stack.3, stack.7, stack.8 · draws on house-style D15 · summary Refine Stack 7 and Stack 8 in place and tighten Stack 3 within 18 body lines; keep the Stack budget at 8 today with room to raise to 9 if a future core statement warrants it.

- **D3. Shared workspace lint baseline and sans-IO core bans (Mark, 2026-12-08):** "(Recommended) D6 + unreachable_pub, unsafe_op_in_unsafe_fn, dbg_macro, todo, unimplemented (warn first, deny per repo once clean), house inheritance check, and per-crate clippy.toml ambient-OS bans on sans-IO cores", over flipping `"deny"` before cohort cleanup or holding `house-style D6` at five lints. Outcome: refines `stack.7` and amends `house-style D6`.

  Links: amends stack.7, house-style D6 · draws on stack.3, stack.9, house-style D5 · summary Expand shared workspace lints with unreachable_pub, unsafe_op_in_unsafe_fn, dbg_macro, todo, and unimplemented (warn first, deny once clean), verified across root, nested, and member manifests by house alongside sans-IO clippy.toml bans.

- **D4. Active-tree D2 judgment coverage (Mark, 2026-12-08):** "(Recommended) Write D2 batch record(s) for our new doc and audit those two November briefs too so house doc-audit returns to 100% green", over covering only newly added documents and leaving the 156/158 active gap open. Outcome: applies to active-tree judgment coverage (`DOC_POLICY.md` local addendum).

  Links: draws on stack.7 · summary Audit the new brief, this plan, and the two uncovered November briefs in Batch 136 so house doc-audit reports full active coverage.

## Findings

- **2026-12-08 (Mere `3e58165c4` and live sibling checkouts):**
  - **Workspace lint drift:** 23 of 25 Rust root manifests carry `house-style D6`'s five Clippy lints (`rtc/Cargo.toml` and `wgpu-cue/Cargo.toml` omit them). Standalone nested workspaces inside repositories drift independently (`eidetic/crates/house/Cargo.toml` and `eidetic/crates/line-ceiling/Cargo.toml` omit `unsafe_code = "warn"`, and `line-ceiling` duplicates `[lints.clippy]` beside `[workspace.lints.clippy]`). Across workspaces that declare `[workspace.lints]`, 17 of 335 member packages omit `[lints] workspace = true` (including `distillery/crates/distillery/Cargo.toml`, `distillery/crates/mesh/Cargo.toml`, `genet/components/genet-compositor/Cargo.toml`, `genet/components/genet-host-api/Cargo.toml`, `genet/components/genet-render-host/Cargo.toml`, and `genet/ports/ortet/Cargo.toml`).
  - **Stub and debug-macro baseline:** across all 26 repositories under `Code/repos` (excluding `target/`, `vendor/`, and `patches/`), `dbg!` appears in 0 `.rs` files and `todo!`/`unimplemented!` appears in 3 (`rtc/rtc-dtls/src/flight/flight4.rs`, `genet/components/media/backends/gstreamer/media_stream_source.rs`, and `genet/components/media/audio/render_thread.rs`).
  - **Module-shape baseline across 9,158 `.rs` files in 11 repositories:** `mere` (252 files, 0 junk names, 10 `lib.rs`/`mod.rs` > 80 lines, 4 dirs > 12 `.rs` files), `eidetic` (367, 0, 26, 8), `graphshell` (2,029, 1, 72, 33), `turnstone` (2,010, 0, 9, 40), `isocosm` (2,120, 2, 45, 39), `woodshed` (622, 0, 28, 6), `dramatis` (359, 0, 15, 8), `murm` (275, 1, 12, 2), `retinue` (915, 0, 10, 17), `wgpu-cue` (95, 0, 6, 0), `wgpu-scry` (114, 3, 7, 4). Confirms `stack.1` module-first geometry and rejects arbitrary 80-line module-root and 12-file directory caps.
  - **Doctrine budget baseline:** `house decisions check` in `mere` reported `Stack 3. Seams and formats` at 21 body lines against `doctrine_budget.toml`'s 18-line cap, while `Stack 7` stood at 10 lines and `Stack 8` at 9 lines.
  - **Active-doc judgment baseline:** `house doc-audit` in `mere` exited 1 at `156/158 active`, missing D2 records for `2026-11-22_burn_ecosystem_survey_brief.md` and `mere_docs/research/2026-11-25_lent_effects_brief.md`. Live verification found `distillery/crates/esp/Cargo.toml` now pins `burn = "=0.23.0-pre.3"` (moved forward from `=0.22.1` / `0.23.0-pre.2` noted on 2026-11-22) and Genet's `PlaybackCommand` / `MediaSource` live at `genet/components/media/controller/lib.rs` (cited in `2026-11-25_lent_effects_brief.md` as `components/media/player/controller.rs` *(historical citation)* <!-- doc-audit: historical-path -->).

## Phases

- **C1. `house` lint-baseline and member-inheritance gate.** Extend `eidetic/crates/house` (`house lints` / `house lints --check`, wired into `house hooks`) to verify every root and `--manifest` nested workspace's `[workspace.lints]` against the `code-hallmarks D3` ten-lint set (`unsafe_code`, `unreachable_pub`, `unsafe_op_in_unsafe_fn`, `clippy::all`, `missing_errors_doc`, `missing_panics_doc`, `missing_safety_doc`, `undocumented_unsafe_blocks`, `too_many_lines`, `dbg_macro`, `todo`, `unimplemented`) and every workspace member's `lints.workspace = true`, supporting reasoned exceptions that fail when stale. Adopt across all owned Rust repositories (including `rtc`, `wgpu-cue`, nested `eidetic` tool workspaces, and the 17 uninherited member packages), starting new lints at `"warn"` and ratcheting clean repositories to `"deny"`.

  ```toml
  # Illustrative Cargo.toml member inheritance checked by C1
  [lints]
  workspace = true
  ```

  **Done when:** `house lints --check` passes across all owned Rust workspaces and nested tool workspaces, every uninherited member package either inherits `lints.workspace = true` or carries a reasoned non-stale exception, and planted deliberate violations (removing `lints.workspace = true` from a member, widening an internal item to unreachable `pub` in a `"deny"` repo, and planting `todo!()`) each fail pre-commit and `prek run --all-files`.

  **Status (2026-12-23):** partly done. `house` 0.0.19 (`eidetic` `09133d6`) has `house lints` and `house lints --check`, `lints.toml` for the exceptions, and `house hooks --lints DIR` for the hook file. Eidetic's root workspace, `crates/house` and `crates/line-ceiling` pass at `"warn"`. Open: every other repository; Eidetic's `crates/responsa` and `crates/muniment-opfs-probe`; the hook in each repository, once every machine has `house` 0.0.19; the move to `"deny"`.

- **C2. `house` authored-format and datasheet provenance gate.** Implement the check owed by [data formats brief](../../2026-10-06_data_formats_brief.md) §4 inside `eidetic/crates/house`: reject hand-authored `.json` files in configured pack and config directories (allowing declared machine-written or external-mandate paths and stale-failing migration exceptions) and verify Livery header keys (`schema`, owner/consumer fields, `status`, `[sources.*]`) on tracked TOML datasheets.
  **Done when:** `house` runs the format check in `prek` across repositories with pack, config, or datasheet directories; a planted `.json` file in a pack/config directory and a planted headerless datasheet each fail pre-commit and `prek run --all-files`; and stale exceptions fail when removed outliers migrate to TOML.

- **C3. Root-anatomy sans-IO and bounded-queue `clippy.toml` gates.** Configure `clippy.toml` (`allow-unwrap-in-tests = true`, `allow-expect-in-tests = true`, `disallowed-methods` for `Instant::now`, `SystemTime::now`, `std::env::var`, `std::env::var_os`, `std::sync::mpsc::channel`, and `disallowed-types` for `std::fs::File`) on data-root, presentation-contract, proof-verification, sans-IO controller, simulation-core, and real-time DSP crates (`eidetic`, `graphshell` contract workspace, `mere` graph crates, `dramatis`, `isocosm` simulation cores, `woodshed` DSP crates). Audit native producer crates (`wgpu-scry`, `wgpu-graft`, `wgpu-weld`, `wgpu-cue`, `genet`) for move-only RAII custody wrappers and explicit fallback route tags.
  **Done when:** `cargo clippy --all-targets` passes across the opted-in sans-IO/core crates with zero ambient clock, env, filesystem, or unbounded `mpsc::channel` calls; planted calls to `Instant::now()` and `std::sync::mpsc::channel()` in a governed core crate fail `cargo clippy --all-targets`; and producer fallback routes carry tested route tags.

- **C4. Table, delta-replay, telemetry, and wire-codec seam gates.** Add standard conformance tests across the stack's `kind / in / out / data` layers and binary boundaries ([data-oriented doctrine brief](../../2026-07-02_data_oriented_doctrine_brief.md), [postcard framing plan](2026-10-06_postcard_framing_plan.md)):
  1. Derived-index and projection rebuild parity (`fold_deltas(empty, log) == rebuild_from(in_tables)`).
  2. Versioned `postcard` delta-stream capture and headless replay fixtures at layer boundaries.
  3. The four-integer arena telemetry method (per-kind row count, per-kind byte size, deltas per turn, dirty-set count).
  4. Pre-decode `postcard` version-header validation and strict canonical `cbor-core` round-trip (`encode(decode(b)) == b`) and trailing-byte rejection at trust boundaries.
  **Done when:** each active arena/projection core exposes the four-integer stats read and passes rebuild-parity and capture/replay tests, and negative controls (mutated `out` set, wrong-version/truncated `postcard` header, non-canonical CBOR integer encoding) fail deterministically without panicking.

- **C5. Four-outcome seam matrices and negative controls (`stack.8`).** Cover capability, admission, and background-work seams (`dramatis` grants, `surfaces.3` manifest contribution checks, `wgpu-cue` frame transfer policies, `stickleback` and `murm` peer operation admission, bounded background jobs) with four-outcome test suites exercising *refusal*, *failure*, *cancellation*, and *success*.
  **Done when:** each governed seam has passing tests asserting distinct typed outcomes for refusal, failure, cancellation, and success; retry/fallback tests verify missing authority and malformed input remain refused; and each custody or safety gate includes one deliberately broken negative control that fails when its check is bypassed.

- **C6. Units-last configurable wing budgets and local workload records.** Audit runtime caps across the four application wings for units-last configurable names (`fps_max`, `queue_frames_max`, `latency_ms_max`, `floor_gb`) and add repeatable local benchmark/qualification runners writing `house-remote-v1`-compatible JSON summaries under `Code/testing/<repo>/` (within the 100 MB task cap, kept out of git):
  - *Cambium / Turnstone / Cue:* `idle_wakeups_per_s == 0` under static state plus offscreen pixel-marker verification and `frame_submit_ms_p99`.
  - *Isocosm / Cosmograph:* bit-identical `state-witness` seeded `N`-tick digests across Windows, macOS, and Linux (`x86_64` and `aarch64`) plus `tick_ms_p99` by population bracket.
  - *Woodshed / Hocket / Redshank / Ringdown:* `callback_alloc_count == 0` under a global-allocator test guard on the audio callback path plus `callback_quantum_pct_max`.
  - *Mere / Eidetic / Murm / Retinue:* four-integer table scale metrics at 10k / 100k / 1M facts and `wire_bytes_total` to converge a fixed delta batch over constrained-MTU carriers.
  **Done when:** hardcoded runtime caps in touched paths are exposed as units-last configuration settings, each wing's hard invariant gate (`idle_wakeups_per_s == 0`, cross-platform `state-witness` parity, `callback_alloc_count == 0`, constrained-MTU carrier conformance) passes with a verified negative control (a planted timer wakeup, a seeded float/order perturbation, a planted `Vec::new()` allocation inside the DSP callback, and a dropped fragment), and baseline JSON records are written under `Code/testing/<repo>/`.

## Progress

- 2026-12-23: C1 partly done with `house lints` (`eidetic` `09133d6`); its status line says what is open.
- 2026-12-08: `D1` to `D4` recorded; [code hallmarks brief](../../2026-12-08_code_hallmarks_brief.md) written; `Stack 3`, `Stack 7`, and `Stack 8` updated in [doctrine.md](../../doctrine.md) within the 8-statement, 18-line budget; completed [2026-10-30 house-style plan](../../archive_docs/2026-12-08/2026-10-30_house_style_plan.md) archived under `archive_docs/2026-12-08/`; `Batch 136` D2 audit recorded.
