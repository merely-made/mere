# SPARQL 1.2 RL evaluation

Suite checkout `data-shapes` at `e79670afeeff120e9b3671f3be0913f2055f1f74`,
under `shacl12-test-suite/tests/sparql-rl`. The harness checks the suite files
against that revision and follows each manifest's `mf:entries` list. The two
`eval2` link-path entries both point to `link-1-path.srl` and its data and result
at this pin. Each entry is scored as supplied by its manifest.

```powershell
$env:CARGO_TARGET_DIR = 'C:/t/cargo-targets/mere'
$env:CARGO_BUILD_BUILD_DIR = 'C:/t/cargo-targets/mere/build'
cargo test --locked --offline -p mere --features query --test w3c_conformance -j 2 rules_eval -- --include-ignored --nocapture
```

Windows MSVC, `rustc 1.100.0 (0ef1bc386 2026-11-09)`. The first candidate
was based on Mere `1a92a17106a3f5cc44d0819d030ca0ddea161aeb` with the evaluator
and loader in the working tree. Cargo lock SHA-256
`d3a724109b823515d2fb0d61e6f491cf9d569ca852bd1f0f579a572da6c0bdf6`.
The locked dependencies included Eidetic `32587260` and Oxigraph `ba9a2ae3`.

## Initial run

The first run scored 49/75, with 46/66 in `eval`, 0/4 in `eval2`, and 3/5 in
`examples`. Four of the five focused controls passed. There were 16 expression
admission failures and nine false dependency-cycle refusals. The `eval-group-12`
output was missing this quad.

```diff
- <http://example/a> <http://example/partsWeight> "8"^^<http://www.w3.org/2001/XMLSchema#integer>
```

The SPARQL parser wrapped body fragments with an outer projection. At the rule
fragment boundary this hid expressions and removed `?w`, a key bound outside
the group in `eval-group-12`. The loader now unwraps that projection before
stratification and evaluation. The BASE and NOW control had also failed at
expression admission.

## Corrected run and repeat

The corrected candidate passed all 75 cases on the same Mere base, Cargo lock,
and Data Shapes pin. Running the same Windows test executable again returned
the same totals and five passing focused controls.

| Manifest | Cases passed | Quad differences |
| --- | ---: | ---: |
| `eval` | 66 / 66 | 0 |
| `eval2` | 4 / 4 | 0 |
| `examples` | 5 / 5 | 0 |
| Total | 75 / 75 | 0 |

The manifest gate compares inference graphs by RDF dataset isomorphism. The
engine also keeps independent rule supports for a conclusion that overlaps a
held assertion. The focused controls verified the following behavior.

- Two independent routes support one conclusion. The withdrawn and named-graph
  routes contribute zero supports in the held default graph.
- Overlapping RDF reifiers retain separate assertion and author quads in their
  supports, with the authored rule IRI attached to each support.
- Re-admitting the same blank-node-head rule re-creates the same conclusions
  with the same premise bindings for that fixed input.
- A wrong digest and an exhausted fixed-point pass limit leave the previous
  complete materialization readable under its own key.
- Relative `IRI()` resolves against the admitted base. `NOW()` returns one
  value across the rules of an evaluation.
