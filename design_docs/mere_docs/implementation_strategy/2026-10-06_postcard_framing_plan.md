# Postcard framing: one version header for stored and sent records

**Status:** in progress, 2026-10-06. H1 is landed; H2, the inventory, is next.

Carries out F3, F4 and F6 of the
[data formats brief](../../2026-10-06_data_formats_brief.md). postcard
carries no field names, so a stored or sent record without a version header
cannot change shape without breaking the bytes already written.

## Rulings carried

- **F3.** "Two formats, by job (Recommended)": postcard inside the stack,
  always behind a version header.
- **F4.** "Audit through a lane (Recommended)": every postcard record that is
  stored or sent gets a header if it lacks one, with a test that old bytes
  still load.
- **F6.** "One shared helper in Mere (Recommended)": wing-formats' header in
  one small Mere crate that Mere's crates and wing-formats both use.
- **F7.** "mere-framing (Recommended)": the helper's name, published, since
  muniment is.

## Findings (2026-10-06)

- **wing-formats has the pattern**
  (`isometry/shared/wing-formats/src/lib.rs`): an 8-byte magic and a `u16`
  version (`HEADER_LEN = 10`), `frame` to write it before the postcard
  payload, `unframe` to check and decode, and `peek` to read the version
  without decoding.
- **muniment has its own** `REDO_MAGIC = b"muniment-redo/1\n"`
  (`crates/eidetic/muniment/src/directory_backend.rs:69`).
- **postcard call sites outside tests:**
  - Mere 63: `graph-kernel` 30, `notochord` 11, `gaz` 6, `content-contract` 4,
    `muniment` 4, `chatelaine` 4, `insigne` 3, `mesquite` 1;
  - isometry 61;
  - knot 3;
  - genet's and netrender's are capture corpora used by examples.

  A name search found version or header mentions in `graph-kernel`,
  `notochord`, `muniment` and `insigne`, and none in `gaz`,
  `content-contract` or `chatelaine`. That is a hint for H2, not a finding.

## Findings (2026-12-23)

- **Mere calls postcard only in tests now.** The crates counted above left for
  other repositories, so the 63 calls no longer describe Mere.
- **The helper is in Eidetic**, at `eidetic/crates/framing`.
- **H2 has to inventory these callers outside tests:**
  - Eidetic: `crates/muniment/src/codec.rs`;
  - Dramatis: `identity/crates/notochord/src/handshake.rs` and `secure.rs`;
  - Murm: `crates/overlay/src/codec.rs`;
  - Isocosm: `crates/isonetry/src/iroh_link.rs` and `protocol.rs`,
    `shared/wing-formats/src/lib.rs`, and in `shared/isometer/crates`
    `isometer-core/src/snapshot.rs`, `isometer-lens/src/scene.rs` and
    `isometer-space/src/lift/check.rs`;
  - Knot: `crates/knot-editor/src/publish_wire.rs`.

  This was a search for direct `postcard::` calls. A record that reaches
  postcard through muniment's codec is named by its caller, so H2 has to follow
  those as well.

## Phases

### H1: the helper crate

- **A small Mere crate** with `frame(magic, version, &T)`,
  `unframe(magic, bytes)` and `peek(magic, bytes)`, as wing-formats has
  them.
- **One addition: a legacy path.** Bytes that do not start with the record's
  magic decode as unheadered version 0, so records written before H3 still
  load.
- **A documented limit:** an unheadered payload whose first 8 bytes happen to
  equal the magic would be misread as framed. Each magic is chosen to make
  that impossible for its record's leading fields, and a test pins it.

**Done when:** unit tests cover:
- round-trip;
- a version mismatch refused with its number;
- legacy unheadered bytes decoding as version 0;
- a truncated header refused;
- `peek` never decoding the payload.

**Checkpoint: the crate's name.** A new crate name is a naming decision.
Plain technical candidates go to Mark, checked against crates.io and the
naming ledger, before H1 starts.
*Answered 2026-10-06, F7:* `mere-framing`. Checked that day: free on
crates.io, unused in the tree, and the shape publishable Mere infrastructure
already takes. The claim is a real publish after H1, on Mark's word.

### H2: the inventory

- **A table of every postcard record that is stored or sent**, across Mere,
  isometry and knot: its crate, its type, stored or sent, its current header
  if any, and whether old bytes exist anywhere (on disk, in a peer's log, in
  a fixture).
- **Corpora and test-only encodings are listed and excluded.**
- **Stored JSON that F3 would put on postcard is listed as an outlier** (engine-split D175, 2026-11-15): pandect's addressable
  graph store (`addressable_graph/schema.rs`, serde_json, catalog-versioned, no per-record header) is the first. Its facets are
  `serde_json::Value` and `PersistedEdge` skips empty fields, so moving it needs typed values first; a later lane measures what
  postcard would save before anything moves. Portability rides on the RDF exports (N-Quads, JSON-LD), not the at-rest codec.

**Done when:** the table is in this plan's Findings, with each row's source
line cited.

### H3: headers where missing

- **Each record H2 finds without a header is framed by the helper**, with its
  own magic, at version 1.
- **Its test decodes bytes written before the change**, captured before the
  edit, as version 0.

**Done when:**
- every H2 row is framed or excluded with a reason;
- each framed record's old-bytes test passes;
- the owning crates' suites pass.

### H4: the existing headers join the helper

- **wing-formats and muniment's redo log move onto the helper.** Their magic
  and version bytes are kept, so their stored bytes are unchanged; a test
  shows they are byte-identical.
- **wing-formats is in isometry,** which reaches Mere through its git pins.
  So its half waits for isometry's repin onto stable (wing design record,
  ruling 621) and lands as its own isometry commit.

**Done when:** both use the helper with bytes unchanged, and their suites
pass.

## Progress

- 2026-12-23: the callers were counted again after the repositories split; H2 is
  still next and now spans five repositories.
- 2026-10-06: plan written; F3, F4 and F6 recorded in the data formats
  brief.
- 2026-10-06: H1 landed on branch `mere-framing`.
  - **The crate.** `eidetic/crates/framing`, published as `mere-framing` with
    lib name `framing`, depending on postcard and serde only.
  - **Its API.** `frame`, `unframe`, `peek` and `split` in wing-formats'
    layout, byte for byte. A test writes the expected bytes out by hand.
  - **The legacy path is its own entry point:** `split_or_legacy` and
    `unframe_or_legacy`.
    - Bytes not beginning with the magic decode as version 0.
    - A later reader refuses them as version 0, so its caller can decode
      the old shape and migrate.
    - The magic with no version after it is refused as a truncated header.
    - *Reading, not ruled:* the strict `unframe` keeps wing-formats'
      `WrongSchema` refusal. A record that may predate its header opts into
      the legacy path, since one function cannot both refuse a foreign magic
      and read magic-less bytes.
  - **Tests:** 11 pass, covering the five done-conditions plus wing-formats'
    own cases and the documented limit.
  - **Control.** With the legacy branch removed, its two tests fail.
  - **Claimed.** On Mark's word ("Publish 0.0.1 now (Recommended)"),
    `mere-framing` 0.0.1 is on crates.io, published from `13a6b49d`.
