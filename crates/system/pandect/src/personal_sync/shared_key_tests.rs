use muniment::MemoryBackend;

use super::listed_fixtures::*;
use super::*;
use crate::test_surface::StatementFold;

type Op = Operation<PersonalGraphExt>;
type Replica = PersonalGraphReplica<MemoryBackend>;

fn pass(copy: &[u8]) -> PersonalGraphEvent {
    PersonalGraphEvent::PassSharedKey { copy: copy.to_vec() }
}

async fn present(replica: &mut Replica, device: &Device) -> Op {
    let (persona, device) = (&*device.persona_document, &*device.device_document);
    replica.present(persona, device).await.unwrap().unwrap()
}

async fn copies(replica: &Replica) -> Vec<Vec<u8>> {
    replica.projection_with(&StatementFold).await.unwrap().shared_keys
}

#[tokio::test]
async fn a_passed_copy_travels_sealed_and_is_read_once_by_a_machine_with_the_key() {
    let devices = persona(1, CREATED, &[DEVICE_A, DEVICE_B]);
    let (mut on_a, mut on_b) = (replica(&devices[0]), replica(&devices[1]));
    let ring = keyring();
    on_a.set_keyring(Arc::clone(&ring));
    let opening = present(&mut on_a, &devices[0]).await;
    let first = on_a.author(vec![pass(b"one")]).await.unwrap();
    let mixed = vec![pass(b"two"), add_node(1, "https://beside.test/"), pass(b"one")];
    let second = on_a.author(mixed).await.unwrap();
    for sealed in [&first, &second] {
        assert_eq!(sealed.header.extensions.encryption, PersonalEncryption::GroupV1);
    }
    for operation in [&opening, &first, &second] {
        on_b.accept(operation).await.unwrap();
    }
    assert!(copies(&on_b).await.is_empty(), "no key for the graph, nothing read");
    on_b.set_keyring(ring);
    assert_eq!(copies(&on_b).await, [b"one".to_vec(), b"two".to_vec()]);
    assert_eq!(copies(&on_a).await, copies(&on_b).await);
}

#[tokio::test]
async fn a_machine_dropped_from_the_list_passes_nothing_after_it() {
    let first = persona(1, CREATED, &[DEVICE_A, DEVICE_B]);
    let without_b = persona(1, LATER, &[DEVICE_A]);
    let (mut on_a, mut on_b) = (replica(&first[0]), replica(&first[1]));
    let a_opening = present(&mut on_a, &first[0]).await;
    let b_opening = present(&mut on_b, &first[1]).await;
    on_b.accept(&a_opening).await.unwrap();
    let before = on_b.author(vec![pass(b"while listed")]).await.unwrap();
    for operation in [&b_opening, &before] {
        on_a.accept(operation).await.unwrap();
    }
    present(&mut on_a, &without_b[0]).await;
    let after = on_b.author(vec![pass(b"after the drop")]).await.unwrap();
    on_a.accept(&after).await.unwrap();
    assert_eq!(copies(&on_a).await, [b"while listed".to_vec()]);
}

#[tokio::test]
async fn an_empty_or_oversized_copy_is_refused() {
    let device = persona(1, CREATED, &[DEVICE_A]).remove(0);
    let mut on_a = replica(&device);
    present(&mut on_a, &device).await;
    let largest = vec![7; MAX_SHARED_KEY_COPY_BYTES];
    let too_large = vec![7; MAX_SHARED_KEY_COPY_BYTES + 1];
    for refused in [&[][..], &too_large] {
        let error = on_a.author(vec![pass(refused)]).await.unwrap_err().to_string();
        assert!(error.contains("a shared key's copy"), "{error}");
    }
    on_a.author(vec![pass(&largest)]).await.unwrap();
    assert_eq!(copies(&on_a).await, [largest]);
}
