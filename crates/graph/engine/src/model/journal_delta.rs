use std::fmt;
use std::marker::PhantomData;

use serde::de::{self, EnumAccess, IntoDeserializer, VariantAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::author::Author;
use super::persistence_edge::PersistedEdge;
use super::resource_record::PersistedResourceRecord;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ResourceDelta {
    ReplaySetResourceRecordById {
        resource_id: String,
        record: Option<PersistedResourceRecord>,
    },
    ReplaySetResourceEdgesByIds {
        from_resource_id: String,
        to_resource_id: String,
        edges: Vec<PersistedEdge>,
    },
}

impl ResourceDelta {
    pub const VARIANTS: &'static [&'static str] =
        &["ReplaySetResourceRecordById", "ReplaySetResourceEdgesByIds"];

    pub fn owns(tag: &str) -> bool {
        Self::VARIANTS.contains(&tag)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum JournalDelta<S> {
    Resource(ResourceDelta),
    Surface(S),
}

impl<S> From<ResourceDelta> for JournalDelta<S> {
    fn from(delta: ResourceDelta) -> Self {
        Self::Resource(delta)
    }
}

#[derive(
    Debug,
    Clone,
    PartialEq,
    Serialize,
    Deserialize,
    rkyv::Archive,
    rkyv::Serialize,
    rkyv::Deserialize,
)]
pub struct Attributed<D> {
    pub author: Author,
    pub delta: D,
}

impl<S: Serialize> Serialize for JournalDelta<S> {
    fn serialize<Z: Serializer>(&self, serializer: Z) -> Result<Z::Ok, Z::Error> {
        match self {
            Self::Resource(delta) => delta.serialize(serializer),
            Self::Surface(delta) => delta.serialize(serializer),
        }
    }
}

impl<'de, S: Deserialize<'de>> Deserialize<'de> for JournalDelta<S> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_enum("JournalDelta", ResourceDelta::VARIANTS, Route(PhantomData))
    }
}

struct Route<S>(PhantomData<S>);

impl<'de, S: Deserialize<'de>> Visitor<'de> for Route<S> {
    type Value = JournalDelta<S>;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a journal delta tagged by variant name")
    }

    fn visit_enum<A: EnumAccess<'de>>(self, data: A) -> Result<Self::Value, A::Error> {
        let (Tag(tag), variant) = data.variant::<Tag>()?;
        let replay = Replay {
            tag,
            variant,
            de: PhantomData,
        };
        if ResourceDelta::owns(&replay.tag) {
            ResourceDelta::deserialize(replay).map(JournalDelta::Resource)
        } else {
            S::deserialize(replay).map(JournalDelta::Surface)
        }
    }
}

struct Tag(String);

impl<'de> Deserialize<'de> for Tag {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_identifier(TagVisitor)
    }
}

struct TagVisitor;

impl Visitor<'_> for TagVisitor {
    type Value = Tag;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a variant name (journal deltas are tagged by name, not position)")
    }

    fn visit_str<E: de::Error>(self, v: &str) -> Result<Tag, E> {
        Ok(Tag(v.to_owned()))
    }

    fn visit_bytes<E: de::Error>(self, v: &[u8]) -> Result<Tag, E> {
        std::str::from_utf8(v)
            .map(|v| Tag(v.to_owned()))
            .map_err(|_| E::invalid_value(de::Unexpected::Bytes(v), &self))
    }
}

struct Replay<'de, A> {
    tag: String,
    variant: A,
    de: PhantomData<&'de ()>,
}

impl<'de, A: VariantAccess<'de>> Deserializer<'de> for Replay<'de, A> {
    type Error = A::Error;

    fn deserialize_any<W: Visitor<'de>>(self, visitor: W) -> Result<W::Value, Self::Error> {
        visitor.visit_enum(self)
    }

    serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string bytes byte_buf
        option unit unit_struct newtype_struct seq tuple tuple_struct map struct enum
        identifier ignored_any
    }
}

impl<'de, A: VariantAccess<'de>> EnumAccess<'de> for Replay<'de, A> {
    type Error = A::Error;
    type Variant = A;

    fn variant_seed<T: de::DeserializeSeed<'de>>(
        self,
        seed: T,
    ) -> Result<(T::Value, A), Self::Error> {
        let tag: de::value::StringDeserializer<A::Error> = self.tag.into_deserializer();
        Ok((seed.deserialize(tag)?, self.variant))
    }
}

#[cfg(test)]
#[path = "journal_delta_tests.rs"]
mod tests;
