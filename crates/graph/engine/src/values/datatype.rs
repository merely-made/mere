use std::fmt;

use oxrdf::NamedNodeRef;

use super::{Reading, Value, json, numbers, text, times, xml};

/// A set that values are told apart in. Values of two families are never the same, as XSD has it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(super) enum Family {
    Text,
    LanguageText,
    DirectedText,
    Address,
    Boolean,
    Number,
    Float,
    Double,
    Duration,
    DateTime,
    Date,
    Time,
    YearMonth,
    Year,
    MonthDay,
    Day,
    Month,
    Hex,
    Base64,
    Xml,
    /// What JSON has beside the texts, doubles and truth values that XSD has too.
    Json,
}

macro_rules! xsd {
    ($local:literal) => {
        concat!("http://www.w3.org/2001/XMLSchema#", $local)
    };
}

macro_rules! rdf {
    ($local:literal) => {
        concat!("http://www.w3.org/1999/02/22-rdf-syntax-ns#", $local)
    };
}

macro_rules! datatypes {
    ($($namespace:ident { $($name:ident $local:literal $family:ident,)* })*) => {
        /// The datatypes that RDF 1.2 names, without `rdf:HTML`: only a host can parse a page.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum Datatype { $($($name,)*)* }

        impl Datatype {
            pub const ALL: &[Self] = &[$($(Self::$name,)*)*];

            pub fn from_iri(iri: &str) -> Option<Self> {
                match iri {
                    $($($namespace!($local) => Some(Self::$name),)*)*
                    _ => None,
                }
            }

            pub fn iri(self) -> NamedNodeRef<'static> {
                NamedNodeRef::new_unchecked(match self {
                    $($(Self::$name => $namespace!($local),)*)*
                })
            }

            pub(super) fn family(self) -> Family {
                match self {
                    $($(Self::$name => Family::$family,)*)*
                }
            }
        }
    };
}

datatypes! {
    xsd {
        String "string" Text,
        NormalizedString "normalizedString" Text,
        Token "token" Text,
        Language "language" Text,
        NmToken "NMTOKEN" Text,
        Name "Name" Text,
        NcName "NCName" Text,
        AnyUri "anyURI" Address,
        Boolean "boolean" Boolean,
        Decimal "decimal" Number,
        Integer "integer" Number,
        NonNegativeInteger "nonNegativeInteger" Number,
        PositiveInteger "positiveInteger" Number,
        NonPositiveInteger "nonPositiveInteger" Number,
        NegativeInteger "negativeInteger" Number,
        Long "long" Number,
        Int "int" Number,
        Short "short" Number,
        Byte "byte" Number,
        UnsignedLong "unsignedLong" Number,
        UnsignedInt "unsignedInt" Number,
        UnsignedShort "unsignedShort" Number,
        UnsignedByte "unsignedByte" Number,
        Float "float" Float,
        Double "double" Double,
        Duration "duration" Duration,
        YearMonthDuration "yearMonthDuration" Duration,
        DayTimeDuration "dayTimeDuration" Duration,
        DateTime "dateTime" DateTime,
        DateTimeStamp "dateTimeStamp" DateTime,
        Date "date" Date,
        Time "time" Time,
        YearMonth "gYearMonth" YearMonth,
        Year "gYear" Year,
        MonthDay "gMonthDay" MonthDay,
        Day "gDay" Day,
        Month "gMonth" Month,
        HexBinary "hexBinary" Hex,
        Base64Binary "base64Binary" Base64,
    }
    rdf {
        LangString "langString" LanguageText,
        DirLangString "dirLangString" DirectedText,
        XmlLiteral "XMLLiteral" Xml,
        Json "JSON" Json,
    }
}

impl Datatype {
    /// What a literal of this datatype stands for that has no language.
    pub(super) fn read(self, text: &str) -> Reading {
        let family = self.family();
        let read = match family {
            Family::Text | Family::Address => Some(text.to_owned()),
            Family::Boolean => numbers::boolean(text),
            Family::Number if self == Self::Decimal => numbers::decimal(text),
            Family::Number => numbers::integer(text),
            Family::Float => numbers::float(text),
            Family::Double => numbers::double(text),
            Family::Hex => text::hex(text),
            Family::Base64 => text::base64(text),
            Family::Xml => xml::read(text),
            Family::Json => return json::read(text).map_or_else(|none| none, Reading::Value),
            Family::LanguageText | Family::DirectedText => None,
            // These two leave out designators, also where the amount is zero.
            _ if self == Self::YearMonthDuration && text.contains(['D', 'T']) => None,
            _ if self == Self::DayTimeDuration && times::has_months(text) => None,
            _ => match times::read(family, text) {
                Ok(read) => Some(read),
                Err(none) => return none,
            },
        };
        read.map(|read| Value::new(family, read))
            .filter(|value| self.has(value))
            .map_or(Reading::IllTyped, Reading::Value)
    }

