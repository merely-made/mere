# P6 identity resolution receipt, 2026-12-01

## Snapshot and command

- Mere checkout: `8749efe673fb65a502e3c6b8ae238698e097c7cd` (published upstream fast-forward).
- `Cargo.lock` SHA-256 after the run: `4A6C1BE81474F07E197BDD10BAF3979594167F1A2032A39FF462243E9FB59B47`.
- Locked Insigne supplier: Dramatis `87fb87fd6228aa4a350a6ee0b522a825cd552b0e`.
- Owned identity files were untracked task changes during the run. SHA-256:
  - `src/identity.rs`: `645EBE82BC57804FC025FB79C4D433D997BD845086C848BA93E99A4E492CCF93`
  - `src/identity/did.rs`: `4D51E2D8363BBAE7792F38D496DCF2406D8E0EF31926A6FA800E2DC069096728`
  - `src/identity/webid.rs`: `3792A9C3DB818712A2120E0A20CD4044DFF724334DF005783287A3EA8FCE2118`
  - `src/identity/tests.rs`: `91A0B0520050EBCD25B1A353361E3EA8A7F148F2B45D832F8381BE05D39BF44C`
- Command from `C:\Users\mark_\Code\repos\mere`, with `CARGO_TARGET_DIR=C:\t\cargo-targets\mere` and `CARGO_BUILD_BUILD_DIR=C:\t\cargo-targets\mere\build`:

  ```powershell
  cargo test --locked --offline --manifest-path Cargo.toml -p mere --no-default-features --features identity --lib --jobs 2 identity::tests -- --nocapture
  ```

- Result: **16 passed, 0 failed** (`93 filtered out`). No identity resolver operation performs network I/O.

## Covered behavior

- did:key uses the published W3C v0.9 vectors for Ed25519, compressed secp256k1, and compressed P-256. The returned verification-method ID follows the agreed `did#<multibase>` profile. A 128-character Insigne Reticulum identity text is refused as an unsupported DID method.
- did:key document material is derived from its immutable identifier. A substituted key or injected `alsoKnownAs` is rejected. Unsupported key-agreement authorization and malformed multibase are refused.
- did:web maps the published bare-domain, path, and encoded-port examples to HTTPS. It rejects IP literals, malformed authority/port, traversal and encoded separators, query/fragment injection, invalid DID Core `idchar` (raw `@`, `;`, non-ASCII), subject mismatch, method-controller mismatch, wrong method type, and unauthorized relationship.
- Verification-method lookup requires an absolute `${controller}#fragment` DID URL. Conflicting definitions of the same method ID are rejected; matching Multikey material and the requested relationship are accepted.
- DID documents accept absent `@context` as a plain-JSON representation or a flat fixed set containing a DID v1, DID v1.1, or CID v1 base context, optionally with the fixed Multikey v1 context. Nested/inline and unknown contexts are refused before reading security fields. The tests include root and nested method context rebinding, including a method-local context when the root has none.
- Reciprocal WebID relation uses engine-parsed Turtle/TriG in `IndexedDataset` and the caller-selected graph. It checks the exact ActivityStreams `alsoKnownAs` IRI (`https://www.w3.org/ns/activitystreams#alsoKnownAs`), WebID subject, DID object, and DID document subject/`alsoKnownAs` direction. Controls cover `owl:sameAs`, an unrelated subject, wrong graph, missing reverse link, wrong DID subject, and immutable did:key alias injection.

The WebID test fixtures are inline Turtle/TriG parsed by `crate::formats::parse`; no external fixture checkout is used. The graph query uses `IndexedDataset::quads_matching(View::Live, subject, predicate, object, graph)`.

The 16 passing cases are `did_key_resolves_from_its_insigne_encoded_identifier`, `did_key_resolves_compressed_secp256k1_and_p256_vectors`, `did_key_resolution_refuses_reticulum_identity_text`, `did_key_document_cannot_reassign_the_immutable_key`, `did_key_rejects_bad_method_ids_and_unsupported_relationships`, `did_web_maps_standard_https_document_locations`, `did_web_refuses_malformed_or_unsafe_method_paths`, `did_web_accepts_matching_host_supplied_controller_and_method`, `did_web_rejects_subject_controller_method_and_purpose_mismatches`, `did_web_rejects_wrong_method_type_and_malformed_multibase`, `resolver_rejects_relative_and_conflicting_method_definitions`, `resolver_rejects_unknown_or_inline_context_rebinding`, `webid_and_did_link_only_with_matching_subjects_and_reciprocal_also_known_as`, `webid_link_requires_exact_predicate_and_selected_graph`, `did_key_cannot_receive_an_injected_webid_alias`, and `resolver_never_fetches_or_rewrites_the_host_document`.

## Limits and references

The did:web URL is a mapping for the host to fetch. This engine check validates the supported identifier syntax, HTTPS URL construction, and returned document `id`; DNS, TLS, HTTP redirects, response processing, and network policy remain the host's responsibility. Path traversal and encoded separators that could select a different normalized path are refused. The did:web method requires an FQDN and disallows IP addresses.

Insigne decoding identifies the multicodec family and checks expected byte length/compressed encoding prefix. This receipt does not claim independent elliptic-curve point validation for the secp256k1 or P-256 bytes. A verifier that requires point validation must perform it in its cryptographic operation.

- W3C CCG, [did:key Method v0.9](https://w3c-ccg.github.io/did-key-spec/), including the three tested key-family vectors and signature method creation algorithm.
- W3C CCG, [did:web Method Specification](https://w3c-ccg.github.io/did-method-web/), URL mapping, document subject, FQDN, IP, and encoded-port rules.
- W3C, [DID Core v1.0, Also Known As](https://www.w3.org/TR/did/#also-known-as), reciprocal relationship guidance.
- W3C, [DID Core v1.0 Terms](https://www.w3.org/ns/did), exact RDF IRI for `alsoKnownAs`.
