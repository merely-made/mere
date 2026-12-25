use identity::Ed25519Keypair;
use notochord::permits::{Access, Permit, Place, Reach, Unsigned, can_own, open_space};

use super::listed_fixtures::*;
use super::*;

fn signed_by(unsigned: Unsigned, key: &Ed25519Keypair) -> Permit {
    let signature = key.sign(unsigned.message()).to_bytes();
    unsigned.signed(signature).unwrap()
}

/// The first machine's permission over everything, and the second's under it.
fn two_permits() -> (Permit, Permit) {
    let owner = (0_u8..).map(key).find(|key| can_own(&key.public_key().to_bytes()));
    let owner = owner.unwrap();
    let space = owner.public_key().to_bytes();
    let first = open_space(space, Access::Write, public(DEVICE_A.author)).unwrap();
    let first = signed_by(first, &owner);
    let reach = Reach {
        writer: None,
        place: Place::new(&["turnstone"]).unwrap(),
        from_ms: 1_798_070_400_000,
        until_ms: Some(1_800_662_400_000),
    };
    let second = first.narrow(&reach, public(DEVICE_B.author)).unwrap();
    let second = signed_by(second, &key(DEVICE_A.author));
    (first, second)
}

fn give(permit: &Permit) -> PersonalGraphEvent {
    PersonalGraphEvent::GivePermit {
        permit: permit.to_bytes(),
    }
}

#[tokio::test]
async fn a_given_permission_reaches_every_machine_by_its_holder() {
    let devices = persona(1, CREATED, &[DEVICE_A, DEVICE_B]);
    let (mut giver, other) = (replica(&devices[0]), replica(&devices[1]));
    giver.set_keyring(keyring());
    let (first, second) = two_permits();
    let shown = giver
        .present(&devices[0].persona_document, &devices[0].device_document)
        .await
        .unwrap()
        .unwrap();
    let given = giver.author(vec![give(&first), give(&second)]).await.unwrap();
    assert!(given.header.extensions.encryption.is_plaintext());
    for operation in [&shown, &given] {
        other.accept(operation).await.unwrap();
    }
    let writers = graph_writers(&other.sync_store(), GRAPH).await.unwrap();
    let permits = writers.permits();
    let (a, b) = (public(DEVICE_A.author), public(DEVICE_B.author));
    assert_eq!(permits.held_by(&a), [first.clone()]);
    assert_eq!(permits.held_by(&b), [second.clone()]);
    assert!(permits.held_by(&[9; 32]).is_empty());
    assert_eq!(permits.through(&a).count(), 2);
    assert_eq!(permits.through(&b).collect::<Vec<_>>(), [&second]);
    assert!(permits.holds(&first));
    assert_eq!(writers.authors_of(&public(1)).collect::<Vec<_>>(), [a]);
}

#[tokio::test]
async fn a_permission_that_does_not_check_or_brings_content_is_refused() {
    let device = persona(1, CREATED, &[DEVICE_A]).remove(0);
    let mut giver = replica(&device);
    giver
        .present(&device.persona_document, &device.device_document)
        .await
        .unwrap();
    let (first, _) = two_permits();
    let mut altered = first.to_bytes();
    *altered.last_mut().unwrap() ^= 1;
    let altered = PersonalGraphEvent::GivePermit { permit: altered };
    assert!(giver.author(vec![altered]).await.is_err());
    let mixed = vec![give(&first), add_node(1, "https://private.test/")];
    let refused = giver.author(mixed).await.unwrap_err().to_string();
    assert!(refused.contains("carries nothing else"), "{refused}");
    let writers = graph_writers(&giver.sync_store(), GRAPH).await.unwrap();
    assert_eq!(*writers.permits(), GraphPermits::default());
}
