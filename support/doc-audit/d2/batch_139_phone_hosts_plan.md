# Batch 139 - phone hosts plan

Written 2026-12-25 against the `origin/main` of each repository named below.

| doc | disposition | status accurate | claims | holds | stale | unverifiable |
| --- | --- | --- | --- | --- | --- | --- |
| mere_docs/implementation_strategy/2026-12-25_phone_hosts_plan | current | yes | 9 | 8 | 0 | 1 |

## mere_docs/implementation_strategy/2026-12-25_phone_hosts_plan.md

- disposition: current
- status line: "proposed. Nothing is built" - accurate: yes
- claims checked: 9 - holds: 8, stale: 0, unverifiable: 1

### Notes

1. Android's back end reports no safe area and only shows or hides the keyboard: winit-android 0.31.0-beta.5
   src/event_loop.rs:961-963,1031-1051.
2. iOS has `UIKeyInput` and no `UITextInput`: winit-uikit 0.31.0-beta.5 src/view.rs:328-330.
3. The Linux accessibility arm covers phones: genet components/genet-winit-host/Cargo.toml:31.
4. Local application endpoints come from `XDG_*` and `HOME`: armillary crates/ostiary/src/app_admission.rs:288-302.
5. The in-process custody host "is never a fallback": dramatis 2026-10-22_castellan_custodian_integration.md:81.
6. Mobile follows the web build: woodshed DOC_README.md:435-437, PROJECT_DESCRIPTION.md:76.
7. Domain sync crossed T-PC and Y-PC in temporary profiles: domain adoption plan, 2026-12-12 entry.
8. Frame costs were measured on O-PC on 2026-12-25 with other builds running, at 300 to 900 frames.
9. Unverifiable here: whether each phone's web view offers WebGPU, and Apple's multicast entitlement terms.

### Stale claims

- none

### Contradictions

- none

### Recommended action

- Recheck when O1 to O7 are ruled, and after P1's measurements.
