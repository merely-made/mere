# Data Integrity fixtures

Every example here is W3C's, published with its Recommendations of 15 May 2025:

- `eddsa-*.json` and `proof-sets-and-chains.json`: [Data Integrity EdDSA Cryptosuites v1.0](https://www.w3.org/TR/2025/REC-vc-di-eddsa-20250515/), Appendix B.
- `ecdsa-*.json`: [Data Integrity ECDSA Cryptosuites v1.0](https://www.w3.org/TR/2025/REC-vc-di-ecdsa-20250515/), Appendix A.

The files `eddsa-rdfc-2022.json` and `eddsa-rdfc-2022-employment.json` were taken from the
Recommendation. The others come from the files that the Recommendations are built from, in
[w3c/vc-di-eddsa](https://github.com/w3c/vc-di-eddsa) at `07cb4c5` and
[w3c/vc-di-ecdsa](https://github.com/w3c/vc-di-ecdsa) at `ffa5f74`, and every signature and every
hash in them was compared with the Recommendation. Each file groups the published steps of one
example. The secret keys that W3C publishes with them are not here. The source attributes the work to
W3C and its contributors under the
[W3C Software and Document License](https://www.w3.org/copyright/software-license-2023/).

`credentials-v2.jsonld` and `examples-v2.jsonld` are the W3C Verifiable
Credentials Data Model context documents. [Credentials v2](https://www.w3.org/ns/credentials/v2), [Examples v2](https://www.w3.org/ns/credentials/examples/v2), [Repository license](https://github.com/w3c/vc-data-model/blob/main/LICENSE.md)

`citizenship-v4rc1.jsonld` is the W3C Credentials Community Group citizenship
vocabulary context served for `https://w3id.org/citizenship/v4rc1`.
[Published context](https://w3c-ccg.github.io/citizenship-vocab/contexts/citizenship-v4rc1.jsonld), [Repository license](https://github.com/w3c-ccg/citizenship-vocab/blob/main/LICENSE.md)
