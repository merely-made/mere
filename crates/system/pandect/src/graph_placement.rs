use mere::model::legacy::LegacyResourceOriginResolution;
use mere::session::SessionGraph;
use muniment::Seq;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PlacementProfile {
    LegacySurfaceV1,
    RecordedStrataV1,
}

pub fn materialize_snapshot_with<G: SessionGraph>(
    snapshot: &G::Snapshot,
    placement: Option<PlacementProfile>,
) -> Result<G, String> {
    match placement {
        Some(PlacementProfile::RecordedStrataV1) => G::from_snapshot(snapshot, true),
        None => G::from_snapshot(snapshot, false),
        Some(PlacementProfile::LegacySurfaceV1) => {
            Err("legacy graph placement requires qualified replay".into())
        },
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SessionPlacement {
    pub baseline: PlacementProfile,
    pub legacy_journal_until: Option<Seq>,
    #[serde(default)]
    pub origins: Vec<LegacyResourceOriginResolution>,
}

impl SessionPlacement {
    pub fn recorded() -> Self {
        Self {
            baseline: PlacementProfile::RecordedStrataV1,
            legacy_journal_until: None,
            origins: Vec::new(),
        }
    }

    pub(crate) fn cutoff(&self) -> Seq {
        self.legacy_journal_until.unwrap_or(Seq(0))
    }
}
