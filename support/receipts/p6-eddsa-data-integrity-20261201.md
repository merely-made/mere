# P6 EdDSA Data Integrity verification

Mere's JSON-LD adapter was also rerun against `json-ld-api` at `fd4f7eb41f67`.
Before and after the Oxigraph change, the engine and parser passed 443 of 449
scored ToRDF cases, with 19 additional cases skipped. Both runs reported the same
six failures. Appendix B.2 caught the missing claims that this suite did not detect.
The four vector and refusal tests also passed on the original integration lock (SHA-256
`ce29170ed66ea807fd1eb73f907d5d54a6eff55bae579ee4307bdc6816a3c969`).
The `query,data-integrity` feature combination compiled for `wasm32-unknown-unknown`.
The signature check itself ran on Windows x64.

After integration with Mere `8749efe67`, both vectors and the refusal
cases passed again on its published dependency set plus the Oxigraph fix
and proof dependencies. The integrated lock SHA-256 was
`4a6c1be81474f07e197bdd10baf3979594167f1a2032a39ff462243e9fb59b47`.

The public verifier takes a secured JSON-LD document, an offline context cache
and a host-supplied controller document. The host names the expected controller.
Mere requires a single `DataIntegrityProof` with cryptosuite `eddsa-rdfc-2022`,
an authorized `assertionMethod` relationship and a public Ed25519 Multikey.
It checks the proof configuration's RDF terms, applies RDFC-1.0 and SHA-256 to
both transformations, and uses the public Ed25519 verifier in `ed25519-dalek`.

The fixtures extract the secured and unsecured documents, canonical N-Quads,
SHA-256 digests, public key, and expected signature from the two published
examples. The containing fixture JSON was reformatted. The contexts are retained
at their published URLs and pinned by SHA-256 of the LF form in the test.
The citizenship URL redirects to the CCG context. [W3C Recommendation, Appendix B.1](https://www.w3.org/TR/2025/REC-vc-di-eddsa-20250515/#representation-eddsa-rdfc-2022), [Appendix B.2](https://www.w3.org/TR/2025/REC-vc-di-eddsa-20250515/#enhanced-example-for-representation-eddsa-rdfc-2022), [Credentials v2 context](https://www.w3.org/ns/credentials/v2), [Examples v2 context](https://www.w3.org/ns/credentials/examples/v2), [Citizenship v4rc1 context](https://w3c-ccg.github.io/citizenship-vocab/contexts/citizenship-v4rc1.jsonld)

Applications should consume the authenticated canonical RDF. The proof-free JSON
is the representation used to produce it. A bounded member-removal check refuses
JSON-LD members and items that add no distinct RDF, including undefined claims.
This restriction also refuses redundant JSON representations of the same RDF.
The byte and item limits and the shared RDFC work budget are supplied by the caller.
Verification expands JSON-LD from the supplied offline context cache.

On Oxigraph `ba9a2ae3`, Appendix B.1 verified. B.2 produced the document hash
`6b281cb0b1b4bb1aaa1e9d9b2eebe5f8786bfe3635ba19541dd6df1101e25ec3`
and failed signature verification. The published hash is
`03f59e5b04ab575b1172cb684f22eede72f0e9033e0b5c67d0e2506768d6ce11`.
JSON-LD expansion retained the `Person` context and discarded the preceding
`EmployablePerson` context. The dependency regression checks that both
type-scoped contexts contribute their terms, the later term wins in lexical
order, and the contexts stay scoped to the typed node. Oxigraph
`837751299ed778877fa12c26d8f9d34be439757f` passed the regression, all
30 `oxjsonld` unit tests and doctests, and the fork's W3C JSON-LD toRDF and
streaming gates. These gates used suite commits `590f78d1` and `948d24ce`
with the fork's existing fixture exclusions. [Fork fix](https://github.com/mark-ik/oxigraph/commit/837751299ed778877fa12c26d8f9d34be439757f), [JSON-LD 1.1 expansion algorithm](https://www.w3.org/TR/json-ld11-api/#expansion-algorithm)

With that pin, the Windows x64 Mere gate passed four test functions. Both
published vectors matched their expected N-Quads, hashes, decoded signatures,
verification method and proof-free output. The computed document hashes were
`517744132ae165a5349155bef0bb0cf2258fff99dfe1dbd914b938d775a36017` for
B.1 and `03f59e5b04ab575b1172cb684f22eede72f0e9033e0b5c67d0e2506768d6ce11`
for B.2. Each proof configuration hashed to
`bea7b7acfbad0126b135104024a5f1733e705108f42d59668b05c0c50004c6b0`.
The test supplied controller documents constructed from the published public
key and method IRI with an explicit assertion relationship.

The controls refused altered claims, signatures, proof timestamps, controller
bindings or relationships, key method type, proof type, suite and purpose.
They also refused a missing offline context, a dropped nested claim alongside
valid siblings, duplicate JSON members, and exhausted byte, claim and RDFC
budgets. The run resolved `ed25519-dalek 3.0.0`, `sha2 0.11.3`, and
`bs58 0.5.1`. The retained fixtures and notice total 29,195 bytes.

Coverage is limited to a single assertion proof with the type, suite, method,
purpose, and optional `created` timestamp used by these examples. Proof sets and
chains, challenge/domain and expiration policy, other purposes and suites,
credential issuer/status/validity policy and broader VC Data Model conformance
remain open.

```powershell
$env:CARGO_TARGET_DIR = 'C:/t/cargo-targets/mere'
$env:CARGO_BUILD_BUILD_DIR = 'C:/t/cargo-targets/mere/build'
cargo test --locked --offline -p mere --features data-integrity --test data_integrity_eddsa -j 2
```
