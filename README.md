# Mere

Mere is an experimental Rust library for working with linked data in a
personal or shared graph. Connections in the graph carry claims (such as "this
paper cites that paper") together with who asserted the claim, which source
edition supplied it, and whether it was later withdrawn.

Suppose a library catalog names Ada as the author of a paper while the
publisher credits both Ada and Grace. An application over Mere keeps both
accounts, queries which sources credit Grace, and reads or writes the graph in
standard RDF formats such as JSON-LD, Turtle, N-Quads, and TriG.

## Workspace

| Area | Package | Role |
| --- | --- | --- |
| `crates/graph/engine` | `mere` | Core linked-data graph engine, profiles, declared lenses, rule evaluator, and optional SPARQL query/update ([API](crates/graph/engine/src/lib.rs)) |
| `crates/graph/jsonld` | `mere-jsonld` | JSON-LD expansion, compaction, flattening, framing, and RDF serialization with caller-supplied contexts |
| `crates/graph/ontology` | `mere-ontology` | Vocabulary packs, lens resolution, and predicate axes |
| `crates/graph/rdfc` | `mere-rdfc` | RDF Dataset Canonicalization (RDFC-1.0) |
| `crates/graph/shacl` | `mere-shacl` | SHACL shape validation over Mere graphs |
| `crates/graph/shapes` | `mere-shapes` | What the checks against SHACL and ShEx shapes share |
| `crates/graph/shex` | `mere-shex` | ShEx shape validation over Mere graphs |
| `crates/graph/test-surface` | `mere-test-surface` | Shared graph test fixtures and assertions |
| `crates/graph/test-suites` | `mere-test-suites` | Finds the W3C test suites, which are in [paredros](https://github.com/merely-made/paredros) |
| `crates/domain/` | `mere-records`, `mere-facts`, `mere-projects` | Immutable domain records, biographical facts, and Git-backed project draft references |
| `crates/system/` | `catchment`, `mere-checkout`, `pandect` | Local staging, Git checkout draft capture/recovery, and graph sessions / page claims |

Storage primitives (`muniment`, `periplus`, `quadstore`, `stickleback`) live in
[Eidetic](https://github.com/merely-made/eidetic); the host toolkit and
`mere-cli` live in [Graphshell](https://github.com/merely-made/graphshell); the
browser lives in [Turnstone](https://github.com/merely-made/turnstone).

## Try a provenance query

The included [`paper-authors.trig`](crates/graph/engine/examples/fixtures/paper-authors.trig)
fixture records both author credits and the organizations that asserted them.
Run the terminal inspector with [`paper-authors.rq`](crates/graph/engine/examples/fixtures/paper-authors.rq):

```sh
sample=crates/graph/engine/examples/fixtures
cargo run -p mere --features query --example inspect -- \
  "$sample/paper-authors.trig" --query "$(cat "$sample/paper-authors.rq")"
```

```text
query (3 rows): author | namedBy
  Ada | Library catalog
  Ada | Publisher
  Grace | Publisher
```

Across devices, Graphshell's [`mere-cli`](https://github.com/merely-made/graphshell/tree/main/host/ports/mere-cli)
evaluates the same query remotely (`mere serve` on the owner's device,
`mere query --invite paper.invite --query "$sample/paper-authors.rq"` on the
reader's device over iroh, I2P, or Reticulum), returning only the result rows.
In Turnstone, **Save source and keep** captures page claims tied to a specific
page edition, and **Co-op** shares live attributed edits between peers.

## Build and development

```sh
cargo test --workspace
cargo test -p mere --features query
```

`Cargo.lock` is recorded per commit in git notes (`house resolved show <commit>`);
see [`.cargo/config.toml.example`](.cargo/config.toml.example) for sibling
checkout redirects and [`design_docs/DOC_README.md`](design_docs/DOC_README.md)
for active plans and stack doctrine. Enable commit hooks with `prek install`
and run `prek run --all-files`.

## License

[MPL-2.0](LICENSE).

---

*This readme is periodically refreshed with an automated workflow. I edit as needed but take it with a grain of salt!*
