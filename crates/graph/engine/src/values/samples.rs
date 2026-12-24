//! Literals that show how the datatypes lie to each other. Where two of them share a value, a sample is in both, and
//! where one has a value that the other lacks, a sample is in that one alone.

use std::sync::LazyLock;

use oxrdf::{BaseDirection, Literal};

use super::{Datatype, Datatypes, Reading};

const SAMPLES: &[(Datatype, &str)] = &[
    (Datatype::Language, "a"),
    (Datatype::NcName, "_"),
    (Datatype::NcName, "\u{1FFFE}"),
    (Datatype::Name, ":"),
    (Datatype::NmToken, "1"),
    (Datatype::Token, "a b"),
    (Datatype::NormalizedString, " "),
    (Datatype::String, "\t"),
    (Datatype::AnyUri, ""),
    (Datatype::Boolean, "true"),
    (Datatype::Decimal, "0.5"),
    (Datatype::Integer, "0"),
    (Datatype::Integer, "1"),
    (Datatype::Integer, "-1"),
    // For each kind of integer that has bounds, the numbers next to them.
    (Datatype::Integer, "128"),
    (Datatype::Integer, "-129"),
    (Datatype::Integer, "256"),
    (Datatype::Integer, "32768"),
    (Datatype::Integer, "-32769"),
    (Datatype::Integer, "65536"),
    (Datatype::Integer, "2147483648"),
    (Datatype::Integer, "-2147483649"),
    (Datatype::Integer, "4294967296"),
    (Datatype::Integer, "9223372036854775808"),
    (Datatype::Integer, "-9223372036854775809"),
    (Datatype::Integer, "18446744073709551616"),
    (Datatype::Float, "0"),
    (Datatype::Double, "0"),
    (Datatype::Double, "NaN"),
    (Datatype::Duration, "P0D"),
    (Datatype::Duration, "P1M"),
    (Datatype::Duration, "P1D"),
    (Datatype::Duration, "P1M1D"),
    (Datatype::DateTime, "2000-01-01T00:00:00"),
    (Datatype::DateTime, "2000-01-01T00:00:00Z"),
    (Datatype::Date, "2000-01-01"),
    (Datatype::Time, "00:00:00"),
    (Datatype::YearMonth, "2000-01"),
    (Datatype::Year, "2000"),
    (Datatype::MonthDay, "--01-01"),
    (Datatype::Day, "---01"),
    (Datatype::Month, "--01"),
    (Datatype::HexBinary, ""),
    (Datatype::Base64Binary, ""),
    (Datatype::XmlLiteral, ""),
    (Datatype::Json, "null"),
];

/// For each datatype a bit for each sample that it has.
static HAS: LazyLock<Vec<u64>> = LazyLock::new(|| {
    let mut has = vec![0; Datatype::ALL.len()];
    for (at, sample) in samples().enumerate() {
        let Reading::Value(value) = Datatypes::ALL.read(&sample) else {
            unreachable!("each sample has a value");
        };
        for datatype in Datatype::ALL.iter().filter(|datatype| datatype.has(&value)) {
            has[*datatype as usize] |= 1 << at;
        }
    }
    has
});

impl Datatype {
    /// Whether `other` has all values of this one.
    pub fn is_part_of(self, other: Self) -> bool {
        HAS[self as usize] & !HAS[other as usize] == 0
    }
}

impl Datatypes {
    /// Whether there is a value that all of them have.
    pub fn share_a_value(self) -> bool {
        let all = self.iter().map(|datatype| HAS[datatype as usize]);
        all.fold(u64::MAX, |left, has| left & has) != 0
    }

    /// Some of them that have nothing in common, and each is needed for that. If they do have a value in common, it is
    /// all of them.
    #[must_use]
    pub fn without_a_common_value(self) -> Self {
        self.iter().fold(self, |left, datatype| {
            let fewer = left.without(datatype);
            if fewer.share_a_value() { left } else { fewer }
        })
    }
}

pub(crate) fn samples() -> impl Iterator<Item = Literal> {
    let plain = SAMPLES
        .iter()
        .map(|(datatype, text)| Literal::new_typed_literal(*text, datatype.iri()));
    plain.chain([
        Literal::new_language_tagged_literal_unchecked("a", "en"),
        Literal::new_directional_language_tagged_literal_unchecked("a", "en", BaseDirection::Ltr),
    ])
}
