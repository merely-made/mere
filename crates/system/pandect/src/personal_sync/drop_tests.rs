use identity::InMemoryProvider;
use muniment::MemoryBackend;

use super::listed_fixtures::*;
use super::*;
use crate::test_surface::{StatementFold, Surface};

type Op = Operation<PersonalGraphExt>;

async fn present(replica: &mut PersonalGraphReplica<MemoryBackend>, device: &Device) -> Op {
    replica
        .present(&*device.persona_document, &*device.device_document)
        .await
        .unwrap()
        .unwrap()
}

async fn add(replica: &mut PersonalGraphReplica<MemoryBackend>, id: u128) -> Op {
    let address = format!("https://{id:x}.test/");
    replica.author(vec![add_node(id, &address)]).await.unwrap()
}

async fn take(replica: &PersonalGraphReplica<MemoryBackend>, operations: &[&Op]) {
    for operation in operations {
        replica.accept(operation).await.unwrap();
    }
}

fn shown_nodes(projection: &SyncProjection<Surface>, ids: &[u128]) -> Vec<bool> {
    ids.iter()
        .map(|id| projection.graph.shown(Uuid::from_u128(*id)).is_some())
        .collect()
}

fn left_out(operations: &[&Op]) -> Vec<LeftOut> {
    let mut left: Vec<LeftOut> = operations
        .iter()
        .map(|operation| LeftOut {
            operation: *operation.hash.as_bytes(),
            author: *operation.header.verifying_key.as_bytes(),
            reason: WRITER_DROPPED,
        })
        .collect();
    left.sort_by_key(|left| left.operation);
    left
}

struct Dropped {
    on_a: PersonalGraphReplica<MemoryBackend>,
    on_b: PersonalGraphReplica<MemoryBackend>,
    a_log: Vec<Op>,
    b_log: Vec<Op>,
}

async fn dropped() -> Dropped {
    let first = persona(1, CREATED, &[DEVICE_A, DEVICE_B]);
    let without_b = persona(1, LATER, &[DEVICE_A]);
    let (mut on_a, mut on_b) = (replica(&first[0]), replica(&first[1]));
    let a_opening = present(&mut on_a, &first[0]).await;
    let b_opening = present(&mut on_b, &first[1]).await;
    take(&on_b, &[&a_opening]).await;
    let seen = add(&mut on_b, 0xb1).await;
    take(&on_a, &[&b_opening, &seen]).await;
    let drop = present(&mut on_a, &without_b[0]).await;
    let unseen = add(&mut on_b, 0xb2).await;
    take(&on_a, &[&unseen]).await;
    Dropped {
        on_a,
        on_b,
        a_log: vec![a_opening, drop],
        b_log: vec![b_opening, seen, unseen],
    }
}

#[tokio::test]
async fn a_dropped_devices_operations_stay_up_to_the_drop() {
    let Dropped {
        on_a, a_log, b_log, ..
    } = dropped().await;
    let unseen = &b_log[2];
    let held = on_a.sync_store();
    assert!(held.has_operation(&unseen.hash).await.unwrap(), "stored");

    let projection = on_a.projection_with(&StatementFold).await.unwrap();
    assert_eq!(shown_nodes(&projection, &[0xb1, 0xb2]), [true, false]);
    assert_eq!(projection.left_out, left_out(&[unseen]));
    assert!(!projection.graph_writers.is_listed(&public(DEVICE_B.author)));
    assert!(projection.graph_writers.is_listed(&public(DEVICE_A.author)));

    let other = observer(1);
    let refs: Vec<&Op> = b_log.iter().chain(&a_log).collect();
    take(&other, &refs).await;
    let again = other.projection_with(&StatementFold).await.unwrap();
    assert_eq!(shown_nodes(&again, &[0xb1, 0xb2]), [true, false]);
    assert_eq!(again.left_out, projection.left_out);
    let snapshot = |graph: &Surface| serde_json::to_value(graph.to_snapshot()).unwrap();
    assert_eq!(snapshot(&again.graph), snapshot(&projection.graph));
}

#[tokio::test]
async fn a_device_listed_again_is_kept_from_its_own_presentation() {
    let Dropped {
        mut on_a,
        mut on_b,
        a_log,
        b_log,
    } = dropped().await;
    let again = persona(1, LATEST, &[DEVICE_A, DEVICE_B]);
    let between = add(&mut on_b, 0xb3).await;
    let relisting = present(&mut on_a, &again[0]).await;
    take(&on_b, &[&a_log[1], &relisting]).await;
    let b_relisted = present(&mut on_b, &again[1]).await;
    let after = add(&mut on_b, 0xb4).await;
    take(&on_a, &[&between, &b_relisted, &after]).await;

    let projection = on_a.projection_with(&StatementFold).await.unwrap();
    let nodes = [0xb1, 0xb2, 0xb3, 0xb4];
    assert_eq!(shown_nodes(&projection, &nodes), [true, false, false, true]);
    assert_eq!(projection.left_out, left_out(&[&b_log[2], &between]));
    assert!(projection.graph_writers.is_listed(&public(DEVICE_B.author)));

    let on_b_side = on_b.projection_with(&StatementFold).await.unwrap();
    assert_eq!(shown_nodes(&on_b_side, &nodes), [true, false, false, true]);
    assert_eq!(on_b_side.left_out, projection.left_out);
}

