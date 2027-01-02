use std::collections::HashSet;
use std::fmt;

use oxrdf::{Literal, NamedNode};
use serde_json::{Map, Value};

use super::moment::{milliseconds, signed};

const CONTEXT: &str = "https://www.w3.org/ns/credentials/v2";
const CREDENTIAL: &str = "VerifiableCredential";
const PRESENTATION: &str = "VerifiablePresentation";
const ENVELOPED: &str = "EnvelopedVerifiableCredential";

type Object = Map<String, Value>;

/// Where a document departs from Verifiable Credentials 2.0, and what belongs there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CredentialError {
    pub pointer: String,
    pub expected: &'static str,
}

impl fmt::Display for CredentialError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "expected {} at {:?}", self.expected, self.pointer)
    }
}

impl std::error::Error for CredentialError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Validity {
    NotYet,
    Valid,
    Past,
}

/// A credential that has everything the data model asks for.
///
/// This says nothing about who made it. Its [`issuer`](Self::issuer) is the controller whose proof
/// to ask for, and what counts afterwards is the document that the proof covers.
#[derive(Clone, Debug)]
pub struct Credential<'a> {
    pub document: &'a Object,
    pub id: Option<&'a str>,
    pub types: Vec<&'a str>,
    pub issuer: &'a str,
    pub subjects: Vec<&'a Object>,
    /// Each has a type, and only that type's specification says how to ask for the status.
    pub status: Vec<&'a Object>,
    from: Option<i64>,
    until: Option<i64>,
}

/// What a holder shows. Its proof is the holder's, and each credential in it has its own.
#[derive(Clone, Debug)]
pub struct Presentation<'a> {
    pub document: &'a Object,
    pub id: Option<&'a str>,
    pub types: Vec<&'a str>,
    pub holder: Option<&'a str>,
    pub credentials: Vec<Presented<'a>>,
}

#[derive(Clone, Debug)]
pub enum Presented<'a> {
    Credential(Credential<'a>),
    /// A `data:` address that holds a credential in another form, such as a signed token.
    Enveloped(&'a str),
}

impl<'a> Credential<'a> {
    pub fn read(document: &'a Value) -> Result<Self, CredentialError> {
        Self::at(Place::root(document))
    }

    fn at(place: Place<'a>) -> Result<Self, CredentialError> {
        let (document, types) = place.document(CREDENTIAL, "the type VerifiableCredential")?;
        for key in ["name", "description"] {
            place.member(key, |place| place.words())?;
        }
        let subjects = place.objects("credentialSubject", |subject, object| {
            subject.address("id")?;
            let claims = object.keys().any(|key| key != "id");
            claims.then_some(()).ok_or(subject.expected("a claim"))
        })?;
        if subjects.is_empty() {
            return Err(place.within("credentialSubject").expected("a subject"));
        }
        let status = place.typed("credentialStatus")?;
        for key in [
            "confidenceMethod",
            "evidence",
            "refreshService",
            "renderMethod",
            "termsOfUse",
        ] {
            place.typed(key)?;
        }
        place.objects("credentialSchema", |schema, _| {
            schema.types()?;
            schema.required_address("id").map(drop)
        })?;
        place.related_resources()?;
        let (from, until) = (place.moment("validFrom")?, place.moment("validUntil")?);
        if from.zip(until).is_some_and(|(from, until)| from > until) {
            let place = place.within("validUntil");
            return Err(place.expected("a moment that is not before validFrom"));
        }
        Ok(Self {
            document,
            id: place.address("id")?,
            types,
            issuer: place
                .address_or_object("issuer")?
                .ok_or_else(|| place.within("issuer").expected("an issuer"))?,
            subjects,
            status,
            from,
            until,
        })
    }

    /// `now_ms` counts from 1970.
    pub fn validity(&self, now_ms: u64) -> Validity {
        let now = signed(now_ms);
        if self.until.is_some_and(|until| until <= now) {
            Validity::Past
        } else if self.from.is_some_and(|from| from > now) {
            Validity::NotYet
        } else {
            Validity::Valid
        }
    }
}

impl<'a> Presentation<'a> {
    pub fn read(document: &'a Value) -> Result<Self, CredentialError> {
        let place = Place::root(document);
        let (document, types) = place.document(PRESENTATION, "the type VerifiablePresentation")?;
        place.typed("termsOfUse")?;
        let holder = place.address_or_object("holder")?;
        let credentials = place
            .each("verifiableCredential")?
            .into_iter()
            .map(|place| Presented::at(place, holder))
            .collect::<Result<_, _>>()?;
        Ok(Self {
            document,
            id: place.address("id")?,
            types,
            holder,
            credentials,
        })
    }
}

impl<'a> Presented<'a> {
    fn at(place: Place<'a>, holder: Option<&str>) -> Result<Self, CredentialError> {
        let object = place.object()?;
        if place.types()?.contains(&ENVELOPED) {
            if object.get("@context").is_none_or(Value::is_null) {
                return Err(place.within("@context").expected("a context"));
            }
            let id = place.required_address("id")?;
            let data = id
                .get(..5)
                .is_some_and(|scheme| scheme.eq_ignore_ascii_case("data:"));
            return data
                .then_some(Self::Enveloped(id))
                .ok_or_else(|| place.within("id").expected("a data: address"));
        }
        let credential = Credential::at(place.clone())?;
        // Without a proof of its own, only the holder's proof says that anyone made it.
        let secured = object.get("proof").is_some_and(|proof| match proof {
            Value::Array(proofs) => !proofs.is_empty(),
            proof => !proof.is_null(),
        });
        if !secured && holder != Some(credential.issuer) {
            let place = place.within("proof");
            return Err(place.expected("a proof, or the holder as the issuer"));
        }
        Ok(Self::Credential(credential))
    }
}

/// A value, and where it stands in the document.
#[derive(Clone)]
struct Place<'a> {
    pointer: String,
    value: &'a Value,
}

