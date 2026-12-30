use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::history_page_settings::HistoryPageSettings;
use crate::network_settings::{NetworkSettings, is_unset};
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ShellbarEdge {
    #[default]
    Left,
    Right,
    Top,
    Bottom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OmnibarEnter {
    Graph,
    Web,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReaderColors {
    #[default]
    Theme,
    Warm,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FilterListChoice {
    pub on: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub badware: bool,
}

fn left_on(value: &bool) -> bool {
    *value
}

fn follows_theme(value: &ReaderColors) -> bool {
    *value == ReaderColors::Theme
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ApplicationSettings {
    #[serde(default = "default_tab_cap")]
    pub tab_cap: usize,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub document_history: BTreeMap<String, crate::document::Settings>,
    #[serde(flatten)]
    pub theme: Option<StoredTheme>,
    #[serde(skip_serializing_if = "left_on")]
    pub page_colors: bool,
    #[serde(skip_serializing_if = "follows_theme")]
    pub reader_colors: ReaderColors,
    #[serde(skip_serializing_if = "left_on")]
    pub gpu_map: bool,
    /// Local default for distant icons on crowded Maps. A view's override
    /// is not an application preference or a shared arrangement.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub adaptive_map_detail: bool,
    pub shellbar_edge: ShellbarEdge,
    pub shellbar_hidden: bool,
    pub disabled_engines: Vec<String>,
    pub document_typography: Option<serde_json::Value>,
    /// Local setting IDs and their chosen values. An absent key follows the system.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub preference_overrides: BTreeMap<String, String>,
    pub ui_zoom: f32,
    #[serde(default = "default_snapshot_idle_refresh")]
    pub snapshot_idle_refresh: bool,
    pub snapshot_byte_cap_mb: Option<u32>,
    #[serde(default = "default_cascade_budget")]
    pub cascade_budget: u32,
    #[serde(default = "default_recall_ngram_max_order")]
    pub recall_ngram_max_order: u8,
    #[serde(default)]
    pub recall_vector_weight: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub omnibar_enter_page: Option<OmnibarEnter>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub omnibar_enter_map: Option<OmnibarEnter>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub omnibar_search: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub omnibar_search_template: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub key_chords: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub device_label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page_cache_mb: Option<u32>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub filter_lists: BTreeMap<String, FilterListChoice>,
    #[serde(skip_serializing_if = "left_on")]
    pub filter_lists_update: bool,
    #[serde(skip_serializing_if = "is_unset")]
    pub network: NetworkSettings,
    #[serde(skip_serializing_if = "is_unset")]
    pub history_page: HistoryPageSettings,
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
            page_colors: true,
            reader_colors: ReaderColors::Theme,
            gpu_map: true,
            adaptive_map_detail: false,
            shellbar_edge: ShellbarEdge::default(),
            shellbar_hidden: false,
            disabled_engines: Vec::new(),
            document_typography: None,
            preference_overrides: BTreeMap::new(),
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
            device_label: None,
            page_cache_mb: None,
            filter_lists: BTreeMap::new(),
            filter_lists_update: true,
            network: NetworkSettings::default(),
            history_page: HistoryPageSettings::default(),
        }
    }
}

pub const APPLICATION_SETTINGS_DIR: &str = "application";
pub const APPLICATION_SETTINGS_FILENAME: &str = "settings.json";

pub fn application_settings_path(data_root: &Path) -> PathBuf {
    data_root
        .join(APPLICATION_SETTINGS_DIR)
        .join(APPLICATION_SETTINGS_FILENAME)
}

pub fn save_application_settings(
    data_root: &Path,
    settings: &ApplicationSettings,
) -> io::Result<()> {
    let target = application_settings_path(data_root);
    let json = serde_json::to_string_pretty(settings)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    muniment::atomic_file::write_bytes_with_backup(&target, json.as_bytes())
}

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
            page_colors: false,
            reader_colors: ReaderColors::Warm,
            gpu_map: false,
            adaptive_map_detail: true,
            shellbar_edge: ShellbarEdge::Right,
            shellbar_hidden: true,
            disabled_engines: vec!["scrying.web".into()],
            document_typography: Some(serde_json::json!({"scale": 1.15})),
            preference_overrides: BTreeMap::from([("preferences.motion".into(), "reduced".into())]),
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
            device_label: Some("o-pc".into()),
            page_cache_mb: Some(0),
            filter_lists: BTreeMap::from([(
                "https://lists.example/harm.txt".into(),
                FilterListChoice {
                    on: true,
                    badware: true,
                },
            )]),
            filter_lists_update: false,
            network: NetworkSettings {
                offline: true,
                ..NetworkSettings::default()
            },
            history_page: HistoryPageSettings {
                sessions: crate::history_page_settings::HistorySessions::Current,
                last_trail: false,
                list_rows: Some(10),
                trail_pages: Some(20),
                unfinished_percent: Some(80),
                ..HistoryPageSettings::default()
            },
        };
        save_application_settings(&root, &original).unwrap();
        assert_eq!(load_application_settings(&root).unwrap(), Some(original));
        assert!(application_settings_exist(&root));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn system_preferences_need_no_stored_overrides() {
        let settings: ApplicationSettings = serde_json::from_str("{}").unwrap();
        assert!(settings.preference_overrides.is_empty());
        let json = serde_json::to_value(settings).unwrap();
        assert!(json.get("preference_overrides").is_none());
    }

    #[test]
    fn missing_document_colour_choices_follow_the_theme_independently() {
        for json in [r#"{}"#, r#"{"theme_id":"theme:dark","theme_mode":"dark"}"#] {
            let settings: ApplicationSettings = serde_json::from_str(json).unwrap();
            assert!(settings.page_colors);
            assert_eq!(settings.reader_colors, ReaderColors::Theme);
        }
        let warm: ApplicationSettings = serde_json::from_str(r#"{"reader_colors":"warm"}"#).unwrap();
        assert!(warm.page_colors);
        assert_eq!(warm.reader_colors, ReaderColors::Warm);
        assert!(warm.theme.is_none());
        let off: ApplicationSettings = serde_json::from_str(r#"{"page_colors":false}"#).unwrap();
        assert!(!off.page_colors);
        assert_eq!(off.reader_colors, ReaderColors::Theme);
    }

    #[test]
    fn the_map_is_drawn_on_the_gpu_until_someone_turns_it_off() {
        let settings: ApplicationSettings = serde_json::from_str("{}").unwrap();
        assert!(settings.gpu_map);
        assert!(!settings.adaptive_map_detail);
        assert!(!serde_json::to_string(&settings).unwrap().contains("adaptive_map_detail"));
        let adaptive: ApplicationSettings =
            serde_json::from_str(r#"{"adaptive_map_detail":true}"#).unwrap();
        assert!(adaptive.adaptive_map_detail && adaptive.gpu_map);
        assert!(!serde_json::to_string(&settings).unwrap().contains("gpu_map"));
        let off: ApplicationSettings = serde_json::from_str(r#"{"gpu_map":false}"#).unwrap();
        assert!(!off.gpu_map);
        assert!(serde_json::to_string(&off).unwrap().contains("gpu_map"));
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
    fn only_filter_lists_that_someone_changed_are_in_the_file() {
        let mut settings: ApplicationSettings = serde_json::from_str("{}").unwrap();
        assert!(settings.filter_lists.is_empty());
        assert!(settings.filter_lists_update);
        let unset = serde_json::to_string(&settings).unwrap();
        assert!(!unset.contains("filter_lists"));
        let address = "https://lists.example/ads.txt";
        settings
            .filter_lists
            .insert(address.into(), FilterListChoice::default());
        let off = serde_json::to_value(&settings).unwrap();
        assert_eq!(
            off["filter_lists"],
            serde_json::json!({ address: { "on": false } })
        );
    }

    #[test]
    fn an_unset_page_cache_size_stays_out_of_the_file() {
        let settings: ApplicationSettings = serde_json::from_str("{}").unwrap();
        assert_eq!(settings.page_cache_mb, None);
        assert!(
            !serde_json::to_string(&settings)
                .unwrap()
                .contains("page_cache_mb")
        );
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

    fn unique_suffix() -> u128 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or_default()
    }
}
