# Batch 136 - code hallmarks and late-November briefs

Written 2026-12-08 against Mere `main` `3e58165c4` and live sibling checkouts under `Code/repos`.

| doc | disposition | status accurate | claims | holds | stale | unverifiable |
| --- | --- | --- | --- | --- | --- | --- |
| 2026-12-08_code_hallmarks_brief | current | yes | 8 | 8 | 0 | 0 |
| mere_docs/implementation_strategy/2026-12-08_code_hallmarks_plan | current | yes | 7 | 7 | 0 | 0 |
| 2026-11-22_burn_ecosystem_survey_brief | current | yes | 6 | 4 | 1 | 1 |
| mere_docs/research/2026-11-25_lent_effects_brief | current | yes | 7 | 6 | 1 | 0 |

## 2026-12-08_code_hallmarks_brief.md

- disposition: current
- status line: "ruled 2026-12-08 (code-hallmarks D1 to code-hallmarks D4)" - accurate: yes
- claims checked: 8 - holds: 8, stale: 0, unverifiable: 0

### Stale claims

- none

### Contradictions

- none

### Recommended action

- none

### Notes

Verified against Mere `3e58165c4` and live `Code/repos` checkouts on 2026-12-08: 23/25 Rust root manifests carry `house-style D6` lints (`rtc/Cargo.toml` and `wgpu-cue/Cargo.toml` omit them); `eidetic/crates/house/Cargo.toml` and `eidetic/crates/line-ceiling/Cargo.toml` omit `unsafe_code = "warn"`; 17/335 member packages omit `[lints] workspace = true`; `dbg!` occurs in 0 owned `.rs` files and `todo!`/`unimplemented!` in 3 (`rtc/rtc-dtls/src/flight/flight4.rs`, `genet/components/media/backends/gstreamer/media_stream_source.rs`, `genet/components/media/audio/render_thread.rs`); 9,158 `.rs` files across 11 repositories match the cited module-root and directory counts; `genet/components/livery/properties.toml` exists on disk.

## mere_docs/implementation_strategy/2026-12-08_code_hallmarks_plan.md

- disposition: current
- status line: "plan; D1 to D4 ruled; doctrine updates and H1-H11 archive cut landed; phases C1 to C6 open." - accurate: yes
- claims checked: 7 - holds: 7, stale: 0, unverifiable: 0

### Stale claims

- none

### Contradictions

- none

### Recommended action

- none

### Notes

Verified at landing: `code-hallmarks D1` to `code-hallmarks D4` parse into `design_docs/decisions.toml`; `design_docs/archive_docs/2026-12-08/2026-10-30_house_style_plan.md` holds the archived `H1-H11` plan with `archived = true` on `house-style D1` to `D17`; `doctrine.md` refines `Stack 3` (17 body lines), `Stack 7` (13 body lines), and `Stack 8` (11 body lines) within `doctrine_budget.toml` (8 statements, 18 lines); phases `C1` to `C6` carry done-conditions and deliberate-violation controls.

## 2026-11-22_burn_ecosystem_survey_brief.md

- disposition: current
- status line: "research brief with rulings (§8, 2026-11-22): esp namespaces audio, image and label, no policy; weights fetched, never bundled. Nothing is adopted or scheduled." - accurate: yes
- claims checked: 6 - holds: 4, stale: 1, unverifiable: 1

### Stale claims

- §2 (`lines 29` and `42`) states `esp` pins Burn `=0.22.1` and Distillery is partly on `0.23.0-pre.2`; live `distillery/crates/esp/Cargo.toml:48` now pins `burn = "=0.23.0-pre.3"`.

### Contradictions

- none

### Recommended action

- none

### Notes

Sibling-repo HEAD drift after the 2026-11-22 survey date. Holds: `distillery/crates/esp/src/audio` and `distillery/design_docs/implementation_strategy/2026-11-23_esp_audio_plan.md` exist (§8 A1); `woodshed/design_docs/2026-07-11_audio_material_analysis_plan.md` exists (line 9); `woodshed/crates/hocket-project/src/export.rs` exists (§8 line 213); `distillery/Cargo.toml:12` retains `support/patches/burn-remote`. Unverifiable offline: external GitHub commits (`1046832`, `d6ce5ea`, `305f936`, `9f156d0`) and unread crates.io entries in §7.

## mere_docs/research/2026-11-25_lent_effects_brief.md

- disposition: current
- status line: "2026-11-25: brief, unreviewed. Nothing is proposed to code; no ruling is recorded." - accurate: yes
- claims checked: 7 - holds: 6, stale: 1, unverifiable: 0

### Stale claims

- Line 36 cites `components/media/player/controller.rs` in Genet for `PlaybackCommand` and `MediaSource`; in live `genet`, those types and variants live at `genet/components/media/controller/lib.rs:20-58` and `components/media/player/controller.rs` is absent.

### Contradictions

- none

### Recommended action

- fix-refs (components/media/player/controller.rs -> components/media/controller/lib.rs when the brief is next revised)

### Notes

Holds against live checkouts: `world block-guest` in `graphshell/crates/graphshell-endpoint/wit/world.wit:390`; `turnstone/Cargo.toml` and `turnstone/src/redshank_host.rs` exist; `voice_capture_available = false` in `turnstone/src/redshank_host/redshank_host_project.rs:80` and refusal comment in `turnstone/src/redshank_host/redshank_host_command.rs:10`; `woodshed/crates/woodshed-notation/Cargo.toml` and `woodshed/ports/redshank/README.md` exist; `crates/graph/ontology/application-views.md` exists in `mere`.
