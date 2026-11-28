// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Records as literal statements (declared-lens D49): one XSD-typed literal per
//! field, a missing field meaning unknown or absent, each non-empty contact
//! list one `rdf:JSON` literal. Reading rebuilds the record exactly and then
//! writes it again: statements that are not the record's own canonical form
//! are refused, so a record has one spelling and its address stays blake3
//! over its JSON.

use std::collections::BTreeMap;

use dramatis::birth::{
    BIRTH_FACTS_SCHEMA, BirthFacts, BirthPlace, BirthTime, CivilDate, FactSource,
};
use dramatis::subject::SubjectRef;
use gaz::Contact;
use mere::model::{GraphScope, NodeProperty};
use mere::profile::intern::TermId;
use serde_json::{Map, Value};

use crate::vocab::{
    self, RDF_JSON, XSD_DATE, XSD_INT, XSD_TIME, XSD_UNSIGNED_INT, XSD_UNSIGNED_LONG, ids,
};

/// One field as a literal: its predicate, lexical value and datatype.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field {
    pub predicate: TermId,
    pub value: String,
    pub datatype: Option<&'static str>,
}

fn field(predicate: TermId, value: impl Into<String>, datatype: Option<&'static str>) -> Field {
    Field {
        predicate,
        value: value.into(),
        datatype,
    }
}

/// A birth record's literals. Its subject is an edge, and its schema is the
/// one `dramatis:BirthFacts` names.
pub fn birth_fields(facts: &BirthFacts) -> Vec<Field> {
    let date = facts.date;
    let mut fields = vec![field(
        ids::BIRTH_DATE,
        format!("{:04}-{:02}-{:02}", date.year, date.month, date.day),
        Some(XSD_DATE),
    )];
    let clock = |hour: u8, minute: u8, second: u8| {
        field(
            ids::BIRTH_TIME,
            format!("{hour:02}:{minute:02}:{second:02}"),
            Some(XSD_TIME),
        )
    };
    match facts.time {
        BirthTime::Unknown => {},
        BirthTime::Known {
            hour,
            minute,
            second,
        } => fields.push(clock(hour, minute, second)),
        BirthTime::Approximate {
            hour,
            minute,
            second,
            uncertainty_seconds,
        } => {
            fields.push(clock(hour, minute, second));
            fields.push(field(
                ids::UNCERTAINTY_SECONDS,
                uncertainty_seconds.to_string(),
                Some(XSD_UNSIGNED_INT),
            ));
        },
    }
    if let Some(place) = &facts.place {
        fields.push(field(ids::PLACE_LABEL, &place.label, None));
        if let Some(latitude) = place.latitude_microdegrees {
            fields.push(field(
                ids::LATITUDE_MICRODEGREES,
                latitude.to_string(),
                Some(XSD_INT),
            ));
        }
        if let Some(longitude) = place.longitude_microdegrees {
            fields.push(field(
                ids::LONGITUDE_MICRODEGREES,
                longitude.to_string(),
                Some(XSD_INT),
            ));
        }
        fields.push(field(ids::PLACE_PRECISION, &place.precision, None));
    }
    if let Some(timezone) = &facts.timezone {
        fields.push(field(ids::TIMEZONE, timezone, None));
    }
    fields.push(field(ids::SOURCE_LABEL, &facts.source.label, None));
    if let Some(reference) = &facts.source.reference {
        fields.push(field(ids::SOURCE_REFERENCE, reference, None));
    }
    fields
}

