//! The keys a persona's machines share, as its personal graph carries them: one sealed
//! copy per event (machine joining D21 and D25). Custody seals a copy and opens it;
//! nothing here can, so a reader of the graph learns only that there is one more.
use stickleback::Reject;

/// Room for an imported Gemini certificate and key (D31), including the epoch seal.
pub const MAX_SHARED_KEY_COPY_BYTES: usize = 64 * 1024;

pub(super) fn validate(copy: &[u8]) -> Result<(), Reject> {
    if copy.is_empty() || copy.len() > MAX_SHARED_KEY_COPY_BYTES {
        return Err(Reject::new(
            "shared-key-copy-size",
            format!("a shared key's copy is 1..={MAX_SHARED_KEY_COPY_BYTES} bytes"),
        ));
    }
    Ok(())
}

/// Keeps each copy once, in the order the graph's history gives.
pub(super) fn keep(copies: &mut Vec<Vec<u8>>, copy: &[u8]) {
    if !copies.iter().any(|held| held == copy) {
        copies.push(copy.to_vec());
    }
}
