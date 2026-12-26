# Application experience plan receipts

## 2026-11-05 — Graphshell follower edit with a hidden writer

Built the full Graphshell WebAssembly product with the standalone locked
workspace, from Mere `0c46d0c73` (fix `8131e527a`). The repinned workspace
uses p2mere 0.9 and Eidetic `5182e4e2`. Both prepared extension packages
contained the same `graphshell_web_bg.wasm`, SHA-256
`ca4b8a96f3bb9321ed8105cefba8cbd63cbd139856bf33e6829919f5a7b7670a`.

The [headed harness](../../../ports/graphshell/web/extension/qualify-hidden-writer.py)
installed the unpacked extension into a disposable profile in each actual
browser on macOS 26.5.1 arm64. The two views used the browser's extension
origin, real Web Locks, BroadcastChannel and IndexedDB. The follower used
Panes → Document tools → Add an object. After submission the harness waited
for a matching acknowledgement before inspecting the writer.

| Browser | Writer at admission and acknowledgement | Follower reread | Fresh process, same profile |
| --- | --- | --- | --- |
| Chrome 156.0.8078.80 | Hidden throughout; one admission and one acknowledgement | Exactly one saved object | Exactly one saved object |
| Firefox 159.0.1 | Hidden throughout; one admission and one acknowledgement | Exactly one saved object | Exactly one saved object |

Both replies were admitted. Raw receipts and screenshots: `Code/testing/mere/
graphshell-hidden-writer-20261105/20261105T233459Z/` (Chrome and Firefox
subdirectories). The headed scenario covers adding an object. Metadata
edits, stale refusals and handover with in-flight edits retain library or
transport smoke coverage.

On the merged source, the locked Fleece and graph-kernel library runs
passed 20 and 535 tests; Graphshell passed 330 with seven ignored.
The writer-handover transport smoke passed.


## 2026-11-05 — Title, tags and stale edits with a hidden writer

Chrome 156.0.8078.80 and Firefox 159.0.1 passed the title and tag edit and the
stale object refusal in their installed unpacked extensions. The packages
and Wasm hash match the preceding receipt. The follower selected the saved
object, entered a new title and two tags, and used **Send changes**. Its
refresh notification was held for one commit so a second submission from
the same form would still carry the previous title and tags. Both requests
used the same session, epoch and member.

In both browsers the writer stayed hidden through both replies. It admitted
the first edit once and refused the second because the object had changed.
The follower reread the accepted title, and a fresh process reopened the
same extension profile with that title and both tags. The stale draft
did not replace either field.

Raw receipts and screenshots are under
`Code/testing/mere/graphshell-hidden-writer-20261105/`, in
`metadata-run1/chrome/` and `metadata-run2/firefox/`.


## 2026-11-05 — Handover during a queued edit

The [headed handover harness](../../../ports/graphshell/web/extension/qualify_handover.py)
ran the same packages in Chrome 156.0.8078.80 and Firefox 159.0.1.
A native IndexedDB transaction in the follower held the overlapping store
scope with a read pump. The harness observed the hidden writer start a real
save, with the write pending behind that transaction, before it clicked
**Edit here** in the follower. The writer refused the handover as busy and
kept the sole exclusive Web Lock. The waiting handover request was canceled.

Releasing the transaction let the writer commit and acknowledge one edit.
The next **Edit here** transferred the sole lock to the follower. The old
writer reloaded as a hidden follower and displayed the same single saved
object when shown. Showing it did not move the lock. A fresh browser
process reopened the same profile with exactly one saved object.

Raw receipts and screenshots are under
`Code/testing/mere/graphshell-handover-20261105/`, in
`20261106T005455Z/chrome/` and `20261106T005538Z/firefox/`.
The harness controls the overlap without replacing IndexedDB or the
application save path. This scenario covers voluntary handover.

## 2026-11-10 — N2 Woodshed on desktop and web