/// The birth facts `fields` and `subject` state, refused unless writing them
/// again gives exactly `fields`.
pub fn birth_from(subject: SubjectRef, fields: &[Field]) -> Result<BirthFacts, String> {
    let mut held = by_predicate(fields)?;
    let mut take = |id| held.remove(&id).map(|f: Field| f.value);
    let date = take(ids::BIRTH_DATE).ok_or("birth record states no date")?;
    let date = match numbers(&date, '-').as_slice() {
        [year, month, day] => CivilDate {
            year: i32::try_from(*year).map_err(err)?,
            month: u8::try_from(*month).map_err(err)?,
            day: u8::try_from(*day).map_err(err)?,
        },
        _ => return Err("birth date is not a civil date".into()),
    };
    let time = match (take(ids::BIRTH_TIME), take(ids::UNCERTAINTY_SECONDS)) {
        (None, None) => BirthTime::Unknown,
        (None, Some(_)) => return Err("an uncertainty needs a birth time".into()),
        (Some(clock), uncertainty) => {
            let [hour, minute, second] = match numbers(&clock, ':').as_slice() {
                [h, m, s] => [*h, *m, *s].map(|v| u8::try_from(v).unwrap_or(u8::MAX)),
                _ => return Err("birth time is not a clock time".into()),
            };
            match uncertainty {
                None => BirthTime::Known {
                    hour,
                    minute,
                    second,
                },
                Some(seconds) => BirthTime::Approximate {
                    hour,
                    minute,
                    second,
                    uncertainty_seconds: seconds.parse().map_err(err)?,
                },
            }
        },
    };
    let latitude = take(ids::LATITUDE_MICRODEGREES);
    let longitude = take(ids::LONGITUDE_MICRODEGREES);
    let place = match (take(ids::PLACE_LABEL), take(ids::PLACE_PRECISION)) {
        (Some(label), Some(precision)) => Some(BirthPlace {
            label,
            latitude_microdegrees: latitude.map(|v| v.parse()).transpose().map_err(err)?,
            longitude_microdegrees: longitude.map(|v| v.parse()).transpose().map_err(err)?,
            precision,
        }),
        (None, None) if latitude.is_none() && longitude.is_none() => None,
        _ => return Err("a birthplace needs its label and precision".into()),
    };
    let facts = BirthFacts {
        schema: BIRTH_FACTS_SCHEMA.into(),
        subject,
        date,
        time,
        place,
        timezone: take(ids::TIMEZONE),
        source: FactSource {
            label: take(ids::SOURCE_LABEL).ok_or("birth record states no source")?,
            reference: take(ids::SOURCE_REFERENCE),
        },
    };
    if !held.is_empty() {
        return Err("birth record holds a contact field".into());
    }
    facts.validate().map_err(err)?;
    canonical(fields, &birth_fields(&facts))?;
    Ok(facts)
}

/// A contact field: its key in the contact's JSON, its predicate, and whether
/// it is a list stated as one `rdf:JSON` literal.
const CONTACT_FIELDS: [(&str, TermId, Kind); 8] = [
    ("petname", ids::PETNAME, Kind::Text),
    ("root_line", ids::ROOT_LINE, Kind::List),
    ("attested", ids::ATTESTED, Kind::List),
    ("handles", ids::HANDLES, Kind::List),
    ("endpoints", ids::ENDPOINTS, Kind::List),
    ("tier", ids::TIER, Kind::Text),
    ("last_contact_ms", ids::LAST_CONTACT_MS, Kind::Millis),
    ("note", ids::NOTE, Kind::Text),
];

#[derive(Clone, Copy)]
enum Kind {
    Text,
    List,
    Millis,
}

/// A contact's literals. Its anchor is in its subject's IRI.
pub fn contact_fields(contact: &Contact) -> Result<Vec<Field>, String> {
    let Value::Object(object) = serde_json::to_value(contact).map_err(err)? else {
        return Err("a contact is not a JSON object".into());
    };
    if let Some(key) = object
        .keys()
        .find(|key| *key != "anchor" && !CONTACT_FIELDS.iter().any(|(name, ..)| name == key))
    {
        return Err(format!(
            "contact field {key} is unknown to the dramatis pack"
        ));
    }
    let mut fields = Vec::new();
    for (key, predicate, kind) in CONTACT_FIELDS {
        match (kind, object.get(key)) {
            (_, None | Some(Value::Null)) => {},
            (Kind::List, Some(Value::Array(items))) if items.is_empty() => {},
            (Kind::List, Some(list @ Value::Array(_))) => {
                fields.push(field(predicate, list.to_string(), Some(RDF_JSON)));
            },
            (Kind::Text, Some(Value::String(text))) => fields.push(field(predicate, text, None)),
            (Kind::Millis, Some(Value::Number(ms))) if ms.is_u64() => {
                fields.push(field(predicate, ms.to_string(), Some(XSD_UNSIGNED_LONG)));
            },
            _ => return Err(format!("contact field {key} has an unexpected shape")),
        }
    }
    Ok(fields)
}

