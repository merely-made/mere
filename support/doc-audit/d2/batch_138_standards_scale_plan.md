# Batch 138 - standards and scale plan

Written 2026-12-22 against Mere bea6f7bcf and the sibling sources named below.

| doc | disposition | status accurate | claims | holds | stale | unverifiable |
| --- | --- | --- | --- | --- | --- | --- |
| mere_docs/implementation_strategy/2026-12-22_standards_scale_plan | current | yes | 9 | 9 | 0 | 0 |

## mere_docs/implementation_strategy/2026-12-22_standards_scale_plan.md

- disposition: current
- status line: "in progress, 2026-12-22. The baseline is taken at Mere `bea6f7bcf`." - accurate: yes
- claims checked: 9 - holds: 9, stale: 0, unverifiable: 0

### Notes

1. `QueryRows` holds strings and drops datatype and language: crates/graph/engine/src/query.rs:15-19,64-114.
2. CONSTRUCT and DESCRIBE return an error: query.rs:92-94.
3. Every reader collects all quads before the index is built: formats/parse.rs:25,33,45,57,69,111.
4. `canon.rs` sorts lines printed by `oxrdf`'s Display: formats/canon.rs:38-50.
5. Eidetic 2ee7795 `Dictionary` keeps each term in a vector and as a hash key: quadstore dictionary.rs:7-10,35-47.
6. The same revision moves each ordering's tail on insert: quadstore index.rs:301.
7. Dramatis ad0e4f4 `insigne` writes `eddsa-jcs-2022`: document/suite.rs:11. Mere verifies `eddsa-rdfc-2022`
   only: identity/proof.rs:18,125.
8. merelyllc.com 2d662c4 `content/specs.toml` has rows for JSON-LD 1.1, SPARQL 1.2 Query, SHACL and SHACL 1.2
   Core among the standards the plan lists, and none for the ones its Findings name.
9. Oxigraph `v0.5.14` holds ten commits absent from `mark-ik/0.5` at 83775129.

The baseline counts come from the W3C harness and the `mere-shacl` suite example run on the ThinkPad.

### Stale claims

- none

### Contradictions

- none

### Recommended action

- Recheck the Status line and the baseline table as S and L phases land.
