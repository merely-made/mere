use std::fmt;

use serde::de::{MapAccess, Visitor};
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredTheme {
    pub theme_id: String,
    #[serde(default)]
    pub theme_mode: Option<String>,
    #[serde(default, skip_serializing_if = "FontStacks::is_empty")]
    pub fonts: FontStacks,
}

impl StoredTheme {
    pub fn new(theme_id: impl Into<String>, theme_mode: Option<String>) -> Self {
        Self {
            theme_id: theme_id.into(),
            theme_mode,
            fonts: FontStacks::default(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FontStacks(pub Vec<(String, Vec<String>)>);

impl FontStacks {
    pub fn is_empty(&self) -> bool {
        self.0.iter().all(|(_, stack)| stack.is_empty())
    }
}

impl Serialize for FontStacks {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.0.len()))?;
        for (role, stack) in &self.0 {
            map.serialize_entry(role, stack)?;
        }
        map.end()
    }
}

impl<'de> Deserialize<'de> for FontStacks {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Stacks;
        impl<'de> Visitor<'de> for Stacks {
            type Value = FontStacks;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a map from font role to family names")
            }
            fn visit_map<M: MapAccess<'de>>(self, mut access: M) -> Result<FontStacks, M::Error> {
                let mut stacks = Vec::new();
                while let Some(entry) = access.next_entry::<String, Vec<String>>()? {
                    stacks.push(entry);
                }
                Ok(FontStacks(stacks))
            }
        }
        deserializer.deserialize_map(Stacks)
    }
}
