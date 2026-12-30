use serde::{Deserialize, Serialize};

use crate::network_settings::is_unset;

fn left_on(value: &bool) -> bool {
    *value
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NewTileOpens {
    #[default]
    HistoryPage,
    AddressBar,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HistorySessions {
    #[default]
    All,
    Current,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HistoryPageSettings {
    #[serde(skip_serializing_if = "is_unset")]
    pub open: NewTileOpens,
    #[serde(skip_serializing_if = "is_unset")]
    pub sessions: HistorySessions,
    #[serde(skip_serializing_if = "left_on")]
    pub address_bar: bool,
    #[serde(skip_serializing_if = "left_on")]
    pub last_trail: bool,
    #[serde(skip_serializing_if = "left_on")]
    pub unfinished: bool,
    #[serde(skip_serializing_if = "left_on")]
    pub keep_coming_back: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub list_rows: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trail_pages: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unfinished_percent: Option<u8>,
}

impl Default for HistoryPageSettings {
    fn default() -> Self {
        Self {
            open: NewTileOpens::HistoryPage,
            sessions: HistorySessions::All,
            address_bar: true,
            last_trail: true,
            unfinished: true,
            keep_coming_back: true,
            list_rows: None,
            trail_pages: None,
            unfinished_percent: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::ApplicationSettings;

    #[test]
    fn an_unset_history_page_stays_out_of_the_file_and_old_files_load() {
        for fixture in [
            "{}",
            include_str!("../tests/fixtures/application_settings_theme_fonts.json"),
            include_str!("../tests/fixtures/application_settings_theme_unmoded.json"),
        ] {
            let settings: ApplicationSettings = serde_json::from_str(fixture).unwrap();
            assert_eq!(settings.history_page, HistoryPageSettings::default());
            assert_eq!(settings.history_page.open, NewTileOpens::HistoryPage);
            assert_eq!(settings.history_page.sessions, HistorySessions::All);
            assert!(settings.history_page.address_bar);
            assert!(settings.history_page.last_trail);
            assert!(settings.history_page.unfinished);
            assert!(settings.history_page.keep_coming_back);
            assert_eq!(settings.history_page.list_rows, None);
            assert_eq!(settings.history_page.trail_pages, None);
            assert_eq!(settings.history_page.unfinished_percent, None);
            assert!(
                !serde_json::to_string(&settings)
                    .unwrap()
                    .contains("history_page")
            );
        }
    }

    #[test]
    fn changed_history_page_fields_round_trip_without_writing_defaults() {
        let settings = ApplicationSettings {
            history_page: HistoryPageSettings {
                open: NewTileOpens::AddressBar,
                sessions: HistorySessions::Current,
                unfinished: false,
                list_rows: Some(8),
                trail_pages: Some(16),
                unfinished_percent: Some(85),
                ..HistoryPageSettings::default()
            },
            ..ApplicationSettings::default()
        };
        let written = serde_json::to_value(&settings).unwrap()["history_page"].clone();
        assert_eq!(
            written,
            json!({
                "open": "address_bar",
                "sessions": "current",
                "unfinished": false,
                "list_rows": 8,
                "trail_pages": 16,
                "unfinished_percent": 85,
            })
        );
        let text = serde_json::to_string(&settings).unwrap();
        let again: ApplicationSettings = serde_json::from_str(&text).unwrap();
        assert_eq!(again, settings);
        assert!(again.history_page.address_bar);
        assert!(again.history_page.last_trail);
        assert!(again.history_page.keep_coming_back);
    }
}
