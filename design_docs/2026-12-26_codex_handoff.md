# Handoff to Codex, 2026-12-26

**Status, 2026-12-26:** work in the Claude project "Mere" is paused because its budget is used up. This file is for a
Codex session on O-PC that has not seen those chats. Everything named here as "on main" is pushed. One piece of work,
the new JSON-LD reader, is finished but not pushed, and this file says where it is and what it still needs.

What is marked *reported* comes from the other threads' last messages. The rest was checked in the repositories today.

## Where each part stands

| Part | State | Read |
|---|---|---|
| Standards and large datasets | On Mere's main up to `ed1c6a28f` (S1 to S8, S10 to S15, L1 to L6, L8 to L17, R1). S9 lacks P-384 keys, and L7 waits for an answer. The JSON-LD reader is the next section | [plan](mere_docs/implementation_strategy/2026-12-22_standards_scale_plan.md) |
| Application experience | *Reported*: on main but for the last speed tests | [plan](mere_docs/implementation_strategy/2026-11-04_application_experience_plan.md) |
| Domain adoption | Graphshell `ef4d76cc` and the plan's `ea3ac799c` are on their mains | [plan](mere_docs/implementation_strategy/2026-11-05_domain_adoption_plan.md) |
| Phone hosts | Proposed, nothing built. *Reported*: rewritten after a review, and not reviewed again | [plan](mere_docs/implementation_strategy/2026-12-25_phone_hosts_plan.md) |

## The JSON-LD reader, not pushed

`oxjsonld` in our Oxigraph fork has its expansion written anew after W3C's algorithm. A document of a million statements
took 1.8 s instead of 2.6 s on one core of T-PC, measured before the last corrections. It also reads documents rightly
that it misread or crashed on. The standards plan does not mention this yet. It was to become S16 (the reading) and L18
(the speed).

### Where it is

- **The fork**: O-PC, `Code\worktrees\oxigraph-standards`, local branch `standards`, clean. Five commits on top of the
  pushed `79284b73` of `mark-ik/0.5`: `8dd6e4fc` (tests), `835c518b` (a relative `@vocab` or `@base`), `f9033fa5`
  (terms that another one names first), `9692b955` (the expansion) and `d652c686` (`UPSTREAM.md`).
- **Mere**: O-PC, `Code\worktrees\mere-standards`, branch `standards`, **not committed**: three corrections in
  `crates/graph/jsonld/src/{expand.rs,expand/maps.rs,context/process.rs}`, the new test
  `crates/graph/jsonld/tests/reader/`, and two lines in `SOURCE-NOTICES.md`. A copy is in
  `Code\testing\mere\standards\l18_uncommitted`.
- The same Mere files are on Y-PC in `~/Code/worktrees/mere-l17-standards`, and the same reader is in
  `~/Code/crates/oxigraph` on Y-PC and T-PC, as uncommitted files over older commits.

### What has been checked

- The fork's whole gate on T-PC ended today without a new failure: the workspace compiles, and 519, 107, 93 and 41
  tests passed with none failed, W3C's suites among them. Upstream's newest tests fail in the same 114 cases as before,
  all known. The gate ran over the code of `9692b955`.
- Mere's new test compares the reader with `mere-jsonld`, which follows the text of the algorithm. The seeds 59 to 125
  with 10,000 random cases each show no difference. The run was stopped there, short of seed 160.
- A second comparison with odder documents had only run 2,000 cases with the final code, without a difference. With
  the code before the last corrections it still found 12 and 7 differences in two runs of 90,000 cases.

### What is missing before the push

1. Mere's gate over the local fork. It has not been started. On Y-PC, some 30 minutes:
   `cd ~/Code/testing/standards; TREE=mere-l17-standards LOG=l18_ nohup bash mere_gate_y.sh > l18_mere_gate_y.out 2>&1 < /dev/null &`.
   It ends with "MERE GATE END". It runs clippy, wasm32, all tests, each crate by itself, and W3C's 28 counts, which
   must not go down.
2. The random texts of L17 over the new reader, since L17 cuts files for it: the test `items::pieces_say_what` in
   `crates/graph/engine/src/dataset/load/pieces`, with `PROPTEST_CASES` and `SEED`.
3. The fork's push, from its worktree: `git push origin <full commit id>:refs/heads/mark-ik/0.5`. **Every fresh build
   of the family takes that branch at once**, so it comes after 1 and 2. The branch is merged into and never rebased.
4. A full `cargo update` in Mere, its tests over exactly that set, then Mere's commit and push.
5. The records: S16 and L18 in the standards plan with their findings, a section in the
   [receipts](archive_docs/receipts/2026-12-22_standards_scale_plan_receipts.md), and loading times in the
   [indexed dataset brief](mere_docs/technical_architecture/2026-11-09_indexed_dataset_brief.md), §1, beside those of
   L17. The times have to be measured again with the final reader.

The records have to say what changes for a document. What stands under a key that the context doesn't know is no longer
read, as the algorithm says. A relative `@vocab` or `@base` without a base address is an error, where statements used to
be missing silently. The commit message of `9692b955` has the full list.

### Tools

