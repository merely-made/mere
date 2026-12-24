# Source notices

Each notice applies to the repository-relative paths listed below it.

## Notice 1

```text
Copyright 2026 Mark Alan Boykin
This Source Code Form is subject to the terms of the Mozilla Public
License, v. 2.0. If a copy of the MPL was not distributed with this
file, You can obtain one at https://mozilla.org/MPL/2.0/.
SPDX-License-Identifier: MPL-2.0
```

- `crates/domain/personal-facts/build.rs`
- `crates/domain/personal-facts/src/iri.rs`
- `crates/domain/personal-facts/src/statements.rs`
- `crates/domain/personal-facts/src/statements_tests.rs`
- `crates/domain/records/src/lib.rs`
- `crates/domain/personal-facts/src/tests.rs`
- `crates/domain/personal-facts/src/vocab.rs`
- `crates/domain/personal-facts/tests/resource_digest.rs`
- `crates/graph/engine/build.rs`
- `crates/graph/engine/examples/inspect.rs`
- `crates/graph/engine/examples/p6_derived_storage/controls.rs`
- `crates/graph/engine/examples/p6_derived_storage/main.rs`
- `crates/graph/engine/examples/p6_derived_storage/store.rs`
- `crates/graph/engine/examples/scale.rs`
- `crates/graph/engine/examples/scale/made_up.rs`
- `crates/graph/engine/src/acquire.rs`
- `crates/graph/engine/src/acquire/ingest.rs`
- `crates/graph/engine/src/acquire/ingest/contexts.rs`
- `crates/graph/engine/src/acquire/ingest/contribution.rs`
- `crates/graph/engine/src/acquire/ingest/envelope.rs`
- `crates/graph/engine/src/acquire/markup.rs`
- `crates/graph/engine/src/acquire/markup/literal.rs`
- `crates/graph/engine/src/acquire/markup/microdata.rs`
- `crates/graph/engine/src/acquire/markup/microdata/vocabularies.rs`
- `crates/graph/engine/src/acquire/markup/rdfa.rs`
- `crates/graph/engine/src/acquire/markup/rdfa/attributes.rs`
- `crates/graph/engine/src/acquire/markup/rdfa/copy.rs`
- `crates/graph/engine/src/acquire/markup/rdfa/names.rs`
- `crates/graph/engine/src/acquire/markup/rdfa/processor.rs`
- `crates/graph/engine/src/acquire/markup/rdfa/vocabulary.rs`
- `crates/graph/engine/src/acquire/markup/scripts.rs`
- `crates/graph/engine/src/acquire/markup/statements.rs`
- `crates/graph/engine/src/acquire/markup/tree.rs`
- `crates/graph/engine/src/acquire/negotiate.rs`
- `crates/graph/engine/src/acquire/negotiate/link.rs`
- `crates/graph/engine/src/acquire/page_claims.rs`
- `crates/graph/engine/src/acquire/page_claims/kept.rs`
- `crates/graph/engine/src/checkpoint.rs`
- `crates/graph/engine/src/checkpoint/codec.rs`
- `crates/graph/engine/src/checkpoint/exchange.rs`
- `crates/graph/engine/src/checkpoint/select.rs`
- `crates/graph/engine/src/checkpoint/term.rs`
- `crates/graph/engine/src/checkpoint/tests.rs`
- `crates/graph/engine/src/dataset.rs`
- `crates/graph/engine/src/dataset/build.rs`
- `crates/graph/engine/src/dataset/counts.rs`
- `crates/graph/engine/src/dataset/derived.rs`
- `crates/graph/engine/src/dataset/load.rs`
- `crates/graph/engine/src/dataset/load/tests.rs`
- `crates/graph/engine/src/dataset/refresh.rs`
- `crates/graph/engine/src/dataset/refresh_tests.rs`
- `crates/graph/engine/src/dataset/terms.rs`
- `crates/graph/engine/src/dataset/terms/tests.rs`
- `crates/graph/engine/src/dataset/terms/texts.rs`
- `crates/graph/engine/src/entailment.rs`
- `crates/graph/engine/src/entailment/claims.rs`
- `crates/graph/engine/src/entailment/contradictions.rs`
- `crates/graph/engine/src/entailment/names.rs`
- `crates/graph/engine/src/entailment/rdf.srl`
- `crates/graph/engine/src/entailment/tests.rs`
- `crates/graph/engine/src/entailment/tests/agreement.rs`
- `crates/graph/engine/src/entailment/tests/reference.rs`
- `crates/graph/engine/src/entailment/tests/vocabularies.rs`
- `crates/graph/engine/src/entailment/vocabulary.rs`
- `crates/graph/engine/src/formats.rs`
- `crates/graph/engine/src/formats/canon.rs`
- `crates/graph/engine/src/formats/jsonld.rs`
- `crates/graph/engine/src/formats/parse.rs`
- `crates/graph/engine/src/formats/serialize.rs`
- `crates/graph/engine/src/lib.rs`
- `crates/graph/engine/src/model.rs`
- `crates/graph/engine/src/model/assertion_handles.rs`
- `crates/graph/engine/src/model/author.rs`
- `crates/graph/engine/src/model/change_log.rs`
- `crates/graph/engine/src/model/clock.rs`
- `crates/graph/engine/src/model/coverage.rs`
- `crates/graph/engine/src/model/edge_data.rs`
- `crates/graph/engine/src/model/edge_data/canonical_family_controls.rs`
- `crates/graph/engine/src/model/edge_data/semantic.rs`
- `crates/graph/engine/src/model/edge_decode.rs`
- `crates/graph/engine/src/model/edge_encode.rs`
- `crates/graph/engine/src/model/edge_payload.rs`
- `crates/graph/engine/src/model/frozen.rs`
- `crates/graph/engine/src/model/frozen_rules.rs`
- `crates/graph/engine/src/model/journal_delta.rs`
- `crates/graph/engine/src/model/journal_delta_tests.rs`
- `crates/graph/engine/src/model/legacy.rs`
- `crates/graph/engine/src/model/old_form.rs`
- `crates/graph/engine/src/model/persistence_edge.rs`
- `crates/graph/engine/src/model/persistence_edge/serialization.rs`
- `crates/graph/engine/src/model/persistence_edge/statement_serialization_tests.rs`
- `crates/graph/engine/src/model/placement_table.rs`
- `crates/graph/engine/src/model/predicate_declarations.rs`
- `crates/graph/engine/src/model/predicate_registry.rs`
- `crates/graph/engine/src/model/relation.rs`
- `crates/graph/engine/src/model/relation/legacy.rs`
- `crates/graph/engine/src/model/relation/stored.rs`
- `crates/graph/engine/src/model/relation/stored_nested.rs`
- `crates/graph/engine/src/model/relation/stored_nested_tests.rs`
- `crates/graph/engine/src/model/resource.rs`
- `crates/graph/engine/src/model/resource_content.rs`
- `crates/graph/engine/src/model/resource_graph.rs`
- `crates/graph/engine/src/model/resource_handles.rs`
- `crates/graph/engine/src/model/resource_record.rs`
- `crates/graph/engine/src/model/resource_rules.rs`
- `crates/graph/engine/src/model/resource_store.rs`
- `crates/graph/engine/src/model/resource_store_tests.rs`
- `crates/graph/engine/src/model/shared.rs`
- `crates/graph/engine/src/model/types.rs`
- `crates/graph/engine/src/model/types/minting_tests.rs`
- `crates/graph/engine/src/model/types/operations.rs`
- `crates/graph/engine/src/model/types/property.rs`
- `crates/graph/engine/src/model/types/property_serialization_tests.rs`
- `crates/graph/engine/src/model/types/statement_identity.rs`
- `crates/graph/engine/src/model/uuid_archive.rs`
- `crates/graph/engine/src/profile.rs`
- `crates/graph/engine/src/profile/core.rs`
- `crates/graph/engine/src/profile/intern.rs`
- `crates/graph/engine/src/profile/lens.rs`
- `crates/graph/engine/src/profile/load.rs`
- `crates/graph/engine/src/profile/local.rs`
- `crates/graph/engine/src/profile/pack.rs`
- `crates/graph/engine/src/profile/resolve.rs`
- `crates/graph/engine/src/profile/tests.rs`
- `crates/graph/engine/src/profile/tests/activation.rs`
- `crates/graph/engine/src/profile/tests/cost.rs`
- `crates/graph/engine/src/profile/tests/expand.rs`
- `crates/graph/engine/src/profile/tests/golden.rs`
- `crates/graph/engine/src/profile/tests/labels.rs`
- `crates/graph/engine/src/profile/tests/refusals.rs`
- `crates/graph/engine/src/profile/tests/support.rs`
- `crates/graph/engine/src/profile/vocab.rs`
- `crates/graph/engine/src/projection.rs`
- `crates/graph/engine/src/query.rs`
- `crates/graph/engine/src/query/answer.rs`
- `crates/graph/engine/src/query/answer_tests.rs`
- `crates/graph/engine/src/query/indexed.rs`
- `crates/graph/engine/src/query/indexed_tests.rs`
- `crates/graph/engine/src/query/update.rs`
- `crates/graph/engine/src/query/update_tests.rs`
- `crates/graph/engine/src/query/working.rs`
- `crates/graph/engine/src/query/write.rs`
- `crates/graph/engine/src/reifier.rs`
- `crates/graph/engine/src/resource_metadata.rs`
- `crates/graph/engine/src/session.rs`
- `crates/graph/engine/src/session/changes.rs`
- `crates/graph/engine/src/session/journal.rs`
- `crates/graph/engine/src/session/merge.rs`
- `crates/graph/engine/src/session/replay_point.rs`
- `crates/graph/engine/src/statement_metadata.rs`
- `crates/graph/engine/src/values.rs`
- `crates/graph/engine/src/values/datatype.rs`
- `crates/graph/engine/src/values/json.rs`
- `crates/graph/engine/src/values/numbers.rs`
- `crates/graph/engine/src/values/samples.rs`
- `crates/graph/engine/src/values/tests.rs`
- `crates/graph/engine/src/values/tests/agreement.rs`
- `crates/graph/engine/src/values/text.rs`
- `crates/graph/engine/src/values/times.rs`
- `crates/graph/engine/src/values/xml.rs`
- `crates/graph/engine/tests/derived_facts.rs`
- `crates/graph/engine/tests/inspect_example.rs`
- `crates/graph/engine/tests/no_predicate_enums.rs`
- `crates/graph/engine/tests/page_markup/hostile.rs`
- `crates/graph/engine/tests/page_markup/main.rs`
- `crates/graph/engine/tests/page_markup/microdata.rs`
- `crates/graph/engine/tests/page_markup/pages.rs`
- `crates/graph/engine/tests/page_markup/rdfa.rs`
- `crates/graph/engine/tests/page_markup/rules.rs`
- `crates/graph/engine/tests/page_markup/tree.rs`
- `crates/graph/engine/tests/profile_wasm.rs`
- `crates/graph/engine/tests/rule_limits.rs`
- `crates/graph/engine/tests/w3c_conformance/answers.rs`
- `crates/graph/engine/tests/w3c_conformance/controls.rs`
- `crates/graph/engine/tests/w3c_conformance/entailment.rs`
- `crates/graph/engine/tests/w3c_conformance/jsonld.rs`
- `crates/graph/engine/tests/w3c_conformance/jsonld_api.rs`
- `crates/graph/engine/tests/w3c_conformance/main.rs`
- `crates/graph/engine/tests/w3c_conformance/manifest.rs`
- `crates/graph/engine/tests/w3c_conformance/rdf.rs`
- `crates/graph/engine/tests/w3c_conformance/rdfc.rs`
- `crates/graph/engine/tests/w3c_conformance/report.rs`
- `crates/graph/engine/tests/w3c_conformance/sparql.rs`
- `crates/graph/engine/tests/w3c_conformance/update.rs`
- `crates/graph/jsonld/src/compact.rs`
- `crates/graph/jsonld/src/compact/items.rs`
- `crates/graph/jsonld/src/compact/select.rs`
- `crates/graph/jsonld/src/context.rs`
- `crates/graph/jsonld/src/context/define.rs`
- `crates/graph/jsonld/src/context/inverse.rs`
- `crates/graph/jsonld/src/context/process.rs`
- `crates/graph/jsonld/src/error.rs`
- `crates/graph/jsonld/src/expand.rs`
- `crates/graph/jsonld/src/expand/keywords.rs`
- `crates/graph/jsonld/src/expand/maps.rs`
- `crates/graph/jsonld/src/flatten.rs`
- `crates/graph/jsonld/src/frame.rs`
- `crates/graph/jsonld/src/frame/finish.rs`
- `crates/graph/jsonld/src/frame/matching.rs`
- `crates/graph/jsonld/src/frame/pattern.rs`
- `crates/graph/jsonld/src/from_rdf.rs`
- `crates/graph/jsonld/src/iri.rs`
- `crates/graph/jsonld/src/keyword.rs`
- `crates/graph/jsonld/src/lib.rs`
- `crates/graph/jsonld/src/nodes.rs`
- `crates/graph/jsonld/src/processor.rs`
- `crates/graph/jsonld/src/value.rs`
- `crates/graph/jsonld/tests/frame.rs`
- `crates/graph/jsonld/tests/limits.rs`
- `crates/graph/jsonld/tests/w3c.rs`
- `crates/graph/rdfc/src/line.rs`
- `crates/graph/shacl/examples/shape_pack.rs`
- `crates/graph/shacl/src/lib.rs`
- `crates/graph/shacl/src/read.rs`
- `crates/graph/shacl/src/shape_pack.rs`
- `crates/graph/shacl/src/shape_pack_tests.rs`
- `crates/graph/shacl/src/tests.rs`
- `crates/graph/test-surface/src/held.rs`
- `crates/graph/test-surface/src/lib.rs`
- `crates/graph/test-surface/src/merge.rs`
- `crates/graph/test-surface/src/projection.rs`
- `crates/graph/test-surface/src/replay.rs`
- `crates/graph/test-surface/src/session.rs`
- `crates/graph/test-surface/src/statements.rs`
- `crates/graph/test-suites/src/lib.rs`
- `crates/graph/test-suites/src/tests.rs`
- `crates/system/catchment/src/catalog.rs`
- `crates/system/catchment/src/custody.rs`
- `crates/system/catchment/src/ids.rs`
- `crates/system/catchment/src/lib.rs`
- `crates/system/catchment/src/paths.rs`
- `crates/system/catchment/src/replica.rs`
- `crates/system/catchment/src/replica_signer.rs`
- `crates/system/catchment/src/retained_text.rs`
- `crates/system/catchment/src/sealed.rs`
- `crates/system/catchment/src/shared_root.rs`
- `crates/system/catchment/src/slot_guard.rs`
- `crates/system/catchment/src/store.rs`
- `crates/system/catchment/src/store_tests.rs`
- `crates/system/catchment/tests/non_graph_domain.rs`
- `crates/system/catchment/tests/retained_text.rs`
- `crates/system/pandect/src/access.rs`
- `crates/system/pandect/src/application_settings_store.rs`
- `crates/system/pandect/src/cartography_geometry.rs`
- `crates/system/pandect/src/document.rs`
- `crates/system/pandect/src/document/disclose.rs`
- `crates/system/pandect/src/document/owner.rs`
- `crates/system/pandect/src/document/policy.rs`
- `crates/system/pandect/src/document/profile.rs`
- `crates/system/pandect/src/document/restore.rs`
- `crates/system/pandect/src/document/review.rs`
- `crates/system/pandect/src/document/review/signed.rs`
- `crates/system/pandect/src/document/review/signed_tests.rs`
- `crates/system/pandect/src/document/tests.rs`
- `crates/system/pandect/src/document/tests/disclosure.rs`
- `crates/system/pandect/src/document/tests/quota.rs`
- `crates/system/pandect/src/domain_graph.rs`
- `crates/system/pandect/src/facet_store.rs`
- `crates/system/pandect/src/graph_codicil.rs`
- `crates/system/pandect/src/graph_codicil_hook.rs`
- `crates/system/pandect/src/graph_placement.rs`
- `crates/system/pandect/src/graph_session.rs`
- `crates/system/pandect/src/graph_session/old_forms.rs`
- `crates/system/pandect/src/graph_session/page_claims.rs`
- `crates/system/pandect/src/graph_session/publication.rs`
- `crates/system/pandect/src/graph_session_checkpoint_tests.rs`
- `crates/system/pandect/src/graph_session_history.rs`
- `crates/system/pandect/src/graph_session_history_tests.rs`
- `crates/system/pandect/src/graph_session_merge.rs`
- `crates/system/pandect/src/graph_session_merge_tests.rs`
- `crates/system/pandect/src/graph_session_operation.rs`
- `crates/system/pandect/src/graph_session_pending_tests.rs`
- `crates/system/pandect/src/graph_session_pin.rs`
- `crates/system/pandect/src/graph_session_pin_tests.rs`
- `crates/system/pandect/src/graph_session_refusal_tests.rs`
- `crates/system/pandect/src/graph_session_transaction.rs`
- `crates/system/pandect/src/graph_session_transaction_tests.rs`
- `crates/system/pandect/src/lib.rs`
- `crates/system/pandect/src/manifest.rs`
- `crates/system/pandect/src/merge_rules.rs`
- `crates/system/pandect/src/personal_sync.rs`
- `crates/system/pandect/src/personal_sync/assertions.rs`
- `crates/system/pandect/src/personal_sync/author_tests.rs`
- `crates/system/pandect/src/personal_sync/authoring.rs`
- `crates/system/pandect/src/personal_sync/door.rs`
- `crates/system/pandect/src/personal_sync/drop_tests.rs`
- `crates/system/pandect/src/personal_sync/drops.rs`
- `crates/system/pandect/src/personal_sync/listed.rs`
- `crates/system/pandect/src/personal_sync/listed_fixtures.rs`
- `crates/system/pandect/src/personal_sync/listed_tests.rs`
- `crates/system/pandect/src/personal_sync/relation.rs`
- `crates/system/pandect/src/personal_sync/writers.rs`
- `crates/system/pandect/src/product_codicil.rs`
- `crates/system/pandect/src/saved_scene.rs`
- `crates/system/pandect/src/session_graph_store.rs`
- `crates/system/pandect/src/stored_theme.rs`
- `crates/system/pandect/src/transfer.rs`
- `crates/system/pandect/src/transfer_offer.rs`
- `crates/system/pandect/src/view_state.rs`
- `crates/system/pandect/tests/access_tooling.rs`
- `crates/system/pandect/tests/l7_replay.rs`
- `crates/system/pandect/tests/pre_p4_wire_fixtures.rs`
- `crates/system/pandect/tests/reservoir_archive.rs`
- `crates/system/pandect/tests/reservoir_sessions.rs`
- `crates/system/pandect/tests/sparql_update.rs`
- `crates/system/pandect/tests/support/mod.rs`
- `crates/system/pandect/tests/support/sync.rs`
- `scripts/cargo_mode.py`
- `scripts/codex-peer-enroll-windows.ps1`
- `scripts/codex-ssh-shell-windows.ps1`
- `scripts/djinn-ssh-control.py`
- `scripts/export_grouped_cargo.py`
- `scripts/firefox_history_export.py`
- `scripts/mere_doc_audit.py`
- `scripts/mere_scene_study_check.mjs`
- `scripts/mere_scene_study_pack.py`
- `scripts/relicense_headers.py`
- `scripts/repo-toolchain.ps1`
- `scripts/run_macos_scenario.py`
- `scripts/spec_results.py`
- `scripts/test_cargo_mode.py`
- `scripts/test_export_grouped_cargo.py`
- `scripts/test_firefox_history_export.py`
- `scripts/test_spec_results.py`
- `support/design-studies/scene-rules.html`
- `support/family-cycles/allowed.toml`
- `support/family-promotion/complete_redirects.py`
- `support/family-promotion/cutover.py`
- `support/family-promotion/diagnose_resolver.py`
- `support/family-promotion/gate.py`
- `support/family-promotion/migrate.py`
- `support/family-promotion/seed_consumer_locks.py`
- `support/family-promotion/validate_consumers.py`
- `support/family-promotion/verify_sources.py`
- `support/fixtures/apparatus-core-consumer/src/main.rs`
- `support/fixtures/armillary-consumer/src/main.rs`
- `support/fixtures/custody-projection/custody-types/src/lib.rs`
- `support/fixtures/custody-projection/custody/src/lib.rs`
- `support/fixtures/custody-projection/portable/src/lib.rs`
- `support/fixtures/custody-projection/verify.py`
- `testing/receipts/tucket-custody/run-negative-control.ps1`
- `testing/run_sennet_custody.ps1`
- `testing/run_tucket_custody.ps1`

