# Release log plan receipts

Run evidence for [the release log plan](../../mere_docs/implementation_strategy/2026-11-03_release_log_plan.md),
appended under dated headings (DOC_POLICY §8). Runs are on one Windows laptop unless a row says otherwise.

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

## 2026-12-23: Tor

Runs marked T-PC are on a second machine, on Linux.

| Run | Where | Result |
| --- | --- | --- |
| Hidden holder, restart and web address over live Tor | murm `crates/murm-tor/tests/live.rs` | 3 passed, 120 s |
| Publishing, holding and serving | graphshell `tests/all/release_*.rs`, T-PC | 5 passed |
| Resident library tests | graphshell `mere-resident`, T-PC | 380 passed, 4 ignored |
| Onion holder over live Tor, one attempt per page | graphshell `release_onion.rs`, T-PC | 19 of 23 passed; three failures stalled while connecting, the first was not instrumented |
| Onion holder over live Tor, pages retried | the same test, T-PC | passed, 56 s, after one refused connection |
| Connections from one client, 14 rounds, 60 s limit | T-PC | our onion 14 of 14, 2.5 to 6.4 s; DuckDuckGo's 13 of 14 |

Tor Browser 16.0.4 (release signature checked) on the laptop opened a release at
an onion holder on T-PC in 8 s, after the publisher had closed. The page showed
the gateway's statement. Captures are machine-local:
`Code/testing/mere/release-log-r9-tor-browser.png` (window; this capture method
drops the translucent statement) and `release-log-r9-tor-browser-page.png`.

## 2026-12-23: a holder on a public address

With Mark's leave, a holder on T-PC listened on that machine's public IPv6
address for about two minutes, from a throwaway test on graphshell `e67c533c`.
Chrome 159.0.8154.113, headless, on the laptop opened the release after its
publisher had closed: 200, with the gateway's statement. The tampered release
answered 404, "this gateway does not hold that page". Both machines were on one
home network. The port was then confirmed closed. Capture, machine-local:
`Code/testing/mere/release-log-r9-chrome-public.png`.

Not run: a reader on another network, a radio link.