The scripts are in `Code\testing\mere\standards\tools` on O-PC, outside of git, and in `~/Code/testing/standards` on
Y-PC and T-PC. `sync_to.sh` sends Mere's changed files to a machine, `ox_sync.sh` the fork's, `y_commit.sh` commits on
Y-PC with the hooks, and `land.sh` pushes that commit from O-PC. `l18/edit/make.py` made `expansion.rs` from parts. From
now on it is easier to edit the file itself. `HANDOFF.md` beside the tools is out of date.

## Questions that Mark has not answered

None of these is decided. The recommendations are ours.

From the standards plan, with the evidence under
[Questions for Mark](mere_docs/implementation_strategy/2026-12-22_standards_scale_plan.md#questions-for-mark). We
recommended yes to each:

1. Question 3: an index on disk. 10 million statements load for 5.7 s each time now, and must fit in memory.
2. Question 11: `mere query` may ask servers that a person names with a flag.
3. Question 13: Turnstone's kept validations use ShEx too.
4. Question 8: Dramatis reads P-384 keys.
5. Question 9: W3C's three signature contexts (4.5 KB) are downloaded into Mere.

Questions 5, 7, 10, 12 and 14 of that plan are open too, and were not put to him in the chat.

From the other work:

6. Which key signs the applications' checks (domain adoption, M2)?
7. Phones: does Woodshed's web build run inside each phone application?
8. Phones: does the phone application hold its own key, and never the root key?
9. Which phones does he have?
10. Do all builds on O-PC pause for the last speed tests, or is Firefox's speed recorded as unproven? The thread
    recommended the pause. Firefox missed its targets on both Linux machines that were tried.

## What is left in the other work

All *reported*, not checked:

- **Application experience**: Firefox with 500 pages and the typing speed, both on O-PC while nothing builds there, then
  their numbers in the plan, then the last worktrees and the build folder. A run may still be set to start by itself on
  O-PC. Today I found no scheduled task and no waiting script for it, but I only looked for their names.
- **Domain adoption**: build the applications again with the newest Graphshell. Narrow the check of the whole store,
  16 MB, for Turnstone's sessions, Hocket's projects and Knot's documents. Refuse unregistered domains once the checks
  are signed and approved (question 6). An interface for project recovery. **Copy Djinn's store before a new Djinn first
  runs.**
- **Phone hosts**: answers to 7 to 9, and to O1 to O7 in the plan.

## Machines

- O-PC: the coordinator asked for no builds there until the speed tests have run (question 10). Editing, git and ssh are
  fine. Mark prefers an idle Linux machine to waiting.
- T-PC: Mark and other sessions work there. Its disk is 98 % full, with 25 GB free.
- Y-PC: two cores and 8 GB. X-PC: idle, four cores and 4 GB, without Rust, but it runs programs built on T-PC.
- Nothing of the standards work is running on any of them.

## Clean-up that is left

All of this belongs to the standards work. T-PC comes first, because of its disk.

- **T-PC**: `~/Code/targets/{oxigraph-standards,mere-standards,l14-check}` (5.9 GB). The first is of use until the fork
  is pushed. Then the scripts, programs and files in `~/Code/testing/standards`, and the worktrees
  `{eidetic,inker,graphshell,mere}-standards`.
- **O-PC**, landed and clean: the worktrees `mere-l16`, `mere-l17` and `eidetic-standards`. After the push also
  `oxigraph-standards` with its target `C:\t\cargo-targets\oxigraph-standards`, and `mere-standards`.
- **Y-PC**: the worktrees `mere-l16-standards`, `mere-signed-standards`, `graphshell-standards`, `turnstone-standards`,
  `merelyllc-standards`, `eidetic-standards`, `oxigraph-l6` and `oxigraph-l18` with their targets, and
  `~/Code/testing/standards/load_files` (12 GB). `turnstone-standards` holds a small uncommitted change that Turnstone's
  main may have by now. `mere-l17-standards` is needed for the gate.
- **Y-PC, `~/Code/worktrees/mere-standards`**: a safety check refused the removal of seven old test files in it, and
  Mark was told that this folder is his to delete. Leave it to him.
- **X-PC**: `~/Code/testing/standards`, one program and two small files.
- The outputs of the runs on T-PC and Y-PC are evidence. Copy the small ones to `Code\testing\mere\standards` on O-PC
  before the folders go.

Other worktrees and targets on these machines belong to other sessions.

## Rules that are easy to miss

The rules are in `~/.agents/AGENTS.md`, `Code\AGENTS.md` and each repository's `DOC_POLICY.md`. Beyond them:

- Downloads: Mark approved six test suites and the first 250 MB of dblp, and they are there. Any other needs his yes.
- The engine opens no connection. A host sends each request after a grant (the standards plan's invariants).
- Mere hashes the text that the fork writes for a rule, so that text must not change without a ruling.
- Hooks and tests of the whole workspace turn on every feature, so they don't show that a crate fails to compile by
  itself. Woodshed takes `mere` without `query`, and `alone_y.sh` checks that. It is part of the gate above.
- On merelyllc.com only the standards list on the roadmap page was approved for changes.
