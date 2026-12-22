mod capture;
mod disk;
mod git;
mod recover;
mod review;

pub use capture::{Captured, OpenBuffer, Stamp, Withheld};
pub use disk::{Seen, SeenFile};
pub use git::Checkout;
pub use recover::{Decision, Outcome, Recovery};
pub use review::{BaseState, Review, Standing, Step};

use catchment::MereBlobRef;

pub trait Bodies {
    fn stage(&mut self, bytes: &[u8]) -> Result<MereBlobRef, String>;
    fn read(&mut self, body: &MereBlobRef) -> Result<Option<Vec<u8>>, String>;
}

#[cfg(test)]
mod tests;
