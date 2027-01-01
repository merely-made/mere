#[cfg(feature = "replication")]
pub mod replica;
pub mod ids;
pub use ids::{GraphId, MereBlobRef, MereId, SessionId};

#[cfg(feature = "store")]
pub mod catalog;
#[cfg(feature = "store")]
pub mod custody;
#[cfg(feature = "store")]
pub mod paths;
#[cfg(feature = "store")]
pub mod retained_text;
#[cfg(feature = "store")]
pub mod sealed;
#[cfg(feature = "store")]
pub mod shared_root;
#[cfg(feature = "store")]
pub mod slot_guard;
#[cfg(feature = "store")]
pub mod store;

#[cfg(feature = "store")]
pub use catalog::{
    DomainId, MERE_RECORD_SCHEMA, MereRecord, RESERVOIR_INDEX_SCHEMA, RESERVOIR_INDEX_SLOT,
    ReservoirError,
};
#[cfg(feature = "store")]
pub use custody::{Custodied, StoreCustody};
#[cfg(feature = "store")]
pub use paths::{MERES_DIR, RESERVOIR_DB_FILENAME, RESERVOIR_DIR, mere_dir, reservoir_dir};
#[cfg(all(feature = "store", not(target_arch = "wasm32")))]
pub use paths::{open_mere_archive_backend, open_mere_backend, open_reservoir_backend};
#[cfg(all(feature = "store", not(target_arch = "wasm32")))]
pub use retained_text::open_mere_retained_backend;
#[cfg(feature = "store")]
pub use retained_text::{
    DEFAULT_KEPT_BYTES, KEEP_SETTING_SCHEMA, KEEP_SETTING_SLOT, KeepPageText, Keeping,
    MAX_KEPT_BYTES, PlainCustody, RETAINED_DB_FILENAME, RetainedCustody, RetainedText,
    retained_path,
};
#[cfg(feature = "store")]
pub use sealed::{SealedValues, SharedSealer};
#[cfg(feature = "store")]
pub use store::{MereApplicationAccess, ReservoirStore};
#[cfg(feature = "store")]
pub use store::homes::{Home, HomeAccess, HomeId, Replication};