/// The contact `fields` and its subject state, refused unless writing it
/// again gives exactly `fields`.
pub fn contact_from(subject: &SubjectRef, fields: &[Field]) -> Result<Contact, String> {
    let SubjectRef::Contact { anchor, .. } = subject else {
        return Err("contact record must name a scoped contact".into());
    };
    let mut held = by_predicate(fields)?;
    let mut object = Map::new();
    object.insert("anchor".into(), serde_json::to_value(anchor).map_err(err)?);
    for (key, predicate, kind) in CONTACT_FIELDS {
        let value = match (kind, held.remove(&predicate)) {
            (Kind::List, None) => Value::Array(Vec::new()),
            (_, None) => Value::Null,
            (Kind::Text, Some(f)) => Value::String(f.value),
            (Kind::List, Some(f)) => serde_json::from_str(&f.value).map_err(err)?,
            (Kind::Millis, Some(f)) => Value::from(f.value.parse::<u64>().map_err(err)?),
        };
        object.insert(key.into(), value);
    }
    if !held.is_empty() {
        return Err("contact record holds a birth field".into());
    }
    let contact: Contact = serde_json::from_value(Value::Object(object)).map_err(err)?;
    canonical(fields, &contact_fields(&contact)?)?;
    Ok(contact)
}

/// A record's literals as the properties its resource holds, each with the
/// handle `<record>#<local name>`, so two replicas write the same rows.
pub fn properties(record: &str, fields: &[Field]) -> Vec<NodeProperty> {
    fields
        .iter()
        .map(|f| {
            let predicate = vocab::iri(f.predicate);
            NodeProperty {
                statement_id: handle(record, predicate),
                predicate: predicate.to_owned(),
                value: f.value.clone(),
                datatype: f.datatype.map(str::to_owned),
                lang: None,
                graph_scope: GraphScope::Default,
                provenance_iri: None,
                asserted_at_ms: None,
            }
        })
        .collect()
}

/// The fields a personal record's properties state. A predicate the dramatis
/// pack does not declare is refused (declared-lens D46), and so is a row that
/// is not exactly what [`properties`] writes.
pub fn fields_of(record: &str, held: &[NodeProperty]) -> Result<Vec<Field>, String> {
    held.iter()
        .map(|property| {
            let predicate = vocab::predicate(&property.predicate).ok_or_else(|| {
                format!(
                    "personal record holds an undeclared predicate: {}",
                    property.predicate
                )
            })?;
            let datatype = match property.datatype.as_deref() {
                None => None,
                Some(datatype) => Some(
                    [
                        XSD_DATE,
                        XSD_TIME,
                        XSD_INT,
                        XSD_UNSIGNED_INT,
                        XSD_UNSIGNED_LONG,
                        RDF_JSON,
                    ]
                    .into_iter()
                    .find(|known| *known == datatype)
                    .ok_or("personal literal has an unknown datatype")?,
                ),
            };
            let f = field(predicate, &property.value, datatype);
            if properties(record, std::slice::from_ref(&f)).first() != Some(property) {
                return Err("personal literal is not in its record's form".into());
            }
            Ok(f)
        })
        .collect()
}

/// A literal's handle on `record`.
pub fn handle(record: &str, predicate: &str) -> String {
    let local = predicate
        .strip_prefix(vocab::NAMESPACE)
        .unwrap_or(predicate);
    format!("{record}#{local}")
}

fn by_predicate(fields: &[Field]) -> Result<BTreeMap<TermId, Field>, String> {
    let mut held = BTreeMap::new();
    for f in fields {
        if held.insert(f.predicate, f.clone()).is_some() {
            return Err("personal record states a field twice".into());
        }
    }
    Ok(held)
}

/// Refuse `held` unless it is `written` in some order.
fn canonical(held: &[Field], written: &[Field]) -> Result<(), String> {
    let key = |f: &Field| (f.predicate, f.value.clone(), f.datatype);
    let mut held: Vec<_> = held.iter().map(key).collect();
    let mut written: Vec<_> = written.iter().map(key).collect();
    held.sort();
    written.sort();
    if held == written {
        Ok(())
    } else {
        Err("personal record's statements are not its canonical form".into())
    }
}

/// Unsigned decimal parts of `text` split at `separator`; a part that is not
/// one reads as `u32::MAX`, which the record's own validation refuses.
fn numbers(text: &str, separator: char) -> Vec<u32> {
    text.split(separator)
        .map(|part| {
            if !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()) {
                part.parse().unwrap_or(u32::MAX)
            } else {
                u32::MAX
            }
        })
        .collect()
}

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}