Rebuilt the N2 fixture at Mere `fe7c4905168e90e578895bcdb6c6e811492c70de`
with Rust 1.99.1. The published fixture commit `942d8a6c478d5fa04b632bd12eb15df6e466af14`
has identical source and dependency files. The native Graphshell Blocks window
and headed Chrome 152
with WebGPU ran on Intel macOS 15.8.1. Both used the same signed component
built from Woodshed `c9b461da0c846e3a08a237d70acc7a16eb03de4e` and the
[shared passage scenario](../../../ports/graphshell/web/scenarios/woodshed_passage_return.scn).

Before approval, the passage refused to open the tune. After approval, both
hosts opened `graphshell:fixture/woodshed-tune` from the Bridge passage in
Rehearsal notes, showed the guest example and passage as provenance, and ran
**Write notation**. Both rendered the chart and selected a chart event. The
source fingerprint changed from `19910c964cbf8bd1` to `8b0d3ab47ae1b581` on
both hosts. **Return to passage** restored focus to the originating link.
Pressing Enter opened the same edited chart in the current session.

Native approval used the window's review control. The web run used the
existing browser approval harness. The browser refusal control made zero
guest calls. The approved browser run made ten guest calls with zero
refusals or errors.

Raw receipts, screenshots, guarded build logs and frozen inputs are under
`Code/output/mere-n2-woodshed/published/`. Android and iOS device evidence
is pending. Live peer access and offline reopen have separate gates.

## 2026-12-22 — B2 page links in Chrome and Firefox

Built the Turnstone Graphshell web port in release mode from Turnstone
`c451f6b0` plus the page-links change, which landed as `1951f2cf`. Both packages held the same
`graphshell_web_bg.wasm`, SHA-256
`e9b7364b253aa3f4bfc4b5f615bb02578c3a530789105a9b0faf990c912ef1d3`. Runs were
headed on Windows 11 with a new profile and a local test site.

`qualify-page-links.mjs` passed its 20 checks in Chrome 159.0.8154.113 (toolbar
button) and Firefox 162.0.2 (context menu). The page had two links to one
address, a base address, combining characters, a hidden part, form fields, a
frame and a link to an excluded site.

- Three link occurrences on two addresses, each with its own surrounding text.
  The excluded site's link was withheld.
- Typed, hidden and framed text was absent, and each omission was counted.
- After a browser restart with the site shut down, the same links and contexts
  reopened. A second view read them. The site received no further request.
- The page's text was found in the browser's stores before forgetting and was
  absent after it. The canvas cleared.

`qualify-refusals.mjs` covered the refusals:

- Firefox refused a private window's page, gave the reason and stored nothing.
  Declining the page-text permission left no access. Accepting it turned page
  text on, and stopping gave the access back.
- Chrome refused a clipboard write while the workspace was in the background.

The Firefox refusal run failed once and then passed three times in a row. In the
failed run the page was waiting on the permission prompt, and the script did not
see the prompt open. The cause was not established. Chrome's private window and
permission prompt were not exercised, and the Chrome clipboard check called the
browser's clipboard directly, not **Copy link**.

The eight native page-link tests and the extension Node smokes passed, except
`smoke-native-host.mjs`, which was not run.

Screenshots and results are under `Code/testing/turnstone/page-links/`.

## 2026-12-22 — B3 Gemini pages in Chrome and Firefox

Built the Turnstone Graphshell web port in release mode from `1951f2cf` plus the
Gemini and link-evidence change, which landed as `f3e27c5a` after moving onto a
newer main. The moved version passed a compile check and the commit checks; the
browser runs were not repeated on it. Both packages held the same
`graphshell_web_bg.wasm`, SHA-256
`46a5fbb748e4c3221fd323b4de7cc5b5d2b3b8ef65dc8cf630baaeb88f232df0`. Runs were
headed on Windows 11 with a new profile, a local Gemini site, one gateway that
always failed and one real `smolweb-gateway`.

`qualify-smolweb.mjs` passed its 14 checks in Chrome 159.0.8154.113 and Firefox
162.0.2:

