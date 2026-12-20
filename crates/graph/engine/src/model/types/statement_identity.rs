use super::*;

pub fn seed_statement_minter(salt: u64) {
    let _ = STATEMENT_MINTER_SALT.set(salt);
}

pub(super) fn statement_minter_salt() -> u64 {
    *STATEMENT_MINTER_SALT.get_or_init(|| {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let bytes = uuid::Uuid::new_v4();
            u64::from_le_bytes(bytes.as_bytes()[..8].try_into().expect("8 bytes"))
        }
        #[cfg(target_arch = "wasm32")]
        {
            0
        }
    })
}

pub fn mint_local_statement_id() -> String {
    let timestamp_ms = crate::model::clock::unix_epoch_millis();
    let salt = statement_minter_salt();
    let nonce = NEXT_LOCAL_STATEMENT_NONCE.fetch_add(1, Ordering::Relaxed);
    format!("{timestamp_ms:012x}-{salt:016x}-{nonce:016x}")
}
