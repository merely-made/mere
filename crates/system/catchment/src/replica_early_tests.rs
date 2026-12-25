use muniment::MemoryBackend;
use stickleback::{DataKeyring, GroupCiphertext};

use super::super::{SignedBy, entry};
use super::*;
use crate::MereId;

type Judged = Result<(), Refusal>;

fn log() -> DomainLog<MemoryBackend> {
    DomainLog::new(MereId(uuid::Uuid::from_u128(12)), MemoryBackend::new())
}

fn unknown(_: SignedBy, _: &GroupCiphertext) -> Judged {
    Err(Refusal::Unlisted("no list names it".into()))
}

fn clock_behind(_: SignedBy, _: &GroupCiphertext) -> Judged {
    Err(Refusal::NotBegun("tomorrow".into()))
}

fn listed(_: SignedBy, _: &GroupCiphertext) -> Judged {
    Ok(())
}

/// One machine's first `count` edits, each on the last.
fn written(seed: u8, count: usize) -> Vec<DomainOperation> {
    let machine = identity::Ed25519Keypair::from_seed([seed; 32]);
    let mut keys = DataKeyring::new();
    keys.rotate_random().unwrap();
    let (log, mut edits) = (log(), Vec::<DomainOperation>::new());
    for _ in 0..count {
        let sealed = keys.seal_random(b"edit").unwrap();
        let history: Vec<_> = edits.iter().map(entry).collect();
        let edit = log.sign_as_machine(&machine, [seed; 32], &history, &sealed);
        edits.push(edit.unwrap());
    }
    edits
}

async fn standing(log: &DomainLog<MemoryBackend>) -> (usize, usize, usize) {
    let taken = log.operations().await.unwrap().len();
    let waiting = log.pending_operations().await.unwrap().len();
    (taken, waiting, log.refused_operations().await.unwrap().len())
}

#[test]
fn edits_ahead_of_their_writers_documents_wait_unread_and_are_then_taken() {
    pollster::block_on(async {
        for early in [unknown, clock_behind] {
            let log = log();
            let edits = written(1, 3);
            for edit in edits.iter().rev().chain(&edits) {
                assert!(!log.accept(edit, early).await.unwrap());
            }
            assert_eq!(standing(&log).await, (0, 3, 0));
            assert_eq!(log.recover(early).await.unwrap(), 0);
            assert_eq!(standing(&log).await, (0, 3, 0));
            assert_eq!(log.recover(listed).await.unwrap(), 3);
            assert_eq!(standing(&log).await, (3, 0, 0));
            assert!(log.store.backend().list(HELD).await.unwrap().is_empty());
        }
    });
}

#[test]
fn an_edit_offered_again_once_listed_brings_the_held_ones_after_it() {
    pollster::block_on(async {
        let (log, edits) = (log(), written(1, 3));
        for edit in &edits {
            assert!(!log.accept(edit, unknown).await.unwrap());
        }
        assert!(log.accept(&edits[0], listed).await.unwrap());
        assert_eq!(standing(&log).await, (3, 0, 0));
    });
}

#[test]
fn a_removed_machine_is_refused_at_once_but_a_slow_clock_waits() {
    pollster::block_on(async {
        let (log, edits) = (log(), written(1, 2));
        assert!(log.accept(&edits[0], listed).await.unwrap());
        assert!(log.accept(&edits[1], unknown).await.is_err());
        assert_eq!(standing(&log).await, (1, 0, 0));
        assert!(!log.accept(&edits[1], clock_behind).await.unwrap());
        assert_eq!(standing(&log).await, (1, 1, 0));
    });
}

#[test]
fn a_plain_no_is_never_held() {
    pollster::block_on(async {
        let log = log();
        let no = |_: SignedBy, _: &GroupCiphertext| Err::<(), _>("not yours".to_string());
        assert!(log.accept(&written(1, 1)[0], no).await.is_err());
        assert_eq!(standing(&log).await, (0, 0, 0));

        assert!(!log.accept(&written(2, 1)[0], unknown).await.unwrap());
        assert_eq!(log.recover(no).await.unwrap(), 1);
        assert_eq!(standing(&log).await, (0, 0, 1));
    });
}

#[test]
fn held_edits_are_dropped_when_their_time_is_up() {
    pollster::block_on(async {
        let log = log().with_early(Early {
            keep: Duration::ZERO,
            ..Early::default()
        });
        for edit in written(1, 3) {
            assert!(!log.accept(&edit, unknown).await.unwrap());
        }
        assert_eq!(log.recover(unknown).await.unwrap(), 3);
        assert_eq!(standing(&log).await, (0, 0, 3));
    });
}

#[test]
fn only_so_many_wait_at_once() {
    pollster::block_on(async {
        let log_with = |most, most_bytes| {
            log().with_early(Early {
                most,
                most_bytes,
                ..Early::default()
            })
        };
        let edits = written(1, 3);
        let few = log_with(2, u64::MAX);
        assert!(!few.accept(&edits[0], unknown).await.unwrap());
        assert!(!few.accept(&edits[1], unknown).await.unwrap());
        assert!(few.accept(&edits[2], unknown).await.is_err());
        assert!(!few.accept(&edits[1], unknown).await.unwrap());
        assert_eq!(standing(&few).await, (0, 2, 0));
        assert!(log_with(9, 8).accept(&edits[0], unknown).await.is_err());
    });
}