## Notice 2

```text
Copyright 2026 Mark Alan Boykin
SPDX-License-Identifier: MPL-2.0
```

- `crates/graph/engine/src/identity.rs`
- `crates/graph/engine/src/identity/credential.rs`
- `crates/graph/engine/src/identity/credential_tests.rs`
- `crates/graph/engine/src/identity/did.rs`
- `crates/graph/engine/src/identity/did_tests.rs`
- `crates/graph/engine/src/identity/moment.rs`
- `crates/graph/engine/src/identity/proof.rs`
- `crates/graph/engine/src/identity/proof/chain.rs`
- `crates/graph/engine/src/identity/proof/error.rs`
- `crates/graph/engine/src/identity/proof/json.rs`
- `crates/graph/engine/src/identity/proof/stated.rs`
- `crates/graph/engine/src/identity/proof/suite.rs`
- `crates/graph/engine/src/identity/proof/transform.rs`
- `crates/graph/engine/src/identity/tests.rs`
- `crates/graph/engine/src/identity/webid.rs`
- `crates/graph/engine/src/model/frozen_rules_tests.rs`
- `crates/graph/engine/src/model/relation/legacy_tests.rs`
- `crates/graph/engine/src/profile/rdfs.rs`
- `crates/graph/engine/src/profile/rdfs/identity.rs`
- `crates/graph/engine/src/profile/rdfs/rules.srl`
- `crates/graph/engine/src/profile/tests/local.rs`
- `crates/graph/engine/src/rules.rs`
- `crates/graph/engine/src/rules/evaluate.rs`
- `crates/graph/engine/src/rules/evaluate/algebra.rs`
- `crates/graph/engine/src/rules/evaluate/path.rs`
- `crates/graph/engine/src/rules/evaluate/replay.rs`
- `crates/graph/engine/src/rules/evaluate/scope.rs`
- `crates/graph/engine/src/rules/parse.rs`
- `crates/graph/engine/src/rules/parse/canonical.rs`
- `crates/graph/engine/src/rules/parse/lex.rs`
- `crates/graph/engine/src/rules/validate.rs`
- `crates/graph/engine/tests/data_integrity/chains.rs`
- `crates/graph/engine/tests/data_integrity/dramatis.rs`
- `crates/graph/engine/tests/data_integrity/made_here.rs`
- `crates/graph/engine/tests/data_integrity/main.rs`
- `crates/graph/engine/tests/data_integrity/refusals.rs`
- `crates/graph/engine/tests/data_integrity/vectors.rs`
- `crates/graph/engine/tests/rdfs_pack.rs`
- `crates/graph/engine/tests/sparql_rl_admission.rs`
- `crates/graph/engine/tests/w3c_conformance/rdfs.rs`
- `crates/graph/engine/tests/w3c_conformance/rules_eval.rs`
- `crates/graph/ontology/src/bin/mere-view.rs`
- `crates/graph/ontology/src/catalog.rs`
- `crates/graph/ontology/src/lib.rs`
- `crates/graph/ontology/src/links.rs`
- `crates/graph/ontology/src/saved.rs`
- `crates/graph/ontology/src/tests.rs`
- `crates/graph/ontology/tests/saved_view.rs`
- `crates/graph/shacl/examples/shacl_core_suite/main.rs`
- `crates/graph/shacl/examples/shacl_core_suite/report.rs`
- `crates/system/pandect/examples/checkpoint_browser.py`
- `crates/system/pandect/examples/checkpoint_receiver.rs`
- `crates/system/pandect/src/document/review/paired.rs`
- `crates/system/pandect/src/document/tests/collection.rs`
- `crates/system/pandect/src/document/tests/interruptions.rs`
- `crates/system/pandect/src/graph_session/rule_replay.rs`
- `crates/system/pandect/tests/l7_core_pin.rs`
- `crates/system/pandect/tests/p6_interpret_reopen.rs`
- `crates/system/pandect/tests/p8_codicil.rs`
- `crates/system/pandect/tests/p8_generic.rs`
- `crates/system/pandect/tests/p8_legacy.rs`
- `crates/system/pandect/tests/p8_pick.rs`
- `crates/system/pandect/tests/p8_reopen.rs`
- `crates/system/pandect/tests/replay_values/mod.rs`

## Notice 3

```text
Copyright 2026 Mark Alan Boykin
SPDX-License-Identifier: MIT OR Apache-2.0
```

- `crates/graph/rdfc/src/algorithm/tests.rs`
- `crates/graph/rdfc/src/intern.rs`

## Notice 4

```text
Copyright 2026 Mark Alan Boykin (changes)
Copyright Tpt <thomas@pellissier-tanon.fr> (the carried algorithm)
SPDX-License-Identifier: MIT OR Apache-2.0
```

- `crates/graph/rdfc/src/algorithm.rs`
- `crates/graph/rdfc/src/lib.rs`

## Notice 5

```text
Copyright 2026 Mark AB (markik)
This Source Code Form is subject to the terms of the Mozilla Public
License, v. 2.0. If a copy of the MPL was not distributed with this
file, You can obtain one at https://mozilla.org/MPL/2.0/.
SPDX-License-Identifier: MPL-2.0
```

- `crates/domain/personal-facts/src/lib.rs`
