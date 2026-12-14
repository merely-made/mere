// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Application-scoped settings.
//!
//! These values describe the installed application rather than one graph
//! session. They therefore live under the data root, not beside a session's
//! `graph.json`. Hosts choose the data root; this crate owns the typed shape
//! and the small atomic file operation.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::stored_theme::StoredTheme;

fn default_tab_cap() -> usize {
    12
}

fn default_ui_zoom() -> f32 {
    1.1
}

fn default_snapshot_idle_refresh() -> bool {
    true
}

fn default_recall_ngram_max_order() -> u8 {
    2
}

/// Which window edge the application shellbar is docked to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ShellbarEdge {
    #[default]
    Left,
    Right,
    Top,
    Bottom,
}

/// What Enter does with plain text typed into the Omnibar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OmnibarEnter {
    /// Find among the graph's own nodes.
    Graph,
    /// Search the web through the chosen provider.
    Web,
}

/// Typed application preferences.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ApplicationSettings {
    /// scope=application; movement=local-only; mutability=live; security=ordinary.
    #[serde(default = "default_tab_cap")]
    pub tab_cap: usize,
    /// scope=application; movement=local-only; mutability=restart-required; security=ordinary.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub document_history: BTreeMap<String, crate::document::Settings>,
    /// The chosen theme, stored as `theme_id`, `theme_mode` and `fonts` with
    /// the same bytes Tabard's `ThemeChoice` writes; the host converts (engine
    /// split D79). scope=application; movement=persona-synced opt-in;
    /// mutability=live; security=ordinary.
    #[serde(flatten)]
    pub theme: Option<StoredTheme>,
    /// scope=application; movement=local-only; mutability=live; security=ordinary.
    pub shellbar_edge: ShellbarEdge,
    /// scope=application; movement=local-only; mutability=live; security=ordinary.
    pub shellbar_hidden: bool,
    /// scope=application; movement=local-only; mutability=restart-required;
    /// security=ordinary.
    pub disabled_engines: Vec<String>,
    /// scope=application; movement=persona-synced opt-in; mutability=live;
    /// security=ordinary.
    pub document_typography: Option<serde_json::Value>,
    /// scope=application; movement=local-only; mutability=live; security=ordinary.
    pub ui_zoom: f32,
    /// scope=application; movement=local-only; mutability=live; security=ordinary.
    #[serde(default = "default_snapshot_idle_refresh")]
    pub snapshot_idle_refresh: bool,
    /// scope=application; movement=local-only; mutability=live; security=ordinary.
    pub snapshot_byte_cap_mb: Option<u32>,
    /// How many rounds one graph-behavior cascade may run before it is stopped
    /// and the behaviors still waking each other are named.
    ///
    /// scope=application; movement=local-only; mutability=live; security=ordinary.
    ///
    /// There is deliberately no "unlimited": an unbounded cascade is the
    /// condition the budget exists to report, so a way to switch the reporting
    /// off would be a way to hang the application quietly. The consumer floors
    /// this at 1 (`servitor::CascadeBudget::new`), so a drifted zero leaves
    /// behaviors working rather than silently disabling them.
    #[serde(default = "default_cascade_budget")]
    pub cascade_budget: u32,
    /// Highest cumulative token n-gram order for the application's derived
    /// phrase-recall vector space: 1 means words, 2 adds pairs, 3 adds triples.
    /// Changing it re-mints derived vectors; browsing history remains authority.
    ///
    /// scope=application; movement=local-only; mutability=live; security=ordinary.
    #[serde(default = "default_recall_ngram_max_order")]
    pub recall_ngram_max_order: u8,
    /// Phrase-vector weight relative to lexical BM25 during reciprocal-rank
    /// fusion. Zero disables the vector input and preserves lexical-only recall.
    ///
    /// scope=application; movement=local-only; mutability=live; security=ordinary.
    #[serde(default)]
    pub recall_vector_weight: f32,
    /// Enter on plain text when the Omnibar opened from a focused page.
    /// Unset means the host's shipped default, as for the three below.
    ///
    /// scope=application; movement=local-only; mutability=live; security=ordinary.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub omnibar_enter_page: Option<OmnibarEnter>,
    /// Enter on plain text when the Omnibar opened from the map or a pane.
    ///
    /// scope=application; movement=local-only; mutability=live; security=ordinary.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub omnibar_enter_map: Option<OmnibarEnter>,
    /// The web-search provider's id, from the host's own preset table.
    /// Unset means none: nothing is sent to a search service.
    ///
    /// scope=application; movement=local-only; mutability=live; security=ordinary.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub omnibar_search: Option<String>,
    /// A search address with `%s` where the query goes, read when the
    /// provider is the host's custom one.
    ///
    /// scope=application; movement=local-only; mutability=live; security=ordinary.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub omnibar_search_template: Option<String>,
    /// A person's keyboard chords, by the host's command id, as chord text
    /// such as `ctrl+l`. A missing entry means the host's shipped chord and
    /// an empty one means unbound; the host owns the ids and the text form.
    ///
    /// scope=application; movement=local-only; mutability=live; security=ordinary.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub key_chords: BTreeMap<String, String>,
    /// How wide the host's side drawer of tools is when docked, in layout
    /// pixels. Unset means the host's shipped width; the host bounds it.
    ///
    /// scope=application; movement=local-only; mutability=live; security=ordinary.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub drawer_width: Option<u32>,
    /// The least width the host's main area keeps beside a docked drawer, in
    /// layout pixels; a window that cannot keep it shows the drawer over the
    /// main area instead. Unset means the host's shipped floor.
    ///
    /// scope=application; movement=local-only; mutability=live; security=ordinary.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stage_floor: Option<u32>,
    /// Label every node on the Map while no more than this many are in view;
    /// more than that, the Map labels only the nodes it is attending to. Zero
    /// never labels them all. Unset means the host's shipped number.
    ///
    /// scope=application; movement=local-only; mutability=live; security=ordinary.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub map_label_limit: Option<u32>,
    /// Whether the Map labels every node while no more than the label limit
    /// are in view. Unset means the host's shipped choice (on); `Some(false)`
    /// is a choice.
    ///
    /// scope=application; movement=local-only; mutability=live; security=ordinary.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub map_label_all_when_few: Option<bool>,
    /// Whether a newly opened Overview goes on the host's main area (the
    /// Stage) instead of its side drawer. False, the default, is left out of
    /// the file and means the drawer.
    ///
    /// scope=application; movement=local-only; mutability=live; security=ordinary.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub overview_on_stage: bool,
    /// This machine's name for custody. It names the device identity the
    /// first time an app asks; until one is set, what needs a device key
    /// says so (persona document D97).
    ///
    /// scope=application; movement=local-only; mutability=restart-required;
    /// security=ordinary.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub device_label: Option<String>,
}

