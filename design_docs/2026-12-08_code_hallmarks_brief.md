# Testable Code Hallmarks Across the Stack

**Date:** 2026-12-08
**Status:** ruled 2026-12-08 (`code-hallmarks D1` to `code-hallmarks D4`). Companion to [doctrine.md](doctrine.md), the [data-oriented doctrine brief](2026-07-02_data_oriented_doctrine_brief.md), and the [data formats brief](2026-10-06_data_formats_brief.md). Rollout and done-conditions live in the [code hallmarks plan](mere_docs/implementation_strategy/2026-12-08_code_hallmarks_plan.md), which succeeds the completed [house-style plan](archive_docs/2026-12-08/2026-10-30_house_style_plan.md).

## 1. Purpose and Policy Fit

The stack already holds a patron style (`house-style D5`: `rust-analyzer`'s style guide plus TigerStyle's explicit bounds and units-last naming such as `latency_ms_max`), an initial shared lint baseline (`house-style D6`), a 600-line physical file ceiling (`stack.7`), representational and format disciplines, and local hook enforcement through `eidetic/crates/house` (`house-style D11`).

Further code conventions belong in the stack only when they obey one meta-rule:

1. **Each check backs an existing commitment** in [doctrine.md](doctrine.md) or the two data briefs rather than importing a parallel style vocabulary.
2. **Shared configuration is generated or verified by `house` (`--check`)** across root and nested workspaces so hand-copied tables cannot drift.
3. **Existing debt sits in reasoned exception tables that fail when stale**, ratcheting inventories strictly downward.
4. **Every static or runtime gate proves itself against a deliberate-violation (negative) control**, demonstrating that a broken invariant fails the gate.

### What Was Measured and Rejected

Measuring 9,158 owned `.rs` files across 11 repositories (`mere`, `eidetic`, `graphshell`, `turnstone`, `isocosm`, `woodshed`, `dramatis`, `murm`, `retinue`, `wgpu-cue`, `wgpu-scry`) on 2026-12-08 ruled out three commonly proposed generic rules:

