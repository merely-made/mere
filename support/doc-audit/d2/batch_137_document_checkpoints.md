# Batch 137 - document checkpoints

Written 2026-12-12 against Mere 670848dd5 and the sibling sources named below.

| doc | disposition | status accurate | claims | holds | stale | unverifiable |
| --- | --- | --- | --- | --- | --- | --- |
| mere_docs/implementation_strategy/2026-12-12_document_checkpoints_plan | current | yes | 8 | 8 | 0 | 0 |

## mere_docs/implementation_strategy/2026-12-12_document_checkpoints_plan.md

- disposition: current
- status line: "Plan. D1–D22 ruled; implementation and qualification open." - accurate: yes
- claims checked: 8 - holds: 8, stale: 0, unverifiable: 0

### Notes

2026-12-13: D5–D22 extend the plan. The eight checks below describe the
existing implementation, not v2 or the new capture and release policies. Rechecked the identity dependency in
Eidetic retention.rs:51-59 and the distinction between identifying and
reconstructing a graph revision in Pandect graph_session_pin.rs:206-228. The
fifth round also checked Knot's catalog operations.rs:56-112, Eidetic's
retention.rs quota refusals and manifest.rs:101-110 version default, and
Stickleback's four epoch holds in epoch_retention.rs:37-48. These are
dependencies of the rulings, not evidence of completed behavior.

1. Pandect graph revision fields: graph_session_pin.rs:93-98.
2. GraphCodicil scope and redaction: graph_codicil.rs:64-71,151-182.
3. Eidetic 9c85293 direct member verification: bundle.rs:151-180.
4. Plain resolver rejects sealed members: manifest.rs:259-276.
5. Content-derived manifest identity and storage key: payload.rs:40-55 and manifest.rs:206-211.
6. Knot fb233fe file observation distinct from vault write and retention: knot-sync sync.rs:116-169,840-863.
7. Knot has an independent format writer: knot-document writer.rs:464,546-581.
8. Turnstone 71a82677 local suffix test omits Markdown: knot_authoring/is_knot_address.rs:4-9.

The D16 feasibility finding covers the two dataset serializers in
crates/graph/engine/src/formats/serialize.rs and the independent comparison
described in Findings. Full checkpoint round trips remain open.

### Stale claims

- none

### Contradictions

- none

### Recommended action

- Qualify proposed behavior under P1 through P5. These checks cover current source, not implementation of the plan.