fn default_cascade_budget() -> u32 {
    4
}

impl Default for ApplicationSettings {
    fn default() -> Self {
        Self {
            tab_cap: default_tab_cap(),
            document_history: BTreeMap::new(),
            theme: None,
            shellbar_edge: ShellbarEdge::default(),
            shellbar_hidden: false,
            disabled_engines: Vec::new(),
            document_typography: None,
            ui_zoom: default_ui_zoom(),
            snapshot_idle_refresh: default_snapshot_idle_refresh(),
            snapshot_byte_cap_mb: None,
            cascade_budget: default_cascade_budget(),
            recall_ngram_max_order: default_recall_ngram_max_order(),
            recall_vector_weight: 0.0,
            omnibar_enter_page: None,
            omnibar_enter_map: None,
            omnibar_search: None,
            omnibar_search_template: None,
            key_chords: BTreeMap::new(),
            drawer_width: None,
            stage_floor: None,
            map_label_limit: None,
            map_label_all_when_few: None,
            overview_on_stage: false,
            device_label: None,
        }
    }
}

pub const APPLICATION_SETTINGS_DIR: &str = "application";
pub const APPLICATION_SETTINGS_FILENAME: &str = "settings.json";

/// Build `<data_root>/application/settings.json`.
pub fn application_settings_path(data_root: &Path) -> PathBuf {
    data_root
        .join(APPLICATION_SETTINGS_DIR)
        .join(APPLICATION_SETTINGS_FILENAME)
}

/// Replace application settings through the shared recoverable sidecar writer.
pub fn save_application_settings(
    data_root: &Path,
    settings: &ApplicationSettings,
) -> io::Result<()> {
    let target = application_settings_path(data_root);
    let json = serde_json::to_string_pretty(settings)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    muniment::atomic_file::write_bytes_with_backup(&target, json.as_bytes())
}

