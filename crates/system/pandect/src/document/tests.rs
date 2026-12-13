// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

use super::{owner::*, *};
use eidetic::{MemoryBackend, PrivacyClass, custody::CustodyScope};
use mere::checkpoint::{Scope, Syntax};
use std::sync::Arc;

#[test]
fn export_authority_is_distinct_from_open_and_public_bytes_are_independent() {
    struct Allow(bool);
    impl disclose::Disclosure for Allow {
        fn header(&self, _: &Binding, _: &Scope) -> bool {
            true
        }
        fn statement(&self, _: &oxrdf::Quad) -> bool {
            self.0
        }
        fn member(&self, _: &str, _: &Part) -> bool {
            true
        }
    }
    pollster::block_on(async {
        let mut db = MemoryBackend::default();
        let mut request = request();
        request.trigger = Trigger::Manual;
        let c = sample();
        let mut service = owner(&mut db);
        service
            .prepare(request.clone(), &c, None, |_, _| true)
            .await
            .unwrap();
        let retained = service
            .complete(request.id, &mut Gate::default())
            .await
            .unwrap();
        let historical = service.historical(retained.root).await.unwrap();
        assert!(historical.rdf(Syntax::TriG, &Allow(false)).is_err());
        assert_eq!(historical.native(&Allow(true)).unwrap(), c.working);
        let dir = tempfile::tempdir().unwrap();
        let store = muniment::DirectoryBackend::open(dir.path()).unwrap();
        assert!(
            historical
                .disclose(&mut &store, BTreeMap::new(), &Allow(false))
                .await
                .is_err()
        );
        let id = historical
            .disclose(&mut &store, BTreeMap::new(), &Allow(true))
            .await
            .unwrap();
        assert_ne!(id, retained.root);
        assert_eq!(service.open(retained.root).await.unwrap(), c);
        drop(store);
        drop(db);
        let receiver = muniment::DirectoryBackend::open(dir.path()).unwrap();
        let limits = eidetic::bundle::BundleLimits::default;
        let opened = disclose::verify_public(&mut &receiver, id, limits(), &|_| Ok(()))
            .await
            .unwrap();
        assert_eq!(opened, c);
        let deny_leaf = |m: &eidetic::BlobManifest| {
            if m.id == id {
                Ok(())
            } else {
                Err(eidetic::Error::new("recipient refuses leaf"))
            }
        };
        assert!(
            disclose::verify_public(&mut &receiver, id, limits(), &deny_leaf)
                .await
                .is_err()
        );
        assert!(
            disclose::verify_public(&mut &receiver, retained.root, limits(), &|_| Ok(()))
                .await
                .is_err()
        );
    })
}