async fn prekey(replica: &mut PersonalGraphReplica<MemoryBackend>, seed: u8) -> Op {
    let identity = InMemoryProvider::from_seed([seed; 32]);
    let (_, bundle) =
        stickleback::GroupSession::new(stickleback::GroupSessionId(GRAPH), &identity).unwrap();
    let event = PersonalGraphEvent::PublishPrekey {
        bundle: bundle.to_bytes().unwrap(),
    };
    replica.author(vec![event]).await.unwrap()
}

#[tokio::test]
async fn a_dropped_devices_later_pre_key_is_not_read() {
    let first = persona(1, CREATED, &[DEVICE_A, DEVICE_B]);
    let without_b = persona(1, LATER, &[DEVICE_A]);
    let (mut on_a, mut on_b) = (replica(&first[0]), replica(&first[1]));
    let a_opening = present(&mut on_a, &first[0]).await;
    let b_opening = present(&mut on_b, &first[1]).await;
    take(&on_b, &[&a_opening]).await;
    let before = prekey(&mut on_b, 0x61).await;
    take(&on_a, &[&b_opening, &before]).await;
    present(&mut on_a, &without_b[0]).await;
    let after = prekey(&mut on_b, 0x62).await;
    take(&on_a, &[&after]).await;

    let steps = key_agreement(&on_a.sync_store(), GRAPH).await.unwrap();
    let read: Vec<[u8; 32]> = steps.iter().map(|step| step.operation).collect();
    assert_eq!(read, [*before.hash.as_bytes()]);
    let projection = on_a.projection_with(&StatementFold).await.unwrap();
    assert_eq!(projection.left_out, left_out(&[&after]));
    let folded: Vec<[u8; 32]> = projection.key_agreement.iter().map(|step| step.operation).collect();
    assert_eq!(folded, read);
}

#[tokio::test]
async fn an_operation_the_check_refuses_is_left_out_and_named() {
    let device = persona(1, CREATED, &[DEVICE_A]).remove(0);
    let mut on_a = replica(&device);
    let opening = present(&mut on_a, &device).await;
    let writer = device.writer();
    let ring = keyring();
    let sealed_ext = PersonalGraphExt {
        encryption: PersonalEncryption::GroupV1,
        ..listed_ext(1)
    };
    let body = sealed_body(&ring, &plain_record(vec![device.event()]));
    let sealed = signed(&writer, sealed_ext, &body, 1, Some(*opening.hash.as_bytes()));
    let address = "https://after.test/";
    let body = encode_cbor(&plain_record(vec![add_node(0xa2, address)])).unwrap();
    let after = signed(&writer, listed_ext(1), &body, 2, Some(*sealed.hash.as_bytes()));

    let mut reader = observer(1);
    take(&reader, &[&opening, &sealed, &after]).await;
    reader.set_keyring(ring);
    let projection = reader.projection_with(&StatementFold).await.unwrap();
    let named = LeftOut {
        operation: *sealed.hash.as_bytes(),
        author: public(DEVICE_A.author),
        reason: "sealed-presentation",
    };
    assert_eq!(projection.left_out, [named]);
    assert_eq!(shown_nodes(&projection, &[0xa2]), [true]);
    assert!(projection.graph_writers.is_listed(&public(DEVICE_A.author)));
}

#[tokio::test]
async fn a_replaced_roots_devices_are_dropped_and_cannot_come_back() {
    let stolen = persona_by_root(1, 30, CREATED, &[DEVICE_B]);
    let restored = persona_by_root(1, 31, LATER, &[DEVICE_A]);
    let (mut on_a, mut on_b) = (replica(&restored[0]), replica(&stolen[0]));
    let b_opening = present(&mut on_b, &stolen[0]).await;
    let seen = add(&mut on_b, 0xb1).await;
    take(&on_a, &[&b_opening, &seen]).await;
    let projection = on_a.projection_with(&StatementFold).await.unwrap();
    assert_eq!(shown_nodes(&projection, &[0xb1]), [true]);
    assert_eq!(projection.graph_writers.master_of(&public(DEVICE_B.author)), Some(public(1)));

    present(&mut on_a, &restored[0]).await;
    let unseen = add(&mut on_b, 0xb2).await;
    let mut again = persona_by_root(1, 30, CREATED, &[DEVICE_B]);
    again.extend(persona_by_root(1, 30, CREATED, &[DEVICE_A, DEVICE_B]));
    let back = present(&mut on_b, &again[2]).await;
    let after = add(&mut on_b, 0xb3).await;
    take(&on_a, &[&unseen, &back, &after]).await;
    let projection = on_a.projection_with(&StatementFold).await.unwrap();
    assert_eq!(shown_nodes(&projection, &[0xb1, 0xb2, 0xb3]), [true, false, false]);
    assert!(!projection.graph_writers.is_listed(&public(DEVICE_B.author)));
    assert!(projection.graph_writers.is_listed(&public(DEVICE_A.author)));
}