/// Load application settings, returning `None` when the application has not
/// written a settings file yet.
pub fn load_application_settings(data_root: &Path) -> io::Result<Option<ApplicationSettings>> {
    let path = application_settings_path(data_root);
    match fs::read_to_string(&path) {
        Ok(text) => serde_json::from_str(&text)
            .map(Some)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

pub fn application_settings_exist(data_root: &Path) -> bool {
    application_settings_path(data_root).exists()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_is_application_scoped() {
        assert_eq!(
            application_settings_path(Path::new("/data")),
            Path::new("/data/application/settings.json")
        );
    }

    #[test]
    fn stored_theme_fields_read_into_the_theme() {
        // Records from before the choice type held two optional strings,
        // written as nulls when unset.
        let unset: ApplicationSettings =
            serde_json::from_str(r#"{"tab_cap":24,"theme_id":null,"theme_mode":null}"#).unwrap();
        assert_eq!(unset.theme, None);
        let set: ApplicationSettings =
            serde_json::from_str(r#"{"theme_id":"theme:dark","theme_mode":"dark"}"#).unwrap();
        assert_eq!(
            set.theme,
            Some(StoredTheme::new("theme:dark", Some("dark".into())))
        );
        let id_only: ApplicationSettings =
            serde_json::from_str(r#"{"theme_id":"theme:light"}"#).unwrap();
        assert_eq!(id_only.theme, Some(StoredTheme::new("theme:light", None)));
        let absent: ApplicationSettings = serde_json::from_str("{}").unwrap();
        assert_eq!(absent.theme, None);
    }

    #[test]
    fn the_theme_keeps_the_bytes_tabards_choice_wrote() {
        // Written by this store before D79, when the field was
        // `Option<tabard::ThemeChoice>`: fonts in role order, a null mode.
        for fixture in [
            include_str!("../tests/fixtures/application_settings_theme_fonts.json"),
            include_str!("../tests/fixtures/application_settings_theme_unmoded.json"),
        ] {
            let settings: ApplicationSettings = serde_json::from_str(fixture).unwrap();
            assert!(settings.theme.is_some());
            assert_eq!(
                serde_json::to_string_pretty(&settings).unwrap(),
                fixture.trim_end()
            );
        }
        let fonts: ApplicationSettings = serde_json::from_str(include_str!(
            "../tests/fixtures/application_settings_theme_fonts.json"
        ))
        .unwrap();
        let theme = fonts.theme.unwrap();
        assert_eq!(theme.theme_mode.as_deref(), Some("dark"));
        assert_eq!(theme.fonts.0[0].0, "interface");
        assert_eq!(theme.fonts.0[1].1, ["Iosevka", "monospace"]);
    }

    #[test]
    fn save_then_load_round_trips() {
        let root = std::env::temp_dir().join(format!(
            "mere-application-settings-{}-{}",
            std::process::id(),
            unique_suffix()
        ));
        let original = ApplicationSettings {
            tab_cap: 24,
            document_history: BTreeMap::from([(
                "turnstone.personal".into(),
                crate::document::Settings {
                    quota_bytes: Some(1_048_576),
                    ..Default::default()
                },
            )]),
            theme: Some(StoredTheme::new("theme:dark", Some("dark".into()))),
            shellbar_edge: ShellbarEdge::Right,
            shellbar_hidden: true,
            disabled_engines: vec!["scrying.web".into()],
            document_typography: Some(serde_json::json!({"scale": 1.15})),
            ui_zoom: 1.2,
            snapshot_idle_refresh: false,
            snapshot_byte_cap_mb: Some(32),
            cascade_budget: 2,
            recall_ngram_max_order: 3,
            recall_vector_weight: 1.5,
            omnibar_enter_page: Some(OmnibarEnter::Web),
            omnibar_enter_map: Some(OmnibarEnter::Graph),
            omnibar_search: Some("custom".into()),
            omnibar_search_template: Some("https://search.example/?q=%s".into()),
            key_chords: BTreeMap::from([("browser.reload".into(), "f5".into())]),
            drawer_width: Some(360),
            stage_floor: Some(640),
            map_label_limit: Some(25),
            map_label_all_when_few: Some(false),
            overview_on_stage: true,
            device_label: Some("o-pc".into()),
        };
        save_application_settings(&root, &original).unwrap();
        assert_eq!(load_application_settings(&root).unwrap(), Some(original));
        assert!(application_settings_exist(&root));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn older_json_receives_safe_recall_defaults() {
        let settings: ApplicationSettings = serde_json::from_str("{}").unwrap();
        assert_eq!(settings.recall_ngram_max_order, 2);
        assert_eq!(settings.recall_vector_weight, 0.0);
    }

    #[test]
    fn unset_omnibar_settings_stay_out_of_the_file() {
        let settings: ApplicationSettings = serde_json::from_str("{}").unwrap();
        assert_eq!(settings.omnibar_enter_page, None);
        assert_eq!(settings.omnibar_search, None);
        assert!(
            !serde_json::to_string(&settings)
                .unwrap()
                .contains("omnibar")
        );
        let chosen: ApplicationSettings =
            serde_json::from_str(r#"{"omnibar_enter_page":"web","omnibar_search":"kagi"}"#)
                .unwrap();
        assert_eq!(chosen.omnibar_enter_page, Some(OmnibarEnter::Web));
        assert_eq!(chosen.omnibar_search.as_deref(), Some("kagi"));
    }

    #[test]
    fn key_chords_default_empty_and_keep_an_unbound_entry() {
        let settings: ApplicationSettings = serde_json::from_str("{}").unwrap();
        assert!(settings.key_chords.is_empty());
        assert!(
            !serde_json::to_string(&settings)
                .unwrap()
                .contains("key_chords")
        );
        let bound: ApplicationSettings =
            serde_json::from_str(r#"{"key_chords":{"browser.keep":"","browser.reload":"f5"}}"#)
                .unwrap();
        assert_eq!(bound.key_chords["browser.keep"], "");
        let reread: ApplicationSettings =
            serde_json::from_str(&serde_json::to_string(&bound).unwrap()).unwrap();
        assert_eq!(reread.key_chords, bound.key_chords);
    }

    #[test]
    fn unset_drawer_settings_stay_out_of_the_file() {
        let settings: ApplicationSettings = serde_json::from_str("{}").unwrap();
        assert_eq!(settings.drawer_width, None);
        assert_eq!(settings.stage_floor, None);
        let written = serde_json::to_string(&settings).unwrap();
        assert!(!written.contains("drawer_width") && !written.contains("stage_floor"));
        let chosen: ApplicationSettings =
            serde_json::from_str(r#"{"drawer_width":360,"stage_floor":640}"#).unwrap();
        assert_eq!(chosen.drawer_width, Some(360));
        assert_eq!(chosen.stage_floor, Some(640));
        let reread: ApplicationSettings =
            serde_json::from_str(&serde_json::to_string(&chosen).unwrap()).unwrap();
        assert_eq!(reread, chosen);
    }

    #[test]
    fn an_unset_map_label_limit_stays_out_of_the_file() {
        let settings: ApplicationSettings = serde_json::from_str("{}").unwrap();
        assert_eq!(settings.map_label_limit, None);
        assert!(!serde_json::to_string(&settings).unwrap().contains("map_label_limit"));
        let chosen: ApplicationSettings = serde_json::from_str(r#"{"map_label_limit":0}"#).unwrap();
        assert_eq!(chosen.map_label_limit, Some(0), "zero is a choice, not unset");
        let reread: ApplicationSettings =
            serde_json::from_str(&serde_json::to_string(&chosen).unwrap()).unwrap();
        assert_eq!(reread, chosen);
    }

    #[test]
    fn an_unset_map_label_all_when_few_stays_out_of_the_file() {
        let settings: ApplicationSettings = serde_json::from_str("{}").unwrap();
        assert_eq!(settings.map_label_all_when_few, None);
        assert!(!serde_json::to_string(&settings).unwrap().contains("map_label_all_when_few"));
        let chosen: ApplicationSettings =
            serde_json::from_str(r#"{"map_label_all_when_few":false}"#).unwrap();
        assert_eq!(chosen.map_label_all_when_few, Some(false), "off is a choice, not unset");
        let reread: ApplicationSettings =
            serde_json::from_str(&serde_json::to_string(&chosen).unwrap()).unwrap();
        assert_eq!(reread, chosen);
    }

    #[test]
    fn an_unset_overview_placement_stays_out_of_the_file() {
        let settings: ApplicationSettings = serde_json::from_str("{}").unwrap();
        assert!(!settings.overview_on_stage);
        assert!(!serde_json::to_string(&settings).unwrap().contains("overview_on_stage"));
        let chosen: ApplicationSettings =
            serde_json::from_str(r#"{"overview_on_stage":true}"#).unwrap();
        assert!(chosen.overview_on_stage);
        let reread: ApplicationSettings =
            serde_json::from_str(&serde_json::to_string(&chosen).unwrap()).unwrap();
        assert_eq!(reread, chosen);
    }

    fn unique_suffix() -> u128 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or_default()
    }
}
