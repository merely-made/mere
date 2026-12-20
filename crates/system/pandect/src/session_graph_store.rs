use std::path::{Path, PathBuf};

use catchment::SessionId;

use crate::SESSIONS_DIR;

pub const GRAPH_FILE: &str = "graph.json";

pub fn session_graph_path(data_root: &Path, session_id: SessionId) -> PathBuf {
    data_root
        .join(SESSIONS_DIR)
        .join(session_id.as_uuid().to_string())
        .join(GRAPH_FILE)
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    #[test]
    fn session_graph_path_follows_the_sessions_convention() {
        let id = SessionId(Uuid::from_u128(0x4242));
        let path = session_graph_path(Path::new("/data"), id);
        let expected = Path::new("/data")
            .join("sessions")
            .join(id.as_uuid().to_string())
            .join("graph.json");
        assert_eq!(path, expected);
    }
}
