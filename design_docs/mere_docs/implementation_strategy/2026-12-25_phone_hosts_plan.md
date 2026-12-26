# Phone hosts: Woodshed on Android and iOS

**Status (2026-12-25):** proposed. Nothing is built, and [O1 to O7](#open-questions)
are not ruled. Split out of
[application experience N2](2026-11-04_application_experience_plan.md#n2-portable-surfaces-across-hosts)
at Mark's word. Reviewed the same day and rewritten from the review.

**For:** Woodshed as an installed application on an Android phone and an iPhone.
It shows the same tune as the desktop and web hosts, offers the same permitted
action, keeps its music in the person's mere, and works offline. The parts below
Woodshed serve any family application.

**Not here:** Djinn as a phone application; store listings; background audio; a
tablet layout; the web build itself, which
`woodshed/design_docs/2026-11-03_genet_host_cross_platform_plan.md` owns.

Receipts go to
`archive_docs/receipts/2026-12-25_phone_hosts_plan_receipts.md`, never into
this plan (DOC_POLICY §8).

## Decisions

- **D1, the phone gates have their own plan (2026-12-25):** Mark: "it may move
  to its own plan and have a fable high agent review." The phone halves of N2's
  gates 1 and 2, and its gate 3, are done here and nowhere else.

  Links: area applications · draws on application-experience D1 · plans phone-hosts · summary the phone gates of application experience N2 have their own plan

What already governs this work:

- A device that runs no Djinn, such as a phone, embeds the resident, and working
  state follows the person there
  ([domain adoption D1 and D2](2026-11-05_domain_adoption_plan.md#decisions)).
- "Mobile is a shell around the web build", and it "is not a current delivery
  target" (`woodshed/design_docs/DOC_README.md`,
  `woodshed/design_docs/PROJECT_DESCRIPTION.md`).
- The root key stays on the first machine. Each machine signs with its own key,
  under a permission that ends unless renewed, and is removed by list
  (`dramatis/design_docs/2026-12-24_machine_joining_plan.md`, D2, D4, D6, D14).
- An application without custody has its "identity pending, never a fallback key"
  (repository plan D12, quoted in
  `dramatis/design_docs/2026-12-24_identity_without_djinn_plan.md`).

## The shape (proposed, O1)

One application package per platform, holding two parts in one process:

- **The view.** Woodshed's web build in the system web view. `cambium-web`
  already gives it touch, real text fields and an accessibility tree.
- **The keeper.** A native Rust library holding the embedded resident, custody
  and sync, with no screen of its own.

They speak the application protocol Woodshed's desktop uses with a resident,
carried over the web view's message channel in place of a local socket. Audio
stays in the web build unless P1's measurements rule it out.

The alternative is Woodshed's desktop host ported to each phone. It would draw
without a browser engine, and it would need these built first:

| Needed by the native route | Read in source |
|---|---|
| Text entry on Android: the back end shows the keyboard but receives only key events | `winit-android` 0.31.0-beta.5 `src/event_loop.rs` |
| Safe areas on Android: always reported as zero | the same file, `safe_area` |
| Full text entry on iOS: `UIKeyInput` only, without `UITextInput` | `winit-uikit` 0.31.0-beta.5 `src/view.rs` |
| Accessibility on both: Android and iOS fall into the Linux arm today | `genet/components/genet-winit-host/Cargo.toml` |
| Interpreted guests on iOS, which allows an application no compiled guest code | guest runtime plan P6 |
| A drawing fallback on Android: only Vulkan is enabled | `netrender/netrender/Cargo.toml` |

The web view supplies all six. Its risks are drawing speed and audio delay, and
P1 measures both before anything else depends on them.

## Findings, 2026-12-25

Read in source on each repository's `main`. No phone target has been compiled.

- **Web Woodshed is not finished.** `woodshed-web` has the shared views and
  playback. It keeps no practice and records nothing.
- **Drawing speed depends on WebGPU.** With 500 pages on the canvas on O-PC, a
  frame cost about 8 to 11 ms of processor time on WebGPU and 110 to 137 ms on
  WebGL2, in both Chrome and Firefox. Woodshed's views are much smaller. Whether
  each phone's web view offers WebGPU to an application was not established;
  Safari on iOS 26 and Chrome on Android do.
- **The embedded resident is the desktop's.** `mere-resident` links Djinn, a
  Gemini server, file dialogs and process control unconditionally
  (`graphshell/host/ports/mere-resident/Cargo.toml`). It unlocks through a
  desktop prompt or terminal, and the application reaches it over a local socket
  (`armillary/crates/ostiary/src/app_admission.rs`). Several libraries work out
  their own folders from `HOME`, `XDG_*` or `LOCALAPPDATA`.
- **There is no production custody inside an application.**
  `in-process-custody` is for tests, "and is never a fallback"
  (`dramatis/design_docs/2026-10-22_castellan_custodian_integration.md`). iOS
  does not let an application start its own second process. Two designs bear on
  this: the identity-without-Djinn plan's keeper over the system's key store,
  whose questions are open, and the padlock profile's reserved slots for
  hardware keys (`dramatis/design_docs/2026-11-14_padlock_profile.md`, § 3.7).
- **Sync has crossed two machines in temporary profiles,** T-PC and Y-PC. The
  music domain has not, and neither has the installed fleet.
- **Finding a nearby device is not free on iOS.** The pairing plan records that
  local discovery on macOS needs a signed application declaring it, and dialling
  a known address does not
  (`graphshell/design_docs/graphshell_docs/implementation_strategy/2026-10-28_device_pairing_plan.md`, D2).
  Multicast on iOS also needs an entitlement Apple grants on request.
- **Approving a domain's validator** is done with `djinn --approve-domain`. A
  phone has no such command.
- **Tools.** The workstation has no Android tools or Rust phone targets. The M4
  iMac did not answer on 2026-12-25, so its Xcode was not checked.

## Boundaries

- **Woodshed** owns the web build, its phone layout, and both packages.
- **Cambium** owns what `cambium-web` needs in a web view: insets, the keyboard's
  inset, the back gesture, and suspend and resume.
- **Graphshell** owns the embeddable resident and the message channel's protocol.
- **Armillary** owns the transport seam that lets the protocol leave its socket.
- **Dramatis** owns custody inside an application, and joining.
- **Mere** owns the domain contract, and any store path it now works out itself.
- **Turnstone** owns the passage the tune is opened from ([O2](#open-questions)).

Application code does not branch on the operating system for anything the others
own.

## Phases

### P1. The web build in each phone's web view

- Package Woodshed's current web build for Android and iOS.
- Handle rotation, safe areas, the keyboard's inset, the back gesture, and
  suspend and resume.
- Measure frame time on the stage and chart, the drawing back end offered, and
  the delay from touch to sound.

Done when, on one named phone of each kind:
- the stage, chart and transport can be used by finger, and with TalkBack or
  VoiceOver;
- typed text lands in its field with the keyboard open and the field visible;
- the view returns after suspend, rotation and a lost drawing context;
- the receipt gives the phone, system and web view versions, back end, frame
  times and sound delay. Those numbers go to Mark, who confirms or changes O1.

### P2. The embeddable resident

- Give `mere-resident` a composition without the desktop parts. The caller
  supplies its folders, its transport and its prompts.
- Let its owner approve a validator through that prompt.
- Carry the application protocol over the web view's channel.

Done when it builds for both phones; Woodshed's desktop embedding uses the same
composition and its tests pass; and a test host opens, writes and reopens the
`music` domain over the channel with no socket, process or environment variable.

Needs: nothing here. O3 decides what it may unlock with.

### P3. Custody inside an application

- Settle O3 and O4 in Dramatis, with a threat statement for a phone. This
  amends the "never a fallback" rule, so it is Mark's ruling and not this plan's.
- Implement `ResidentCustody` for it, with the sealing key in the phone's
  hardware store.
- Write the custody checks as one suite that any `ResidentCustody` must pass.

Done when:
- Mark has approved the design;
- the suite passes on both phones and for the desktop custodian;
- the application's files, copied to another device or restored from a backup,
  do not open;
- a locked phone, a changed passcode and a reinstall each give the outcome the
  design states.

Needs P2.

### P4. Practice kept by the web build

- Woodshed's storage and sync move out of the `woodshed-genet` binary into a
  library the desktop, web and phone builds share.
- File choosing, sharing and the microphone go through one interface.
- Lay out the stage, chart and transport for a phone held either way.

Done when both phones open a Set, play it, record a take, and reopen both after
the system has ended the application; a call and a pulled headphone stop
playback cleanly; and Woodshed's desktop and web tests pass.

Needs P1, P2 and P3.

### P5. The four-host tune (N2 gate 1)

N2's fixture: open a Woodshed tune from a passage, show its chart revision and
provenance, invoke one permitted action, and return to the passage.

Done when Android and iOS each show the same resource identity, revision and
source as the desktop and web runs; the action writes the same chart revision;
the reading position returns, including after a suspend midway; and the tune
itself is worked by touch and by screen reader through its labels and actions.
Record the host and platform for each result. A link someone
shared, tapped on the phone, opens the same place.

Needs P1 and O2.

### P6. The person's music, offline (N2 gate 3)

- Join the phone to the persona as the machine joining plan has it.
- Receive the admitted `music` replica.
- Sync while the application is open. Show when it last synced, and promise
  nothing in the background.

Done when, on one named phone with no other family application installed:
- the tune arrives, the network goes off, and it opens after a cold start;
- one permitted offline edit reaches the desktop on reconnect, and a competing
  desktop edit is offered as a choice, as Woodshed's W6 does;
- reconnecting works after each suspend, not only the first;
- the phone is removed, and other machines then refuse it;
- the receipt records the carrier, the reachability path, and how the two found
  each other.

Needs P3, P4, machine joining J3, J5 and J8, and a signed `music` validator.

### P7. A peer's tune on a phone (N2 gate 2)

Done when each phone repeats N2 gate 2 against a tune another machine owns:
disconnect, re-admission, and a stale and a revoked intent that leave the
owner's state intact and get a clear response.

Needs P5 and N2 gate 2's desktop-browser result.

## Open questions

- **O1. A web view, or the desktop host ported?** Recommended: the web view. It
  agrees with Woodshed's direction and avoids the six items in the table. The
  cost is depending on each phone's browser engine for drawing and sound.
- **O2. Where does the passage live on a phone?** N2's runs opened the tune from
  Turnstone's Blocks window. Recommended: Turnstone's web blocks page, in the
  phone's own browser, opening the installed Woodshed by link. Otherwise
  Woodshed hosts the passage itself.
- **O3. May an application hold custody itself on a phone?** Recommended: yes,
  on phones only, with a machine key in the hardware store and never the root.
  Android could keep a separate process instead; iOS cannot.
- **O4. What unlocks it, and may a persona begin on a phone?** Recommended: the
  phone's own lock, and joining only.
- **O5. Which phones and oldest systems?** The done-conditions need one named
  Android phone and one named iPhone.
- **O6. Which Apple account?** An iPhone build must be signed. Nearby discovery
  may need an entitlement that Apple grants on request.
- **O7. When?** Woodshed's documents put mobile after the web release. Splitting
  this plan out does not change that order. Say if it should.

## Progress

- **2026-12-25.** Drafted as a native port. An independent review found that this
  went against Woodshed's stated direction, that custody designs and rules
  already existed, and that phone text entry and the resident needed building.
  Its main claims were checked in source, and the plan was rewritten.
