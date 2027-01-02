//! Borrow literal text from either the packed index or an RDF term.
use oxrdf::{BaseDirection, Literal, NamedNode};
use oxstr::OxString;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LiteralParts<'a> {
    pub(super) value: &'a str,
    pub(super) datatype: &'a str,
    pub(super) language: Option<&'a str>,
    pub(super) direction: Option<BaseDirection>,
}

impl<'a> From<&'a Literal> for LiteralParts<'a> {
    fn from(literal: &'a Literal) -> Self {
        Self {
            value: literal.value(),
            datatype: literal.datatype().as_str(),
            language: literal.language(),
            direction: literal.direction(),
        }
    }
}

impl<'a> LiteralParts<'a> {
    pub fn value(self) -> &'a str {
        self.value
    }
    pub fn datatype(self) -> &'a str {
        self.datatype
    }
    pub fn language(self) -> Option<&'a str> {
        self.language
    }
    pub fn direction(self) -> Option<BaseDirection> {
        self.direction
    }
    pub fn into_owned(self) -> Literal {
        let text = OxString::new_owned(self.value);
        match (self.language, self.direction) {
            (Some(language), Some(dir)) => Literal::new_directional_language_tagged_unchecked(
                text,
                OxString::new_owned(language),
                dir,
            ),
            (Some(language), _) => {
                Literal::new_language_tagged_unchecked(text, OxString::new_owned(language))
            },
            _ if self.datatype == oxrdf::vocab::xsd::STRING.as_str() => Literal::from(text),
            _ => Literal::new_typed_unchecked(
                text,
                NamedNode::new_unchecked(OxString::new_owned(self.datatype)),
            ),
        }
    }

    pub(super) fn write_canonical(self, text: &mut String) {
        mere_rdfc::write_canonical_literal(
            self.value,
            self.datatype,
            self.language,
            self.direction,
            text,
        );
    }
}