- With the bundled list nothing was requested and the reason was shown. A
  gateway without HTTPS was refused.
- A page was read once, past the failing gateway. A link in it, a site's
  question and a search worked. The search sent only the words typed.
- A private question, a certificate request and a missing page each gave their
  reason. A stopped read did not come back when its answer arrived late.
- After a restart with the site and gateways shut down, the page reopened and
  showed its route.

`qualify-page-links.mjs`, now 25 checks, passed in Chrome and five times in a
row in Firefox. It adds hover, Tab and a page that rewrites a link every
millisecond. Two earlier Firefox runs failed to read the page. The script closed
the tab right after choosing the menu item; it now waits for the read, and the
failure has not returned.

On WebGPU, the idle Firefox workspace was black in 10 of 24 screenshots, and
the real window went black too. On WebGL2 it was steady in 24 of 24, and Chrome
was steady on WebGPU. The cause inside Firefox was not established. The Firefox
package now starts on WebGL2, and `?render_backend=webgpu` overrides it.

The 15 native Gemini and page-link tests, the six gateway tests and the
extension Node smokes passed, except `smoke-native-host.mjs`, which was not run.

Screenshots and results are under `Code/testing/turnstone/smolweb/` and
`Code/testing/turnstone/page-links/`.

## 2026-12-22 — S2 signed clips in Chrome and Firefox

Built the Turnstone Graphshell web port in release mode from `966cc7d2` plus
the signed-clip change, which landed as `bf2e3c2e` after moving onto a newer
main. The moved version passed a compile check, 87 native tests and the commit
checks; the browser runs were not repeated on it. Both packages held the same
`graphshell_web_bg.wasm`, SHA-256
`05a51a670edc15a5284f48114f152f883b905e2527e607745cfb32a9660cecad`. The clip page's
`clip_page_bg.wasm` was
`283907cd6e03991db223b14edec6c6efdc99dc186fab911144cf7e77d330b7a0`. Runs were
headed on Windows 11 with a new profile and two local static hosts.

`qualify-signed-clips.mjs` passed its 13 checks in Chrome 159.0.8154.113 and
Firefox 162.0.2:

- An ordinary page checked and showed a clip. A script inside the clip stayed
  text, and the address did not reach the host.
- A file with one changed byte was refused in the page and in the extension.
- With the first host gone, a second host supplied the clip. The inspector
  named the host that failed.
- A second history from the same key was refused.
- After a restart with both hosts shut down, the clip reopened with no request.

The clips came from the `sign_test_clip` example, not from the Turnstone app.
The share command has a native test that writes a file and opens it by its link.
`qualify-smolweb.mjs` passed again in both browsers, as did the extension Node
smokes except `smoke-native-host.mjs`, which was not run.

Screenshots and results are under `Code/testing/turnstone/signed-clips/`.

## 2026-12-22 — S2 signed clips in the running Turnstone app

Ran `scenarios/run_signed_clip.mjs` on Windows 11 with a debug `authoring`
build of the change that landed as `ca7821d0`. Afterwards only formatting and the
build without `authoring` changed; the native clip, browsing and command tests
then passed (215, 8 ignored). The run used a throwaway profile, a resident with
a fixture custodian, and a static site on loopback.

- The app opened a page, clipped a passage into a research note, signed it, and
  wrote the clip file and link.
- A second app profile opened that link and showed the clip with its source and
  key. It asked the host for the clip file and nothing else.
- After one byte of the file was changed, a third profile showed "This clip
  can't be opened" and the reason.

The clip held only the heading "Compost". Corrected on 2026-12-23: this was first
recorded as a fault in selecting text on a 2x display. The scripted drag had missed
the page, so nothing was selected and the whole page was clipped. Repeated with the
drag on the paragraph, on the same display, it selected and clipped "Mind the bins".
The run writes the link to a file, not the clipboard.