    /// Whether the value is one of this datatype's.
    pub fn has(self, value: &Value) -> bool {
        let text = value.text.as_str();
        if self == Self::Json {
            return match value.family {
                Family::Text => !text.contains(json::no_character),
                Family::Double => text != "NaN",
                family => matches!(family, Family::Boolean | Family::Json),
            };
        }
        if value.family != self.family() {
            return false;
        }
        let whole = |least, most| numbers::whole(text, least, most);
        match self {
            Self::String | Self::AnyUri => text::characters(text),
            Self::NormalizedString => text::characters(text) && text::normalized(text),
            Self::Token => text::characters(text) && text::token(text),
            Self::Language => text::language(text),
            Self::NmToken => text::name_token(text),
            Self::Name => text::name(text),
            Self::NcName => text::name_without_colon(text),
            Self::Integer => whole(None, None),
            Self::NonNegativeInteger => whole(Some(0), None),
            Self::PositiveInteger => whole(Some(1), None),
            Self::NonPositiveInteger => whole(None, Some(0)),
            Self::NegativeInteger => whole(None, Some(-1)),
            Self::Long => whole(Some(i64::MIN.into()), Some(i64::MAX.into())),
            Self::Int => whole(Some(i32::MIN.into()), Some(i32::MAX.into())),
            Self::Short => whole(Some(i16::MIN.into()), Some(i16::MAX.into())),
            Self::Byte => whole(Some(i8::MIN.into()), Some(i8::MAX.into())),
            Self::UnsignedLong => whole(Some(0), Some(u64::MAX.into())),
            Self::UnsignedInt => whole(Some(0), Some(u32::MAX.into())),
            Self::UnsignedShort => whole(Some(0), Some(u16::MAX.into())),
            Self::UnsignedByte => whole(Some(0), Some(u8::MAX.into())),
            Self::YearMonthDuration => text.ends_with(" 0"),
            Self::DayTimeDuration => text.trim_start_matches('-').starts_with("0 "),
            Self::DateTimeStamp => {
                let time = text.split_once('T').map_or("", |(_, time)| time);
                time.contains(['Z', '+', '-'])
            },
            _ => true,
        }
    }
}

/// The datatypes that a reader recognizes. A literal of any other is a name for something unknown.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Datatypes(u64);

impl Datatypes {
    pub const NONE: Self = Self(0);
    pub const ALL: Self = Self((1 << Datatype::ALL.len()) - 1);
    /// The three that RDF always recognizes.
    pub const RDF: Self = Self::NONE
        .with(Datatype::String)
        .with(Datatype::LangString)
        .with(Datatype::DirLangString);
    /// Those of OWL 2 RL. Its `rdf:PlainLiteral` is `xsd:string` and `rdf:langString` here.
    pub const OWL2_RL: Self = Self::ALL
        .without(Datatype::DirLangString)
        .without(Datatype::Json)
        .without(Datatype::Duration)
        .without(Datatype::YearMonthDuration)
        .without(Datatype::DayTimeDuration)
        .without(Datatype::Date)
        .without(Datatype::Time)
        .without(Datatype::YearMonth)
        .without(Datatype::Year)
        .without(Datatype::MonthDay)
        .without(Datatype::Day)
        .without(Datatype::Month);

    #[must_use]
    pub const fn with(self, datatype: Datatype) -> Self {
        Self(self.0 | 1 << datatype as u8)
    }

    #[must_use]
    pub const fn and(self, others: Self) -> Self {
        Self(self.0 | others.0)
    }

    #[must_use]
    pub const fn without(self, datatype: Datatype) -> Self {
        Self(self.0 & !(1 << datatype as u8))
    }

    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub const fn contains(self, datatype: Datatype) -> bool {
        self.0 >> datatype as u8 & 1 == 1
    }

    pub fn iter(self) -> impl Iterator<Item = Datatype> {
        let all = Datatype::ALL.iter().copied();
        all.filter(move |datatype| self.contains(*datatype))
    }
}

impl FromIterator<Datatype> for Datatypes {
    fn from_iter<I: IntoIterator<Item = Datatype>>(datatypes: I) -> Self {
        datatypes.into_iter().fold(Self::NONE, Self::with)
    }
}

impl fmt::Debug for Datatypes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_set().entries(self.iter()).finish()
    }
}
