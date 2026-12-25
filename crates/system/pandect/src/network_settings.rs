use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProxyChoice {
    #[default]
    System,
    None,
    Fixed,
    Script,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FixedProxySettings {
    pub address: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub for_https: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub except: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProxyScriptSettings {
    pub address: String,
    #[serde(skip_serializing_if = "is_unset")]
    pub or_direct: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PrivateNameSettings {
    pub on: bool,
    pub service: String,
    #[serde(skip_serializing_if = "is_unset")]
    pub or_system: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct NetworkSettings {
    #[serde(skip_serializing_if = "is_unset")]
    pub offline: bool,
    #[serde(skip_serializing_if = "is_unset")]
    pub proxy: ProxyChoice,
    #[serde(skip_serializing_if = "is_unset")]
    pub fixed: FixedProxySettings,
    #[serde(skip_serializing_if = "is_unset")]
    pub script: ProxyScriptSettings,
    #[serde(skip_serializing_if = "is_unset")]
    pub names: PrivateNameSettings,
}

pub(crate) fn is_unset<T: Default + PartialEq>(value: &T) -> bool {
    *value == T::default()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::ApplicationSettings;

    #[test]
    fn an_unset_network_stays_out_of_the_file_and_follows_the_computer() {
        let settings: ApplicationSettings = serde_json::from_str("{}").unwrap();
        assert_eq!(settings.network, NetworkSettings::default());
        assert_eq!(settings.network.proxy, ProxyChoice::System);
        assert!(
            !serde_json::to_string(&settings)
                .unwrap()
                .contains("network")
        );
    }

    #[test]
    fn what_someone_typed_stays_when_the_choice_moves_on() {
        let mut settings = ApplicationSettings {
            network: NetworkSettings {
                proxy: ProxyChoice::Fixed,
                fixed: FixedProxySettings {
                    address: "proxy.example:3128".into(),
                    except: "*.tree.example".into(),
                    ..Default::default()
                },
                names: PrivateNameSettings {
                    on: true,
                    service: "https://names.example/dns-query".into(),
                    or_system: false,
                },
                ..Default::default()
            },
            ..Default::default()
        };
        let typed = serde_json::to_value(&settings).unwrap()["network"].take();
        assert_eq!(
            typed,
            json!({
                "proxy": "fixed",
                "fixed": { "address": "proxy.example:3128", "except": "*.tree.example" },
                "names": { "on": true, "service": "https://names.example/dns-query" },
            })
        );
        settings.network.proxy = ProxyChoice::None;
        settings.network.names.on = false;
        let text = serde_json::to_string(&settings).unwrap();
        let again: ApplicationSettings = serde_json::from_str(&text).unwrap();
        assert_eq!(again, settings);
        assert_eq!(again.network.fixed.address, "proxy.example:3128");
        assert_eq!(
            again.network.names.service,
            "https://names.example/dns-query"
        );
    }
}