impl<'a> Place<'a> {
    fn root(value: &'a Value) -> Self {
        Self {
            pointer: String::new(),
            value,
        }
    }

    fn step(&self, step: &str, value: &'a Value) -> Self {
        Self {
            pointer: format!("{}/{step}", self.pointer),
            value,
        }
    }

    /// The member of this name. One that is missing reads as `null`.
    fn within(&self, key: &str) -> Self {
        self.step(key, self.value.get(key).unwrap_or(&Value::Null))
    }

    fn expected(&self, expected: &'static str) -> CredentialError {
        CredentialError {
            pointer: self.pointer.clone(),
            expected,
        }
    }

    fn object(&self) -> Result<&'a Object, CredentialError> {
        self.value
            .as_object()
            .ok_or_else(|| self.expected("an object"))
    }

    fn member<T>(
        &self,
        key: &str,
        read: impl FnOnce(&Self) -> Result<T, CredentialError>,
    ) -> Result<Option<T>, CredentialError> {
        let place = self.within(key);
        (!place.value.is_null()).then(|| read(&place)).transpose()
    }

    /// JSON-LD writes a set of one with or without its brackets.
    fn each(&self, key: &str) -> Result<Vec<Self>, CredentialError> {
        let place = self.within(key);
        match place.value {
            Value::Null => Ok(Vec::new()),
            Value::Array(items) if items.is_empty() => Err(place.expected("at least one value")),
            Value::Array(items) => Ok(items
                .iter()
                .enumerate()
                .map(|(index, item)| place.step(&index.to_string(), item))
                .collect()),
            _ => Ok(vec![place]),
        }
    }

    fn document(
        &self,
        kind: &str,
        expected: &'static str,
    ) -> Result<(&'a Object, Vec<&'a str>), CredentialError> {
        let document = self.object()?;
        let contexts = self.each("@context")?;
        for (index, context) in contexts.iter().enumerate() {
            let fits = match context.value {
                Value::String(iri) if index == 0 => iri == CONTEXT,
                Value::String(iri) => is_address(iri),
                Value::Object(_) => index > 0,
                _ => false,
            };
            if !fits && index == 0 {
                return Err(context.expected("the credentials context, version 2"));
            } else if !fits {
                return Err(context.expected("a context"));
            }
        }
        if contexts.is_empty() {
            return Err(self.within("@context").expected("a context"));
        }
        let types = self.types()?;
        if !types.contains(&kind) {
            return Err(self.within("type").expected(expected));
        }
        Ok((document, types))
    }

    /// Terms and absolute addresses. Whether a term means anything is for the context to say.
    fn types(&self) -> Result<Vec<&'a str>, CredentialError> {
        let types = self.each("type")?;
        if types.is_empty() {
            return Err(self.within("type").expected("a type"));
        }
        types
            .iter()
            .map(|place| {
                match place.value.as_str() {
                    Some(name) if name.contains(':') && !is_address(name) => None,
                    Some("") | None => None,
                    Some(name) => Some(name),
                }
                .ok_or_else(|| place.expected("a term or an absolute address"))
            })
            .collect()
    }

    fn address(&self, key: &str) -> Result<Option<&'a str>, CredentialError> {
        self.member(key, |place| {
            let address = place.value.as_str().filter(|text| is_address(text));
            address.ok_or_else(|| place.expected("an absolute address"))
        })
    }

    fn required_address(&self, key: &str) -> Result<&'a str, CredentialError> {
        self.address(key)?
            .ok_or_else(|| self.within(key).expected("an absolute address"))
    }

    fn address_or_object(&self, key: &str) -> Result<Option<&'a str>, CredentialError> {
        match self.within(key) {
            place if place.value.is_object() => place.required_address("id").map(Some),
            _ => self.address(key),
        }
    }

    fn objects(
        &self,
        key: &str,
        check: impl Fn(&Self, &'a Object) -> Result<(), CredentialError>,
    ) -> Result<Vec<&'a Object>, CredentialError> {
        self.each(key)?
            .into_iter()
            .map(|place| {
                let object = place.object()?;
                check(&place, object).map(|()| object)
            })
            .collect()
    }

    fn typed(&self, key: &str) -> Result<Vec<&'a Object>, CredentialError> {
        self.objects(key, |place, _| {
            place.types()?;
            place.address("id").map(drop)
        })
    }

    fn moment(&self, key: &str) -> Result<Option<i64>, CredentialError> {
        self.member(key, |place| {
            let moment = place.value.as_str().and_then(milliseconds);
            moment.ok_or_else(|| place.expected("a date and a time"))
        })
    }

    /// Text, or text with its language and direction, once or in several languages.
    fn words(&self) -> Result<(), CredentialError> {
        let one = |value: &Value| {
            value.as_object().is_some_and(|object| {
                object.get("@value").is_some_and(Value::is_string)
                    && object
                        .iter()
                        .all(|(key, value)| match (key.as_str(), value) {
                            ("@value", _) => true,
                            ("@language", Value::String(tag)) => {
                                Literal::new_language_tagged("", tag.to_owned()).is_ok()
                            },
                            ("@direction", value) => value == "ltr" || value == "rtl",
                            _ => false,
                        })
            })
        };
        let fits = match self.value {
            Value::String(_) => true,
            Value::Array(items) => !items.is_empty() && items.iter().all(one),
            value => one(value),
        };
        let expected = "text, or objects with @value, @language and @direction";
        fits.then_some(()).ok_or_else(|| self.expected(expected))
    }

    fn related_resources(&self) -> Result<(), CredentialError> {
        let mut seen = HashSet::new();
        for place in self.each("relatedResource")? {
            place.object()?;
            if !seen.insert(place.required_address("id")?) {
                return Err(place.within("id").expected("another address for each"));
            }
            let digests = [place.each("digestSRI")?, place.each("digestMultibase")?].concat();
            if digests.is_empty() {
                return Err(place.expected("digestSRI or digestMultibase"));
            }
            if let Some(digest) = digests.iter().find(|digest| !digest.value.is_string()) {
                return Err(digest.expected("a digest"));
            }
        }
        Ok(())
    }
}

fn is_address(text: &str) -> bool {
    NamedNode::new(text.to_owned()).is_ok()
}

#[cfg(test)]
#[path = "credential_tests.rs"]
mod tests;