fn sample() -> Capture {
    let native = profile::schema("text/markdown");
    let context = Context::import_rdf(
        "<urn:doc> <urn:tag> \"before\" .\n",
        Syntax::NQuads,
        Scope {
            domain: "notes".into(),
            revision: "session/1/hash".into(),
            selection: "showing".into(),
            history: false,
            vocabularies: BTreeSet::new(),
        },
    )
    .unwrap();
    let working = Source::single(native, b"# draft\r\n".to_vec());
    let output = Part {
        schema: profile::schema("text/plain"),
        bytes: b"resolved".to_vec(),
    };
    let evidence = Evidence {
        kind: Kind::Resolution,
        source: working.digest().unwrap(),
        revision: context.scope().revision.clone(),
        extractor: "test".into(),
        version: "1".into(),
        settings: vec![0],
        inputs: working.parts.clone(),
        output,
    };
    Capture {
        binding: Binding {
            domain: "notes".into(),
            document: Uuid::new_v4(),
            generation: 3,
            format: "text/markdown".into(),
            showing: "urn:doc".into(),
            resource: "urn:resource".into(),
        },
        working,
        baseline: Baseline::Distinct(Source::single(native, b"saved".to_vec())),
        context,
        owned_facets: BTreeMap::from([(
            "annotations".into(),
            Part {
                schema: native,
                bytes: vec![9],
            },
        )]),
        evidence_profile: Profile::default().revision,
        evidence: BTreeMap::from([("resolved".into(), evidence)]),
        assets: BTreeMap::new(),
        dependencies: BTreeMap::new(),
    }
}
fn request() -> Request {
    Request {
        id: Uuid::new_v4(),
        author: "owner".into(),
        authority: "personal".into(),
        claimant: CustodyScope::Persona([5; 32]),
        parents: BTreeSet::new(),
        at_ms: 9,
        trigger: Trigger::Save,
        label: String::new(),
    }
}
fn sealer() -> catchment::SharedSealer {
    Arc::new(sporran::WalletEpochSealer::from_epoch(
        crate::PersonaId(Uuid::from_u128(17)),
        sporran::KeyEpochId(Uuid::from_u128(19)),
        &[7; 32],
    ))
}
fn owner(db: &mut dyn eidetic::retention::CustodyStore) -> Owner<'_> {
    Owner {
        store: db,
        sealer: sealer(),
        scope: request().claimant,
        privacy: PrivacyClass::LocalOnly,
        quota: 1 << 28,
        authorize: &|_| Ok(()),
    }
}
#[derive(Default)]
struct Gate {
    events: BTreeSet<String>,
    fail: bool,
}
impl Admission for Gate {
    fn admit_once(&mut self, event: &Retained) -> Result<(), String> {
        self.events.insert(event.event()?.to_hex());
        if self.fail {
            return Err("lost acknowledgement".into());
        }
        Ok(())
    }
}

mod quota;

#[test]
fn interrupted_save_and_admission_recover_the_accepted_inputs_once() {
    pollster::block_on(async {
        let mut db = MemoryBackend::default();
        let mut gate = Gate {
            fail: true,
            ..Default::default()
        };
        let req = request();
        let mut c = sample();
        let accepted = c.clone();
        let result = Hash::of(b"# draft\r\n");
        let write = Some((Some(Hash::of(b"saved")), result));
        owner(&mut db)
            .prepare(req.clone(), &c, write, |_, _| true)
            .await
            .unwrap();
        c.working.parts.get_mut("source").unwrap().bytes.push(0xff);
        assert_eq!(owner(&mut db).requests().await.unwrap(), vec![req.id]);
        assert!(
            owner(&mut db)
                .reconcile(req.id, Some(Hash::of(b"external")))
                .await
                .is_err()
        );
        assert_eq!(
            owner(&mut db)
                .reconcile(req.id, Some(result))
                .await
                .unwrap(),
            State::Ready
        );
        assert!(owner(&mut db).complete(req.id, &mut gate).await.is_err());
        gate.fail = false;
        let event = owner(&mut db).complete(req.id, &mut gate).await.unwrap();
        assert_eq!(
            event,
            owner(&mut db).complete(req.id, &mut gate).await.unwrap()
        );
        assert_eq!(gate.events.len(), 1);
        let opened = owner(&mut db).historical(event.root).await.unwrap();
        assert_eq!(opened.capture(), &accepted);
        let mut denied = owner(&mut db);
        denied.authorize = &|_| Err(eidetic::Error::new("revoked"));
        assert!(denied.open(event.root).await.is_err());
    })
}

#[test]
fn refuse_missing_part_changed_inputs_and_quota() {
    pollster::block_on(async {
        let mut c = sample();
        let mut parts = c.members().unwrap();
        parts.remove("input/7265736f6c766564/source");
        assert!(profile::restore_members(parts, BTreeMap::new()).is_err());
        c.working.parts.get_mut("source").unwrap().bytes.push(0);
        assert!(c.validate().is_err());
        let mut db = MemoryBackend::default();
        let mut service = owner(&mut db);
        service.quota = 0;
        let mut req = request();
        req.trigger = Trigger::Manual;
        assert!(
            service
                .prepare(req.clone(), &sample(), None, |_, _| false)
                .await
                .is_err()
        );
        assert!(service.requests().await.unwrap().is_empty());
        let c = sample();
        service
            .prepare(req.clone(), &c, None, |_, _| true)
            .await
            .unwrap();
        let mut gate = Gate::default();
        assert!(service.complete(req.id, &mut gate).await.is_err());
        assert!(gate.events.is_empty());
        service.quota = 1 << 28;
        let root = service.complete(req.id, &mut gate).await.unwrap().root;
        let mut another = c.clone();
        another.binding.document = Uuid::new_v4();
        req.id = Uuid::new_v4();
        service
            .prepare(req.clone(), &another, None, |_, _| true)
            .await
            .unwrap();
        assert_ne!(
            root,
            service.complete(req.id, &mut gate).await.unwrap().root
        );
        assert_eq!(service.open(root).await.unwrap(), c);
    })
}

