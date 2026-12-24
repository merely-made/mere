use std::fmt;

use serde::de::{self, Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};
use serde_json::{Map, Value};

use super::ProofError;

struct UniqueJson(Value);

impl<'de> Deserialize<'de> for UniqueJson {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(UniqueVisitor).map(Self)
    }
}

struct UniqueVisitor;

impl<'de> Visitor<'de> for UniqueVisitor {
    type Value = Value;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a JSON value with unique object members")
    }

    fn visit_bool<E: de::Error>(self, value: bool) -> Result<Value, E> {
        Ok(Value::Bool(value))
    }

    fn visit_i64<E: de::Error>(self, value: i64) -> Result<Value, E> {
        Ok(value.into())
    }

    fn visit_u64<E: de::Error>(self, value: u64) -> Result<Value, E> {
        Ok(value.into())
    }

    fn visit_f64<E: de::Error>(self, value: f64) -> Result<Value, E> {
        serde_json::Number::from_f64(value)
            .map(Value::Number)
            .ok_or_else(|| E::custom("non-finite number"))
    }

    fn visit_str<E: de::Error>(self, value: &str) -> Result<Value, E> {
        Ok(value.into())
    }

    fn visit_unit<E: de::Error>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }

    fn visit_seq<S: SeqAccess<'de>>(self, mut sequence: S) -> Result<Value, S::Error> {
        let mut values = Vec::new();
        while let Some(UniqueJson(value)) = sequence.next_element()? {
            values.push(value);
        }
        Ok(Value::Array(values))
    }

    fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Value, M::Error> {
        let mut values = Map::new();
        while let Some((key, UniqueJson(value))) = map.next_entry::<String, UniqueJson>()? {
            if values.insert(key.clone(), value).is_some() {
                return Err(de::Error::custom(format_args!(
                    "duplicate JSON member {key:?}"
                )));
            }
        }
        Ok(Value::Object(values))
    }
}

pub(super) fn parse(bytes: &[u8]) -> Result<Value, serde_json::Error> {
    serde_json::from_slice::<UniqueJson>(bytes).map(|value| value.0)
}

/// The text that RFC 8785 signs for an object.
pub(super) fn canonical(object: &Map<String, Value>) -> Result<String, ProofError> {
    object.values().try_for_each(exact)?;
    serde_json_canonicalizer::to_string(object).map_err(ProofError::Json)
}

/// RFC 8785 writes every number as a double, so an integer that no double holds would be signed
/// as its neighbour.
fn exact(value: &Value) -> Result<(), ProofError> {
    match value {
        Value::Number(number) => {
            let exact = match (number.as_i64(), number.as_u64()) {
                (Some(integer), _) => (integer as f64) as i128 == i128::from(integer),
                (_, Some(integer)) => (integer as f64) as i128 == i128::from(integer),
                _ => true,
            };
            exact
                .then_some(())
                .ok_or_else(|| ProofError::InexactNumber(number.to_string()))
        },
        Value::Array(items) => items.iter().try_for_each(exact),
        Value::Object(object) => object.values().try_for_each(exact),
        Value::Null | Value::Bool(_) | Value::String(_) => Ok(()),
    }
}

/// A proof that states a context signs the document under that one. Contexts that were added after
/// it are not part of what was signed, so they go.
pub(super) fn share_context(
    document: &mut Map<String, Value>,
    proof: &Map<String, Value>,
) -> Result<(), ProofError> {
    fn list(context: &Value) -> &[Value] {
        match context {
            Value::Array(contexts) => contexts,
            context => std::slice::from_ref(context),
        }
    }
    let Some(stated) = proof.get("@context") else {
        return Ok(());
    };
    match document.get_mut("@context") {
        Some(context) if list(context).starts_with(list(stated)) => {
            *context = stated.clone();
            Ok(())
        },
        _ => Err(ProofError::ContextMismatch),
    }
}
