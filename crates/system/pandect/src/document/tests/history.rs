use super::*;
use crate::document::history::*;
use catchment::{MereBlobRef, MereId};

const PERSON: [u8; 32] = [5; 32];

fn kept(event: Retained) -> Kept {
    Kept {
        event,
        signature: vec![1; 64],
    }
}

fn bodies(contents: &Contents, device: u8) -> Vec<MereBlobRef> {
    contents
        .pieces()
        .into_iter()
        .map(|piece| MereBlobRef {
            mere: MereId(Uuid::from_u128(1)),
            origin_device: [device; 32],
            content: piece,
            bytes: 1,
            transport: [device; 32],
            sealed_bytes: 1,
        })
        .collect()
}

async fn origin() -> (Retained, BTreeMap<String, Part>, BTreeMap<String, ManifestId>) {
    let mut db = MemoryBackend::default();
    let mut capture = sample();
    capture.assets.insert(
        "large".into(),
        Part {
            schema: profile::schema("application/octet-stream"),
            bytes: (0..PIECE + 9).map(|i| (i % 251) as u8).collect(),
        },
    );
    let request = Request {
        trigger: Trigger::Manual,
        ..request()
    };
    let id = request.id;
    owner(&mut db)
        .prepare(request, &capture, None, |_, _| true)
        .await
        .unwrap();
    let event = owner(&mut db)
        .complete(id, &mut Gate::default())
        .await
        .unwrap();
    let (parts, dependencies) = owner(&mut db).members(event.root).await.unwrap();
    (event, parts, dependencies)
}

#[test]
fn another_device_adopts_only_the_exact_version_its_owner_signed() {
    pollster::block_on(async {
        let (event, parts, dependencies) = origin().await;
        let contents = Contents::describe(&parts, dependencies.clone());
        let pieces: BTreeMap<Piece, Vec<u8>> = parts
            .values()
            .flat_map(|p| p.bytes.chunks(PIECE))
            .map(|b| (piece(b), b.to_vec()))
            .collect();
        assert!(contents.assemble(|_| None).is_err(), "recorded but not here");
        assert!(contents.assemble(|_| Some(b"other".to_vec())).is_err());
        let received = contents
            .assemble(|piece| pieces.get(&piece).cloned())
            .unwrap();
        assert_eq!(received, parts);

        let mut db = MemoryBackend::default();
        let mut altered = received.clone();
        altered.values_mut().next().unwrap().bytes.push(0);
        let mut gate = Gate::default();
        assert!(
            owner(&mut db)
                .adopt(&event, altered, dependencies.clone(), &mut gate)
                .await
                .is_err()
        );
        assert!(gate.events.is_empty());
        assert!(owner(&mut db).requests().await.unwrap().is_empty());

        gate.fail = true;
        assert!(
            owner(&mut db)
                .adopt(&event, received.clone(), dependencies.clone(), &mut gate)
                .await
                .is_err()
        );
        gate.fail = false;
        for _ in 0..2 {
            owner(&mut db)
                .adopt(&event, received.clone(), dependencies.clone(), &mut gate)
                .await
                .unwrap();
        }
        assert_eq!(gate.events.len(), 1);
        let opened = owner(&mut db).open(event.root).await.unwrap();
        assert_eq!(opened.binding, event.binding);
        assert_eq!(
            owner(&mut db).status(event.request.id).await.unwrap(),
            State::Complete(event.root)
        );
    });
}

#[test]
fn records_converge_in_any_order_and_a_release_spares_shared_bodies() {
    pollster::block_on(async {
        let (event, parts, dependencies) = origin().await;
        let contents = Contents::describe(&parts, dependencies);
        let mut manual = event.clone();
        manual.request.id = Uuid::new_v4();
        let release = Record::Released(Released {
            request: event.request.id,
            retained: event.event().unwrap(),
            signature: vec![2; 64],
        });
        let record = |event: &Retained, device| Record::Kept {
            kept: kept(event.clone()),
            contents: contents.clone(),
            bodies: bodies(&contents, device),
        };
        let records = [
            record(&event, 1),
            record(&manual, 2),
            release.clone(),
            release.clone(),
        ];
        let fold = |order: &[usize]| {
            let mut ledger = Ledger::default();
            for i in order {
                ledger.record(PERSON, records[*i].clone()).unwrap();
            }
            ledger
        };
        let first = fold(&[0, 1, 2, 3]);
        for order in [[3, 2, 1, 0], [2, 0, 3, 1], [1, 3, 0, 2]] {
            let other = fold(&order);
            assert!(first.entries().eq(other.entries()));
            assert_eq!(first.wanted(), other.wanted());
        }
        assert_eq!(first.wanted(), contents.pieces(), "the manual keep survives");
        assert!(first.unwanted().is_empty());
        let mut last = fold(&[0, 1, 2]);
        last.record(
            PERSON,
            Record::Released(Released {
                request: manual.request.id,
                retained: manual.event().unwrap(),
                signature: vec![3; 64],
            }),
        )
        .unwrap();
        assert!(last.wanted().is_empty());
        assert_eq!(last.unwanted().len(), 2 * contents.pieces().len());

        let mut ledger = Ledger::default();
        assert!(ledger.record([6; 32], record(&event, 1)).is_err());
        assert!(
            ledger
                .record(
                    PERSON,
                    Record::Kept {
                        kept: kept(event.clone()),
                        contents: contents.clone(),
                        bodies: vec![],
                    }
                )
                .is_err()
        );
        let mut forged = fold(&[0]);
        forged
            .record(
                PERSON,
                Record::Released(Released {
                    request: event.request.id,
                    retained: Hash::of(b"another event"),
                    signature: vec![],
                }),
            )
            .unwrap();
        assert!(!forged.wanted().is_empty(), "a release names its exact event");
    });
}