#[test]
fn calendar_boundaries_independent_claims_and_manual_protection() {
    use Interval::*;
    use policy::*;
    let policy = Thinning::default();
    let day = 86_400_000;
    for (age, before, after) in [
        (1, Every, Hour),
        (7, Hour, Day),
        (30, Day, Week),
        (365, Week, Month),
    ] {
        assert_eq!(policy.interval(age * day - 1).unwrap(), before);
        assert_eq!(policy.interval(age * day).unwrap(), after);
    }
    let make = |event: &str, at_ms, trigger| Claim {
        domain: "notes".into(),
        document: Uuid::from_u128(1),
        claimant: "a".into(),
        event: event.into(),
        root: ManifestId::of_blob(b"shared"),
        at_ms,
        trigger,
    };
    let claims = vec![
        make("manual", 0, Trigger::Manual),
        make("sun", 4 * day - 1, Trigger::Save),
        make("mon", 4 * day, Trigger::Save),
        make("tue", 5 * day, Trigger::Save),
        make("recent", 40 * day, Trigger::Save),
    ];
    assert_eq!(
        policy.releases(40 * day, &claims).unwrap(),
        BTreeSet::from(["mon".into()])
    );
    let mut h = History::default();
    for c in claims {
        h.retain(c).unwrap()
    }
    let release = Release {
        event: "release".into(),
        claimant: "a".into(),
        retained: "mon".into(),
    };
    assert!(h.release(release.clone(), "b").is_err());
    h.release(release.clone(), "a").unwrap();
    h.release(release, "a").unwrap();
    assert_eq!(h.active().count(), 4);
}

#[test]
fn concurrent_opposing_decisions_keep_receipt_in_both_orders() {
    use review::*;
    let p = Proposal {
        id: Uuid::new_v4(),
        document: Uuid::new_v4(),
        revision: "1".into(),
        change: vec![1],
        petitioner: "p".into(),
        proof: vec![1],
        grant: "g".into(),
    };
    let vote = |accept| Decision {
        proposal: p.digest().unwrap(),
        approver: "owner".into(),
        signer: "device".into(),
        accept,
        parents: BTreeSet::new(),
    };
    let mut one = Review::hold(p.clone(), |_| true).unwrap();
    let mut two = one.clone();
    let decision = one.record(vote(true), |_| true).unwrap();
    let receipt = Applied {
        proposal: p.digest().unwrap(),
        decision,
        operation: Hash::of(b"applied"),
    };
    one.observe(receipt.clone(), |_| true).unwrap();
    one.record(vote(false), |_| true).unwrap();
    two.record(vote(false), |_| true).unwrap();
    two.record(vote(true), |_| true).unwrap();
    two.observe(receipt, |_| true).unwrap();
    assert_eq!(one, two);
    assert_eq!(one.outcome(), Outcome::Conflict);
    one.record(
        Decision {
            parents: one.heads(),
            ..vote(false)
        },
        |_| true,
    )
    .unwrap();
    assert_eq!(one.outcome(), Outcome::Refused);
    assert_eq!(one.receipts().count(), 1);
}
#[test]
fn profile_and_trigger_defaults() {
    let mut t = Triggers::default();
    assert!(!t.due(Trigger::DirtyClose, false, 0));
    for why in [
        Trigger::BeforeMacro,
        Trigger::BeforeDestructiveBatch,
        Trigger::DirtyClose,
        Trigger::Save,
    ] {
        assert!(t.due(why, true, 0));
    }
    t.enabled.clear();
    assert!(!t.due(Trigger::Save, true, 0));
    assert!(t.due(Trigger::Manual, false, 0));
    t.periodic_ms = Some(100);
    assert!(!t.due(Trigger::Periodic, false, 100));
    assert!(!t.due(Trigger::Periodic, true, 99));
    assert!(t.due(Trigger::Periodic, true, 100));
    let c = sample();
    let mut p = Profile::default();
    let outputs = || {
        [
            Kind::Resolution,
            Kind::Verification,
            Kind::Computation,
            Kind::Inclusion,
            Kind::Lexical,
            Kind::Incidental,
        ]
        .into_iter()
        .enumerate()
        .map(|(n, k)| {
            let mut result = c.evidence["resolved"].clone();
            result.kind = k.clone();
            (n.to_string(), (k, Some(result)))
        })
        .collect()
    };
    assert_eq!(p.select(outputs(), &BTreeSet::new()).unwrap().len(), 4);
    p.exclude.insert(Kind::Resolution);
    let selection = p.select(outputs(), &BTreeSet::from(["4".into()])).unwrap();
    assert_eq!(selection.len(), 4);
    assert!(selection.contains_key("4") && !selection.contains_key("0"));
    assert!(p.select(outputs(), &BTreeSet::from(["5".into()])).is_err());
}

