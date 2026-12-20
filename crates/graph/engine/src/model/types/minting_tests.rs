use super::*;

#[test]
fn statement_ids_carry_salt_and_stay_unique() {
    let a = mint_local_statement_id();
    let b = mint_local_statement_id();
    assert_ne!(a, b);
    let parts: Vec<&str> = a.split('-').collect();
    assert_eq!(parts.len(), 3, "ts-salt-counter shape: {a}");
    assert_eq!(parts[0].len(), 12);
    assert_eq!(parts[1].len(), 16);
    assert_eq!(parts[2].len(), 16);
    assert_ne!(parts[1], "0000000000000000", "native salt self-seeds");
    let b_parts: Vec<&str> = b.split('-').collect();
    assert_eq!(parts[1], b_parts[1], "salt is per-process stable");
}