The first runs showed that clips had never been signed in the app: the profile
unlocks after startup, and research-note clips had no signing attached.

Screenshots and logs are under `Code/testing/turnstone/signed-clips/app-111215/`.

## 2026-12-22 — S2 shared folders and the online check

On Windows 11, with Turnstone's debug `authoring` build and the release
extension build of the same tree:

- `run_signed_clip.mjs` passed all five steps in the running app: share a clip,
  open it, refuse a changed file, share a folder, open the folder. The shared
  links were found online before they were copied. An earlier run stopped at the
  refusal step when the graphics driver reported a lost device.
- `qualify-signed-clips.mjs` passed its 16 checks in headed Chrome and in
  Firefox, now including a folder opened by the plain page and by the extension.
  The shell's exit code for Chrome was 1 because the profile folder was still
  locked when the script deleted it, after the checks had passed.
- Graphshell's capture and signed-link tests passed (33, 1 ignored).

The folder in the browser runs came from the `sign_test_clip` example.

Results are under `Code/testing/turnstone/signed-clips/`: `chromium-214628` and
`firefox-214819`. The app run, `app-204638`, was deleted by mistake on 2026-12-23
while clearing old runs. The same five steps passed again in `app-033912`.

## 2026-12-23 — S3 links for named people and live links

On Windows 11, Turnstone's debug `authoring` build with a throwaway profile, a
resident and a fixture custodian for each of three test people.

- `run_signed_clip.mjs` passed ten steps. Two people saved key cards. A folder
  shared with one of them opened for that person, and the other was told it was
  not for them.
- `run_live_link.mjs` passed. The owner sealed a live graph invitation to one
  guest. An uninvited person was refused, the guest joined and saw the graph, and
  the graph left the guest's screen when the owner ended access. After a restart
  the guest could not get back in.
- The co-op step first failed because Dramatis now needs a device name and
  Turnstone had no setting for one. Settings now has it.
- The app's sharing, identity, co-op, command and settings tests passed (309,
  5 ignored). The guest's words for ended access were changed after the live link
  run and have a test of their own.

Results: `Code/testing/turnstone/signed-clips/app-033912` and
`Code/testing/turnstone/2026-12-23-checks/live-link-040903`.

## 2026-12-23 — Browser companion: chosen sites, page data, Gopher and this computer

Headed Chrome 159 and Firefox 162 on Windows 11, with the release extension
build. The page link and signed clip runs used the build before the arrow font
fix in Inker `b920041e`; the others used the build with it.

- **Page links** (30 checks, both browsers) now include the page's JSON-LD.
- **Every time** passed in Firefox: other pages were not read before asking, a
  page was kept on load and again after a change, and Stop returned the
  permission. Nothing from a private window was stored. In Chrome this has a Node
  smoke only, because the run cannot answer Chrome's permission prompt.
- **Gemini and Gopher** (17 checks, both browsers) passed through a local gateway
  and sites: a menu, a link with a space in it, a search, and reopening with the
  site gone.
- **This computer** (5 checks, both browsers): Djinn read a public Gemini page and
  refused a loopback address. A link for the test person opened, and one for
  someone else stayed shut with the reason. With Djinn stopped, a new read said
  the service was not running, and the open folder stayed on screen.
- **Signed clips** passed again (16 checks, both browsers).
- The port's capture, page link, clip and smolweb tests passed (73, 2 ignored).

Typing in the address field with a page open took about 0.1 s a letter in
Firefox, and up to 0.4 s with a long page. A profile in Chrome found over half
of that time in hashing the page's fonts on every frame.

Results are under `Code/testing/turnstone/2026-12-23-checks/`.

## 2026-12-23 — Signing a clip from the extension, and holding for own devices

Headed Chrome and Firefox on Windows 11, release extension build, a test Djinn.

- **Page links** (30 checks) and **signed clips** (16 checks) passed in both
  browsers on the first build with signing.
