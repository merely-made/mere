use std::path::{Path, PathBuf};

use sporran::PERSONAS_DIR;
use sporran::wallet_store::IDENTITY_DIR;

pub const SHARED_ROOT_ENV: &str = "MERE_ROOT";

const SHARED_DIR: &str = "mere";

pub fn shared_root() -> PathBuf {
    if let Some(root) = std::env::var_os(SHARED_ROOT_ENV) {
        return PathBuf::from(root);
    }
    dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(SHARED_DIR)
}

pub fn has_identity(root: &Path) -> bool {
    root.join(IDENTITY_DIR).is_dir() || root.join(PERSONAS_DIR).is_dir()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_override_wins_so_a_scenario_can_use_a_scratch_profile() {
        let scratch = tempfile::tempdir().unwrap();
        unsafe { std::env::set_var(SHARED_ROOT_ENV, scratch.path()) };
        assert_eq!(shared_root(), scratch.path());
        unsafe { std::env::remove_var(SHARED_ROOT_ENV) };
    }
}
