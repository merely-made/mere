# Standards and scale plan receipts

Run evidence for the [standards and scale plan](../../mere_docs/implementation_strategy/2026-12-22_standards_scale_plan.md).
Raw logs stay on the ThinkPad (T-PC) under `Code/testing/standards/`.

Suites, all plain clones under `Code/crates`: `rdf-tests` `3cbb83bd6d32`, `json-ld-api` `fd4f7eb41f67`,
`data-shapes` `e79670afeeff`, `rdf-canon` `5ffaaa1`.

## 2026-12-22: baseline

Mere `bea6f7bcf`, Oxigraph fork `837751299e`, Linux x86_64, debug build.

```text
W3C_SUITES_DIR=<Code/crates> W3C_VERBOSE=1 MERE_DATA_SHAPES_DIR=<Code/crates>/data-shapes \
  cargo test -p mere --features query --test w3c_conformance -- --include-ignored --nocapture
```

The plan's baseline table is this run plus the `mere-shacl` example `shacl_core_suite` over the SHACL suites.

## 2026-12-23: S4, and four operations of S5

The same command over the change, on the same machine and the same fork revision: 14 of 14 test functions pass.
The run prints 76 rows. Against the baseline eight moved, and the 92 failures it names are the same ones:

| Row | Layer | Before (pass / fail / skip) | After |
|---|---|---|---|
| SPARQL 1.1 update evaluation | engine, indexed | 0 / 0 / 94 | 94 / 0 / 0 |
| SPARQL 1.2 update evaluation | engine, indexed | 0 / 0 / 3 | 3 / 0 / 0 |
| JSON-LD expand | engine | 0 / 0 / 389 | 380 / 0 / 9 |
| JSON-LD compact | engine | 0 / 0 / 247 | 245 / 0 / 2 |
| JSON-LD flatten | engine | 0 / 0 / 58 | 55 / 0 / 3 |
| JSON-LD fromRdf | engine | 0 / 0 / 54 | 53 / 0 / 1 |

Controls:

- With an empty change set, 32 of the 94 SPARQL 1.1 update tests and none of the 3 SPARQL 1.2 ones pass.
- `mere-jsonld`'s own runner compares statements and not only text: 842 documents compacted and expanded
  again, 344 datasets serialized and read back, and 334 toRdf tests answered over our expansion. All kept their
  statements, apart from the exceptions the test names.

```text
W3C_SUITES_DIR=<Code/crates> cargo test -p mere-jsonld -- --include-ignored --nocapture
cargo test -p pandect --test sparql_update
```

`sparql_update` applies two updates to a real session, compares the refreshed dataset with the computed one,
then undoes, redoes and reopens it (3 of 3 tests).
