# SPARQL 1.2 RL rule-pack admission

The admission suite uses W3C Data Shapes commit
`e79670afeeff120e9b3671f3be0913f2055f1f74`, suite tree
`459b7eb2b0d673e58234c716db9d4a97864c76f5`, and the listed entries in
`shacl12-test-suite/tests/sparql-rl/{syntax,wellformed,stratification}/manifest.ttl`.
It checks the suite directory against that commit before running. The pinned
manifests contain 212 syntax, 59 well-formedness and 21 stratification entries.
[W3C suite README](https://github.com/w3c/data-shapes/blob/e79670afeeff120e9b3671f3be0913f2055f1f74/shacl12-test-suite/tests/sparql-rl/README.md)

At baseline Mere `1a92a17106a3f5cc44d0819d030ca0ddea161aeb`, profile loading
retained the selected rule-set IRIs and emitted a pending-interpretation diagnostic.
All 292 manifest entries were ungraded.

The gate calls the production syntax, scope and full admission entry points. A
negative case counts only when its refusal occurs at the manifest's specified
stage.

| Manifest | Before | After | Failed | Skipped |
| --- | ---: | ---: | ---: | ---: |
| Syntax | 212 ungraded | 212/212 | 0 | 0 |
| Well-formedness | 59 ungraded | 59/59 | 0 | 0 |
| Stratification | 21 ungraded | 21/21 | 0 | 0 |

The Windows x64 run passed all four test functions. The three controls compare
normalized digests across equivalent spellings and fresh parser-generated
identifiers, reject an unbound head and a closed self-dependency, enforce a
caller-supplied rule count, and admit a canonical local pack with its declaring
pin. The same local pack is refused with a wrong digest or unsupported revision.

The syntax gate includes the draft's generalized subject terms in `DATA`.
Full admission refuses these terms because the RDF 1.2 store requires IRI or
blank-node subjects. The parser checks the syntax of rule text imports. Packs
declare dependencies through the pack resolver before admission. [SPARQL 1.2 RL Working Draft](https://www.w3.org/TR/2026/WD-sparql12-rl-20261126/)

```powershell
$env:CARGO_TARGET_DIR = 'C:/t/cargo-targets/mere'
$env:CARGO_BUILD_BUILD_DIR = 'C:/t/cargo-targets/mere/build'
$env:MERE_DATA_SHAPES_DIR = 'C:/Users/mark_/Code/crates/data-shapes'
cargo test --locked --offline -p mere --features query --test sparql_rl_admission -j 2 -- --include-ignored --nocapture
```