- **Arbitrary `lib.rs`/`mod.rs` (80-line) and directory fan-out (12-file) caps:** 240 module roots exceed 80 lines and 161 directories exceed 12 `.rs` files because `stack.1` keeps components as modules in their parent crate rather than inflating standalone crates, and small single-module crates legitimately hold their implementation in `lib.rs`.
- **Blanket `clippy::pedantic`:** floods arena index conversions (`usize` and `u32` table keys), DSP kernels, and graphics math with cast and naming churn that obscures load-bearing contract warnings.
- **Standalone junk-drawer filename linters:** `utils.rs`, `helpers.rs`, `common.rs`, `misc.rs`, and `free_fns.rs` appear in only 7 of 9,158 files (`rust-analyzer`'s base style already discourages `util` modules).

---

## 2. Manifest, Visibility, and Format Hygiene (`stack.7`, `code-hallmarks D3`)

Measuring all 25 Rust repositories (335 workspace member packages) on 2026-12-08 showed three forms of drift in hand-copied `[workspace.lints]` blocks:

- Two root workspaces (`rtc/Cargo.toml` and `wgpu-cue/Cargo.toml`) omit D6's `[workspace.lints]` table.
- Nested standalone workspaces inside a repository (`eidetic/crates/house/Cargo.toml`, `eidetic/crates/line-ceiling/Cargo.toml`) carry partial tables (omitting `unsafe_code = "warn"` or duplicating `[lints.clippy]`).
- Seventeen of 335 member packages inside workspaces that declare `[workspace.lints]` omit `[lints] workspace = true` (including `distillery/crates/distillery/Cargo.toml`, `distillery/crates/mesh/Cargo.toml`, `genet/components/genet-compositor/Cargo.toml`, `genet/components/genet-host-api/Cargo.toml`, `genet/components/genet-render-host/Cargo.toml`, and `genet/ports/ortet/Cargo.toml`).

Meanwhile, across all 26 repositories, `dbg!` occurs in **0** owned `.rs` files and `todo!`/`unimplemented!` occurs in **3** (`rtc/rtc-dtls/src/flight/flight4.rs`, `genet/components/media/backends/gstreamer/media_stream_source.rs`, and `genet/components/media/audio/render_thread.rs`).

### Shared Workspace Lint Baseline

`house` verifies that every root and nested workspace manifest declares the canonical lint set and that every member package inherits `lints.workspace = true` (with reasoned, stale-failing exceptions where a guest or probe target requires divergence). The five lints added by `code-hallmarks D3` start at `"warn"` during cohort cleanup and tighten to `"deny"` per repository once clean:

```toml
# Illustrative Cargo.toml workspace baseline (code-hallmarks D3; warn first, deny once clean)
[workspace.lints.rust]
unsafe_code = "warn"
unreachable_pub = "warn"          # stack.7: a 600-line split widens zero visibility
unsafe_op_in_unsafe_fn = "warn"   # keeps every unsafe operation inside its own SAFETY block

[workspace.lints.clippy]
all = "warn"
missing_errors_doc = "warn"
missing_panics_doc = "warn"
missing_safety_doc = "warn"
undocumented_unsafe_blocks = "warn"
too_many_lines = "warn"
dbg_macro = "warn"
todo = "warn"
unimplemented = "warn"
```

### Authored Data and Datasheet Check

Completing §4 of the [data formats brief](2026-10-06_data_formats_brief.md), `house` checks at pre-commit and in full-tree local gates that pack and config directories hold zero hand-authored JSON files and that tracked TOML datasheets carry Livery-shaped provenance (`schema`, owner and consumer, `status`, and `[sources.*]`, modeled on `genet/components/livery/properties.toml`).

---

## 3. Purity Along the Stack's Anatomy (`stack.3`, `stack.6`, `stack.8`, `stack.9`)

Rather than inventing synthetic crate tiers, mechanical boundaries follow the roles already established in `stack.3`, `stack.6`, `stack.8`, and `stack.9`:

| Role in Doctrine | Representative Crates | Testable Code Hallmark |
| :--- | :--- | :--- |
| **Data root, presentation contracts, proof verifiers, sans-IO & sim cores** (`stack.3`, `stack.9`) | `eidetic` stores, `graphshell` contract crates, `mere` graph cores, `dramatis` proof verifiers, `pelt-core`, `isocosm` (`cosmograph`, `mesocosm`), `woodshed` DSP | **Explicit capability suppliers:** crate-level `clippy.toml` bans ambient `Instant::now`, `SystemTime::now`, `std::fs`, `std::env`, and unbounded `std::sync::mpsc::channel` (`allow-unwrap-in-tests = true`, `allow-expect-in-tests = true`). Clocks, seeds, storage, and bounded queues enter as explicit arguments or traits. |
| **Producers & native boundary adapters** (`stack.3`, `stack.6`, `stack.8`) | `wgpu-scry`, `wgpu-graft`, `wgpu-weld`, `wgpu-cue`, `genet`, radio and audio device adapters in `retinue` and `woodshed` | **Move-only RAII custody & tagged fallback:** native and GPU handles live inside move-only wrappers whose `Drop` owns teardown; single-operation `unsafe` blocks state `// SAFETY:` invariants; transfer fallback (such as `PreferGpu` yielding CPU frames) tags each frame explicitly. |
| **Hosts & frames** (`surfaces.2`, `stack.8`) | `turnstone`, `cambium-desktop`, `isocosm` host, `cleromancy`, `woodshed` ports (`hocket`, `redshank`, `ringdown`), `eidetic/crates/house` | **Single-owner shell, clock, and GPU device:** owns mutable shell state, OS clocks, and the `wgpu::Device`, joining background work completion before retiring resources that work can touch. |

```toml
# Illustrative clippy.toml for sans-IO, store, contract, simulation, and DSP cores
allow-unwrap-in-tests = true
allow-expect-in-tests = true
disallowed-methods = [
    { path = "std::time::Instant::now", reason = "pass an explicit clock or timestamp from the host (stack.3)" },
    { path = "std::time::SystemTime::now", reason = "pass an explicit clock or timestamp from the host (stack.3)" },
    { path = "std::env::var", reason = "pass parsed configuration from the host (stack.3)" },
    { path = "std::env::var_os", reason = "pass parsed configuration from the host (stack.3)" },
    { path = "std::sync::mpsc::channel", reason = "use a bounded channel with configured capacity (stack.8)" },
]
disallowed-types = [
    { path = "std::fs::File", reason = "pass storage or IO handles from the supplier (stack.3)" },
]
```

---

## 4. Table, Delta, Telemetry, and Codec Laws

Every domain model and wire boundary across the stack repeats the `kind / in / out / data` and format discipline ([data-oriented doctrine brief](2026-07-02_data_oriented_doctrine_brief.md), [data formats brief](2026-10-06_data_formats_brief.md), [postcard framing plan](mere_docs/implementation_strategy/2026-10-06_postcard_framing_plan.md)):

1. **Derived-state parity:** rebuilding `out` reverse indexes or downstream projections from authoritative `in` tables produces the exact same canonical state digest as folding the delta log from empty (`hash(fold_deltas(empty, log)) == hash(rebuild_from(in_tables))`).
2. **Boundary `postcard` capture/replay:** every delta stream (`GraphDelta`, `DomMutation`, scene ops, simulation asks) supports versioned `postcard` capture at its boundary so a failing frame, layout pass, or tick reduces to a headless replay test.
3. **Four-integer arena telemetry:** every arena or table exposes a lightweight stats read returning per-kind row counts, per-kind byte sizes (`len * size_of`), deltas per turn/frame, and dirty-set size per propagation ([data-oriented doctrine brief](2026-07-02_data_oriented_doctrine_brief.md) §6.3).
4. **Header-checked `postcard` and canonical `cbor-core`:** internal `postcard` readers check the raw magic and version header before positional decode; trust-boundary `cbor-core` readers enforce deterministic encoding (`encode(decode(bytes)) == bytes`) and reject trailing or non-canonical bytes cleanly.

---

## 5. Four-Outcome Seam Matrices and Negative Controls (`stack.2`, `stack.8`)

`stack.8` requires callers to distinguish **refusal**, **failure**, **cancellation**, and **success**, and forbids retry or fallback from turning missing authority or structurally invalid input into accepted work.

- **Four-outcome seam tests:** every capability, admission, or transfer boundary (`dramatis` grant checks, `surfaces.3` manifest contribution verification, `wgpu-cue` transfer routes, `stickleback` and `murm` peer operation admission, bounded background task submission) carries unit or integration tests exercising all four outcomes and asserting that callers receive distinct typed variants.
- **Deliberate-violation (negative) controls:** every static hook, custody check, determinism proof, zero-allocation DSP check, and GPU transfer-route gate runs paired with a planted broken case (for example, a stale reference, an expired grant, a hidden allocation, or a header-corrupt frame) verifying that the gate fails when the invariant breaks.

---

## 6. Wing Budgets as Units-Last Settings and Local Workload Records

Following `house-style D5` units-last naming and `stack.8` user-configurable limits (`fps_max`, `queue_frames_max`, `latency_ms_max`, `floor_gb`), runtime health is tracked through four domain invariants emitted as versioned JSON records (`house-remote-v1` discipline in `eidetic/crates/house/README.md`) stored locally under `Code/testing/<repo>/` within the 100 MB task cap:

| Wing / Subsystem | Hard Invariant Gate | Recorded Workload Metric (`Code/testing/<repo>/`) |
| :--- | :--- | :--- |
| **Cambium / Turnstone / Cue** | `idle_wakeups_per_s == 0` when state, inputs, and animations are quiescent; offscreen readback matches expected pixel markers | `cold_first_pixel_ms`, `frame_submit_ms_p50`, `frame_submit_ms_p99`, `idle_rss_bytes` |
| **Isocosm / Cosmograph** | Bit-identical `state-witness` digest across Windows, macOS, and Linux (`x86_64` and `aarch64`) after `N` seeded ticks | `tick_ms_p50`, `tick_ms_p99`, and `snapshot_bytes` across configured population brackets |
| **Woodshed / Hocket / Redshank / Ringdown** | `callback_alloc_count == 0` under a test allocator guard across the real-time DSP callback path | `callback_quantum_pct_max` at configured sample rates and buffer sizes; `loop_phase_drift_samples` over $10^6$ frames |
| **Mere / Eidetic / Murm / Retinue** | Commutative/idempotent peer op convergence and swappable carrier conformance under loss, reorder, and MTU fragmentation | Four-integer table stats + `query_ms_p95` at 10k / 100k / 1M facts; `wire_bytes_total` and `round_trips` per converged delta batch |