- **This computer** (8 checks) passed whole in Firefox: a public page, a refused
  loopback address, links from a friend, words from a page signed and kept,
  Turnstone opening the signed file, and, with Djinn stopped, the reason beside the
  words.
- **In Chrome** the same steps passed on that first build except the last, where
  nothing showed why the words were not signed. After the fix, a shortened run
  passed: signing, keeping and the reason. It left out the links from a friend and
  Turnstone opening the file, because Turnstone's window stalled under load in
  every full run (`device-chromium-090704` to `-094506`).
- **Turnstone** kept an opened clip and reopened it with its site gone
  (`signed-clips/app-061337`, eleven steps).
- **Murm holder** (17 tests, 4 new): an own device may bring a log nobody listed
  and a stranger may not; the size and count limits hold; brought logs outlive a
  restart; each can be put down.
- Kennedy and TLGS each answered a search.

Results are under `Code/testing/turnstone/2026-12-23-checks/`:
`links-chromium-071600`, `links-firefox-071636`, `clips-chromium-071739`,
`clips-firefox-071825`, `device-chromium-070239`, `device-firefox-091313` and
`sign-only-chromium-095023`.

## 2026-12-23 — Keeping a clip on another own computer

Headed Chrome and Firefox on Windows 11, release extension build, test Djinns.

- **Keeping** (3 checks, both browsers): an open clip was kept on a paired
  computer, and a browser that never had it opened it from there with its site gone
  (`kept-chromium-203545`, `kept-firefox-203831`).
- **This computer** (9 checks, both browsers) passed whole, in Chrome too, with
  signing (`device-chromium-204926`, `device-firefox-204112`).
- On the build before it, page links (30 checks), signed clips (16) and Gemini,
  Gopher and search (17) passed in both browsers, with no gateway in the bundled list
  (`links-*-1604*`, `links-*-1605*`, `clips-*-1702*`, `clips-*-1705*`,
  `smolweb-*-1659*`, `smolweb-*-1700*`).

Results are under `Code/testing/turnstone/2026-12-23-checks/`.

## 2026-12-24 — Gemini pages through a friend's Djinn

Headed Chrome 159 and Firefox 162 on Windows 11, release extension build. The
friend's computer was a test Djinn; its relay and the Gemini site ran on the same
laptop, so no run has crossed two networks yet.

- **Seven checks passed in both browsers** (`friend-chromium-080649`,
  `friend-firefox-080708`): a request without a name refused, the request saved, a
  wrong file and a changed permission refused, a page read by a browser with no
  Djinn, a page of half a megabyte, a read refused after withdrawal without the
  site being asked, and every page drawn.
- **Found on the way:** one block of text longer than about 16,000 characters in
  Firefox, or 100,000 in either browser, stopped the extension from drawing until
  the window was reloaded. The first runs passed without noticing, because they read
  the page's text and not its picture. Cambium now sends only the letters near the
  view (`5ae78e30`, `01afa0ab`), and the check fails when a page is not drawn.
- **Djinn's tests:** reading until withdrawn, the limit for each minute, a changed
  permission, and starting again after a restart. One older test in the same crate,
  `the_route_adapter_takes_the_lifecycle_and_shows_the_route`, failed before this
  work too.

Results are under `Code/testing/turnstone/2026-12-24-checks/`.

## 2026-12-24 — Micron pages in the extension

Headed Chrome 159 and Firefox 162 on Windows 11, release extension build from the
working tree committed as Turnstone `ef739801`. The gateway and a Retinue NomadNet node
with two pages ran on the same laptop.

- **Nineteen checks passed in both browsers** (`smolweb-chromium-173038`,
  `smolweb-firefox-173155`): the seventeen for Gemini, Gopher and search, and two for
  Micron. A page opened and its link led to the next one, and it reopened with the
  node and gateway stopped, with the inspector saying Reticulum encrypted it.
- **Gateway test:** a page, refused paths, a page over the size limit, an unknown
  node, and a gateway with no Reticulum connection. A new node answers nobody until it has made its network
  stamp, which took seconds on a busy laptop, so the test asks again until it does.
