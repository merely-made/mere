# SHACL 1.0 SPARQL validation through Mere

On 2026-11-30 the Windows x64 build passed the official SPARQL and Core manifests through
`mere_shacl::validate`, using the live view and the default data graph. Both runs used the W3C
`data-shapes` checkout `e79670afeeff120e9b3671f3be0913f2055f1f74`. Its 2017 tests tree
is `57ca544debba0dca11306266ee43116a848d2290`, identical to the tree used for the earlier
Core result. [W3C test suite](https://w3c.github.io/data-shapes/data-shapes-test-suite/)

| Gate | Previous pin `b9ff1550` | Published supplier `a845b19e` |
| --- | ---: | ---: |
| Core conformance flags and report graphs | 98/98 each | 98/98 each |
| SPARQL expected outcome, including required failures | 8/22 | 22/22 |
| SPARQL report-graph isomorphism | 0/15 | 15/15 |
| SPARQL required validation failures | 1/7 | 7/7 |

The harness traverses the manifest. For the seven expected failures it records the error returned
by the validator. Harness errors and panics have separate outcomes. The proposed
`component/nodeValidator-001.ttl` is absent from the manifest and was run separately.
Its outcome and report graph both matched.

Rudof parses custom ASK and SELECT constraints and applies their bindings within the query
algebra. Mere presents the selected data graph and the caller's shapes graph to the evaluator.
A direct result carries the exact RDF node that declared its constraint.
[SHACL pre-binding semantics](https://www.w3.org/TR/shacl/#pre-binding)

The consumer used Mere parent `7cba32092ae170cc787dc798ffb925023955a201` and the supplier
revision `a845b19e36c7d80fdfbbd8ba95be56e1086696a5`. The accepted lock has 665 packages
and SHA-256 `5b1161c84718e928cbe9a810e0697c1a2c95da4555895eeae300205fa0071b1b`.
The change updates the eight Rudof source entries and enables the existing `spargebra`
dependency in two of them.

## Reproduce

Restore the recorded lock for the Mere commit. With `$suite` pointing to
`data-shapes-test-suite/tests`, these commands run the consumer gates.

```powershell
cargo test --locked -p mere-shacl --lib
cargo run --locked -p mere-shacl --example shacl_core_suite -- "$suite/core"
cargo run --locked -p mere-shacl --example shacl_core_suite -- --sparql "$suite/sparql"
cargo run --locked -p mere-shacl --example shacl_core_suite -- --sparql "$suite/sparql" --supplement component/nodeValidator-001.ttl
```

All 16 consumer library tests passed. They cover named, union and historical reads, restriction
by FROM and FROM NAMED, exact blank-node focus and shape identity, an anonymous matcher joining
a path to a triple, literal text containing `$PATH`, distinct source constraints, and an unused
validator attempting to rebind a parameter. A compiled custom component was serialized, reloaded
and checked against matching and nonmatching values. The supplier's minimal SPARQL feature
passed 73 library tests, including the text-only adapter control.

Raw before and after TSVs and build logs are under
`Code/testing/engine-split/shacl-sparql-1`. The final run uses `core-pin.tsv`, `sparql-pin.tsv`,
`supplement-pin.tsv` and `pin-controls.log`.