#[test]
fn shape_results_survive_fresh_context_import() {
    use mere::dataset::View;
    use mere_shacl::{GraphSelector, validate};
    let shape = r#"<urn:shape> <http://www.w3.org/1999/02/22-rdf-syntax-ns#type> <http://www.w3.org/ns/shacl#NodeShape> .
<urn:shape> <http://www.w3.org/ns/shacl#targetNode> <urn:doc> .
<urn:shape> <http://www.w3.org/ns/shacl#property> <urn:rule> .
<urn:rule> <http://www.w3.org/ns/shacl#path> <urn:tag> .
<urn:rule> <http://www.w3.org/ns/shacl#minCount> "2"^^<http://www.w3.org/2001/XMLSchema#integer> .
"#;
    let c = sample().context;
    let shapes: oxrdf::Graph = Context::import_rdf(shape, Syntax::NQuads, c.scope().clone())
        .unwrap()
        .quads()
        .iter()
        .map(|q| oxrdf::Triple::new(q.subject.clone(), q.predicate.clone(), q.object.clone()))
        .collect();
    let check = |ctx: &Context| {
        validate(ctx.dataset(), View::Live, GraphSelector::Default, &shapes)
            .unwrap()
            .findings
    };
    let expected = check(&c);
    assert_eq!(expected.len(), 1);
    let frozen = Context::decode(&c.encode().unwrap()).unwrap();
    for syntax in [Syntax::NQuads, Syntax::TriG] {
        let other = Context::import_rdf(
            &frozen.export_rdf(syntax).unwrap(),
            syntax,
            c.scope().clone(),
        )
        .unwrap();
        assert_eq!(check(&other), expected);
    }
}
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn directory_reopen_multipart_and_vault_dependency_without_live_file() {
    use eidetic::custody::save_scoped_payload;
    pollster::block_on(async {
        let dir = tempfile::tempdir().unwrap();
        let mut req = request();
        req.trigger = Trigger::Manual;
        let mut c = sample();
        c.evidence.clear();
        c.working.parts.insert(
            "parts/image.bin".into(),
            Part {
                schema: profile::schema("application/octet-stream"),
                bytes: vec![0xff, 0, 0xfe],
            },
        );
        let mut gate = Gate::default();
        let native = dir.path().join("outside.md");
        std::fs::write(&native, b"third disk input").unwrap();
        let store = dir.path().join("history");
        {
            let mut db = muniment::DirectoryBackend::open(&store).unwrap();
            let id = save_scoped_payload(
                &mut db,
                Some(sealer().as_ref()),
                req.claimant,
                profile::schema("vault.fixture/v1"),
                b"immutable",
                PrivacyClass::LocalOnly,
            )
            .await
            .unwrap();
            c.dependencies.insert("vault".into(), id);
            owner(&mut db)
                .prepare(req.clone(), &c, None, |_, _| true)
                .await
                .unwrap();
        }
        std::fs::remove_file(native).unwrap();
        let event = {
            let mut db = muniment::DirectoryBackend::open(&store).unwrap();
            assert_eq!(owner(&mut db).requests().await.unwrap(), vec![req.id]);
            owner(&mut db).complete(req.id, &mut gate).await.unwrap()
        };
        let mut db = muniment::DirectoryBackend::open(&store).unwrap();
        let mut service = owner(&mut db);
        let historical = service.historical(event.root).await.unwrap();
        assert_eq!(historical.capture(), &c);
        let mut live = c.clone();
        live.owned_facets.clear();
        live.binding.generation += 1;
        live.working
            .parts
            .get_mut("parts/image.bin")
            .unwrap()
            .bytes
            .clear();
        let diff = historical.compare(&live, None).unwrap();
        assert!(diff.facets_changed && diff.source_changed);
        diff.expected.recheck(&live, None).unwrap();
        assert!(
            diff.expected
                .recheck(&live, Some(Hash::of(b"external edit")))
                .is_err()
        );
        live.owned_facets.clone_from(&c.owned_facets);
        assert!(diff.expected.recheck(&live, None).is_err());
        live.owned_facets.clear();
        live.baseline = Baseline::NeverSaved;
        assert!(diff.expected.recheck(&live, None).is_err());
        struct Reject;
        impl restore::RestoreGate for Reject {
            fn commit(&mut self, _: restore::Restore<'_>) -> Result<Hash, String> {
                Err("stale source".into())
            }
        }
        assert!(historical.restore(&diff.expected, &mut Reject).is_err());
        assert_eq!(service.open(event.root).await.unwrap(), c);
    })
}
#[test]
fn paired_review_round_trip_preserves_conflict_and_rechecks_proof() {
    use review::*;
    pollster::block_on(async {
        let p = Proposal {
            id: Uuid::new_v4(),
            document: Uuid::new_v4(),
            revision: "graph/2".into(),
            change: b"not exported".to_vec(),
            petitioner: "peer".into(),
            proof: vec![7],
            grant: "edit".into(),
        };
        let db = MemoryBackend::default();
        let other = MemoryBackend::default();
        let mut a = PersonalQueue {
            store: &db,
            sealer: sealer(),
            persona: [1; 32],
        };
        let mut b = PersonalQueue {
            store: &other,
            sealer: sealer(),
            persona: [1; 32],
        };
        let mut alice = Review::hold(p.clone(), |_| true).unwrap();
        assert!(
            a.receive(&alice, |_| false, |_| true, |_| true)
                .await
                .is_err()
        );
        assert!(a.list().await.unwrap().is_empty());
        a.receive(&alice, |_| true, |_| true, |_| true)
            .await
            .unwrap();
        let mut bob = a.load(p.id).await.unwrap().unwrap();
        for (r, vote) in [(&mut alice, true), (&mut bob, false)] {
            r.record(
                Decision {
                    proposal: p.digest().unwrap(),
                    approver: "owner".into(),
                    signer: "paired".into(),
                    accept: vote,
                    parents: BTreeSet::new(),
                },
                |_| true,
            )
            .unwrap();
        }
        a.receive(&alice, |_| true, |_| true, |_| true)
            .await
            .unwrap();
        b.receive(&bob, |_| true, |_| true, |_| true).await.unwrap();
        let left = a.receive(&bob, |_| true, |_| true, |_| true).await.unwrap();
        let right = b
            .receive(&alice, |_| true, |_| true, |_| true)
            .await
            .unwrap();
        assert_eq!(left, right);
        assert_eq!(left.outcome(), Outcome::Conflict);
        assert_eq!(b.list().await.unwrap(), vec![p.id]);
        assert_eq!(b.load(p.id).await.unwrap(), Some(left));
    })
}