- **Through Djinn:** a debug build with `reticulum_address` set read the page, and
  the nine earlier checks for this computer passed, in both browsers
  (`device-chromium-175247`, `device-firefox-175627`).
- **The rest of the browser checks** passed on the same build: refusals
  (`refusals-chromium-174214`, `refusals-firefox-174219`) and clips kept on another
  computer (`kept-chromium-180113`, `kept-firefox-180236`).
- **Not run:** a public Reticulum network, and stock NomadNet.

Results are under `Code/testing/turnstone/2026-12-24-checks/`.

## 2026-12-25 — Speed and black areas

Release extension build on the Windows laptop (Ryzen 9 7940HS, Radeon 780M). The
load was the plan's: 10,000 visits, 500 pages, 1,000 pairs, live capture, page
reading, panning, dragging and opening. All 500 pages were drawn.

| Run | 95 in 100 frames | 99 in 100 | Refreshes missed | Input shown, p95 | Result |
| --- | --- | --- | --- | --- | --- |
| Target, at 60 Hz | 1.1 refreshes | 2 | under 1% | 50 ms | |
| Chrome 159, no builds (`full-chromium-224151`) | 0.83 | 1.10 | 0.36% | 30 ms | pass |

- **Firefox 162, WebGL2:** fails on this laptop, on X-PC and on Y-PC
  (`firefox-X-PC`, `firefox-Y-PC`). WebGL2 was about eleven times slower than WebGPU
  in both browsers.
- **Firefox 162, WebGPU, while builds ran:** two runs failed, with 23% and 8.5% of
  refreshes missed. Neither settles it, because the laptop was busy.
- **Y-PC, WebGPU:** the run did not finish on its 2013 Intel graphics.
- **Black areas in Firefox:** six of 24 idle pictures before the fix (18 to 98%
  black), none of 24 after it (`idle-check-*`).

Results are under `Code/testing/turnstone/2026-12-24-checks/` and `2026-12-25-checks/`.

## 2026-12-25 — Which Djinn the extension uses

Headed Chrome and Firefox, release extension build, test Djinn built from the commit
that became Graphshell `25260bb73`. The whole check for this computer passed
(`device-chromium-212447`, `device-firefox-213004`), with three new steps: the panel
says Djinn is not running, then that it is running on the named computer and reads
nothing yet, then that it reads pages.

## 2026-12-25 — A tune owned by another computer

Turnstone `78ee6167`, Graphshell `06f5a618c`. Chrome 159 and Firefox 162 ran on the
Windows laptop. The owner, `c4_webrtc_host --endpoint woodshed-tune`, ran on Y-PC
(Fedora). The carrier was a WebRTC data channel over UDP between two addresses on the
same home network. The offer and answer went through an SSH tunnel.

- **Four runs passed**, one of each kind in each browser:
  - writing notation (`chromium-owner-Y-PC-write-tune-221754`,
    `firefox-owner-Y-PC-write-tune-222212`);
  - the owner writing first, then an ask for the old revision
    (`chromium-owner-Y-PC-late-tune-222009`, `firefox-owner-Y-PC-late-tune-222110`).
- Every run also disconnected, reconnected at the same revision, and had an ask
  refused after the owner withdrew permission. The owner's tune kept its revision
  and fingerprint each time, and the page said "Stale" or "session authority was
  revoked".
- **Found on the way:** the page could go on showing the old tune after a late ask,
  when news of the change arrived while it waited for the answer. Graphshell
  `06f5a618c` follows that news once the answer is in.
- **Did not connect:** Firefox on Y-PC to an owner on the Windows laptop. The laptop's
  firewall refuses incoming connections by default and has no rule for the test host.
  That is the likely cause, not a confirmed one.
- The two earlier Firefox runs with no result had not waited for the owner to start.

Results are under `Code/testing/turnstone/2026-12-25-live-tune/`.
