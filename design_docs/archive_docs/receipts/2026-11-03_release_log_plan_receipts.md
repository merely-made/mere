# Release log plan receipts

Run evidence for [the release log plan](../../mere_docs/implementation_strategy/2026-11-03_release_log_plan.md),
appended under dated headings (DOC_POLICY §8). All runs on one Windows laptop.

## 2026-12-22: wave 6

| Run | Where | Result |
| --- | --- | --- |
| Acceptance gate over iroh and Reticulum, loopback | murm `crates/holder/tests/gate.rs` | 2 passed, 16 s |
| Holder and resolver suites | murm `murm-holder`, `murm-resolve` | 31 passed |
| Hidden holder over live I2P | murm `7814f05` | passed, 216 s |
| Hidden holder over live Tor | `murm-tor`, not on main | passed, 77 s |
| Web address over live Tor | `murm-tor`, not on main | passed, 26 s |
| Relay-only endpoint | murm `a68c694` | 2 passed |
| Named folder and clip | gemot `crates/site-model/tests/named.rs` | 8 passed |
| Gateway serving and refusals | graphshell `release-gateway` | 3 passed |
| Resident library tests | graphshell `mere-resident` | 374 passed, 3 ignored |
| Resident publishes, holds and serves | graphshell `tests/all/release_*.rs` | passed |

Chrome 159.0.8154.113, headless, opened a release at a loopback gateway after
the publisher had closed. The page and its links rendered, with the gateway's
statement and the evidence link beneath. A tampered release at the same gateway
answered "this gateway does not hold that page". The capture is machine-local:
`Code/testing/mere/release-log-r9-chrome.png`.

Not run: several physical machines, a radio link, a holder on a public address,
Tor Browser.
