mod agreement;

use oxrdf::{BaseDirection, Literal, NamedNode};

use super::Datatype::*;
use super::samples::samples;
use super::{Datatype, Datatypes, Reading, Value};

fn read(datatype: Datatype, text: &str) -> Reading {
    Datatypes::ALL.read(&Literal::new_typed_literal(text, datatype.iri()))
}

fn value(datatype: Datatype, text: &str) -> Value {
    match read(datatype, text) {
        Reading::Value(value) => value,
        other => panic!("{datatype:?} reads {text:?} as {other:?}"),
    }
}

/// The literals of one line stand for one value, and those of two lines for two.
#[test]
fn literals_with_the_same_value() {
    let lines: &[&[(Datatype, &str)]] = &[
        &[(String, "a"), (Token, "a"), (Language, "a"), (NcName, "a"), (Json, "\"a\"")],
        &[(String, "A"), (Json, " \"\\u0041\"\n")],
        &[(AnyUri, "a")],
        &[(Boolean, "true"), (Boolean, "1"), (Json, "true")],
        &[(Boolean, "false"), (Boolean, "0"), (Json, "\tfalse")],
        &[(Decimal, "0"), (Decimal, "-0.0"), (Integer, "+0"), (Byte, "-00"), (UnsignedByte, "-0")],
        &[(Decimal, "1"), (Decimal, "+1."), (Decimal, "01.00"), (Integer, "01"), (Long, "+1")],
        &[(Decimal, "-1.0"), (NegativeInteger, "-1")],
        &[(Decimal, ".5"), (Decimal, "0.50")],
        &[(Decimal, "-0.5"), (Decimal, "-.5")],
        &[(Decimal, "10"), (Integer, "10")],
        &[(Decimal, "0.1000000000000000000000000000000000000001")],
        &[
            (Decimal, "1000000000000000000000000000000000000000000000"),
            (Integer, "+01000000000000000000000000000000000000000000000"),
        ],
        &[(Float, "1"), (Float, "+1.0"), (Float, "10e-1"), (Float, "1.00000001")],
        &[(Float, "0"), (Float, "+0.0"), (Float, "1e-99")],
        &[(Float, "-0"), (Float, "-1e-99")],
        &[(Float, "INF"), (Float, "+INF"), (Float, "1e39")],
        &[(Float, "-INF"), (Float, "-1e39")],
        &[(Float, "NaN")],
        &[(Double, "1"), (Double, "1.E0"), (Double, "0.1e+01"), (Json, "1"), (Json, "1.0"), (Json, "10E-1")],
        &[(Double, "1.00000001"), (Json, "1.00000001")],
        &[(Double, "0"), (Double, "1e-999"), (Json, "0"), (Json, "0e5")],
        &[(Double, "-0"), (Json, "-0"), (Json, "-0.0")],
        &[(Double, "INF"), (Double, "1e999999999999999999999"), (Json, "1e400")],
        &[(Double, "-INF"), (Json, "-1e400")],
        &[(Double, "NaN")],
        &[(Double, "9007199254740993"), (Double, "9007199254740992"), (Json, "9007199254740993")],
        &[
            (Duration, "P0D"),
            (Duration, "-PT0.0S"),
            (Duration, "P0Y"),
            (YearMonthDuration, "P0M"),
            (DayTimeDuration, "PT0H"),
        ],
        &[(Duration, "P1Y"), (Duration, "P12M"), (Duration, "P1Y0M0DT0S"), (YearMonthDuration, "P12M")],
        &[(Duration, "P1D"), (Duration, "PT24H"), (Duration, "PT1440M"), (DayTimeDuration, "PT86400.0S")],
        &[(Duration, "-P1D"), (DayTimeDuration, "-PT23H59M60S")],
        &[(Duration, "PT0.5S"), (Duration, "PT00.50S"), (Duration, "PT.5S")],
        &[(Duration, "PT1S"), (Duration, "PT1.S")],
        &[(Duration, "-PT0.5S")],
        &[(Duration, "P1M1D"), (Duration, "P1MT24H")],
        &[(DateTime, "2000-01-01T00:00:00"), (DateTime, "1999-12-31T24:00:00.00")],
        &[
            (DateTime, "2000-01-01T00:00:00Z"),
            (DateTimeStamp, "2000-01-01T00:00:00.0+00:00"),
            (DateTimeStamp, "1999-12-31T24:00:00-00:00"),
        ],
        // One moment in two zones.
        &[(DateTime, "2000-01-01T12:00:00Z")],
        &[(DateTime, "2000-01-01T13:00:00+01:00")],
        &[(DateTime, "2000-03-01T00:00:00"), (DateTime, "2000-02-29T24:00:00")],
        &[(DateTime, "1900-03-01T00:00:00"), (DateTime, "1900-02-28T24:00:00")],
        &[(DateTime, "0000-01-01T00:00:00"), (DateTime, "-0000-01-01T00:00:00"), (DateTime, "-0001-12-31T24:00:00")],
        &[(DateTime, "10000-01-01T00:00:00"), (DateTime, "9999-12-31T24:00:00")],
        &[(DateTime, "2000-01-01T00:00:00.1"), (DateTime, "2000-01-01T00:00:00.100")],
        &[(Date, "2000-02-29"), ],
        &[(Date, "2000-02-29Z"), (Date, "2000-02-29-00:00")],
        &[(Date, "-0004-02-29+14:00")],
        &[(Time, "00:00:00"), (Time, "24:00:00"), (Time, "24:00:00.0")],
        &[(Time, "23:59:59.999-13:59")],
        &[(YearMonth, "2000-02")],
        &[(Year, "2000")],
        &[(Year, "-2000")],
        &[(Year, "0000"), (Year, "-0000")],
        &[(MonthDay, "--02-29")],
        &[(Day, "---31")],
        &[(Month, "--12Z"), (Month, "--12+00:00")],
        &[(HexBinary, "0aBc"), (HexBinary, "0AbC")],
        &[(HexBinary, "")],
        &[(Base64Binary, "")],
        &[(Base64Binary, "Cg=="), (Base64Binary, "C g = =")],
        &[(Base64Binary, "Cgo="), (Base64Binary, "Cg o=")],
        &[(Base64Binary, "Cgo+")],
        &[(Json, "null"), (Json, " null ")],
        &[(Json, "[]"), (Json, "[ ]")],
        &[(Json, "{}"), (Json, "{\n}")],
        &[(Json, "[1,\"1\",true]"), (Json, "[1.0, \"\\u0031\", true]")],
        &[(Json, "[\"1\",1,true]")],
        &[(Json, "[-0]")],
        &[(Json, "[0]")],
        &[(Json, "{\"a\":1,\"b\":[{}]}"), (Json, "{ \"b\" : [ { } ] , \"\\u0061\" : 1e0 }")],
        &[(Json, "[\"a\\\",\\\"b\"]"), (Json, "[\"a\\u0022,\\u0022b\"]")],
        &[(Json, "[\"a\",\"b\"]")],
        &[(Json, "\"\\ud83d\\ude00\""), (Json, "\"\u{1F600}\""), (String, "\u{1F600}")],
        &[(XmlLiteral, "")],
        &[(XmlLiteral, "a"), (XmlLiteral, "&#97;"), (XmlLiteral, "&#x61;")],
        &[(XmlLiteral, "a\nb"), (XmlLiteral, "a\r\nb"), (XmlLiteral, "a\rb"), (XmlLiteral, "a\u{85}b")],
        &[(XmlLiteral, "a&#13;\nb")],
        &[(XmlLiteral, "&lt;"), (XmlLiteral, "&#60;")],
        &[(XmlLiteral, "<![CDATA[<]]>")],
        &[(XmlLiteral, "<a/>"), (XmlLiteral, "<a></a>"), (XmlLiteral, "<a ></a >")],
        &[(XmlLiteral, "<a> </a>")],
        &[(XmlLiteral, "<a/><a/>")],
        &[(XmlLiteral, "<a><a/></a>")],
        &[(XmlLiteral, "<a b='1' c=\"2\"/>"), (XmlLiteral, "<a c='2'\n b='&#49;'/>")],
        &[(XmlLiteral, "<a b='1' c='3'/>")],
        &[(XmlLiteral, "<a b='1 2'/>"), (XmlLiteral, "<a b='1\n2'/>")],
        &[(XmlLiteral, "<a b='1&#10;2'/>")],
        &[(XmlLiteral, "<a xmlns='u'/>")],
        &[(XmlLiteral, "<p:a xmlns:p='u'/>")],
        &[(XmlLiteral, "<q:a xmlns:q='u'/>")],
        // The prefix of an attribute does not count, but its declaration does.
        &[
            (XmlLiteral, "<a p:b='1' xmlns:p='u' xmlns:q='u'/>"),
            (XmlLiteral, "<a xmlns:q='u' xmlns:p='u' q:b='1'/>"),
        ],
        &[(XmlLiteral, "<!--a-->")],
        &[(XmlLiteral, "<?a b?>"), (XmlLiteral, "<?a  \tb?>")],
        &[(XmlLiteral, "<?a?>")],
        &[(XmlLiteral, "<a xml:lang='en'/>")],
        &[(XmlLiteral, "\u{FEFF}"), (XmlLiteral, "&#xFEFF;")],
        &[(XmlLiteral, "\u{FEFF}\u{FEFF}<a/>")],
        &[(XmlLiteral, "\u{A0}&#1;")],
    ];
    let values: Vec<Vec<_>> = lines
        .iter()
        .map(|line| line.iter().map(|(datatype, text)| value(*datatype, text)).collect())
        .collect();
    for (at, line) in values.iter().enumerate() {
        for (item, value) in line.iter().enumerate() {
            assert_eq!(value, &line[0], "{:?} and {:?}", lines[at][item], lines[at][0]);
        }
        for (other, values) in values.iter().enumerate().skip(at + 1) {
            assert_ne!(line[0], values[0], "{:?} and {:?}", lines[at][0], lines[other][0]);
        }
    }
}

#[test]
fn texts_that_a_datatype_does_not_have() {
    let texts: &[(Datatype, &[&str])] = &[
        (String, &["\0", "\u{FFFE}", "a\u{FFFF}"]),
        (AnyUri, &["\0"]),
        (NormalizedString, &["\t", "a\nb", "\r"]),
        (Token, &[" a", "a ", "a  b", "a\tb"]),
        (Language, &["", "a b", "abcdefghi", "1a", "en-", "en_US", "-en"]),
        (NmToken, &["", "a b", "a,b"]),
        (Name, &["", "1", "-a", "a b", ".a"]),
        (NcName, &["", "a:b", ":", "1a"]),
        (Boolean, &["", "TRUE", "yes", " true", "2"]),
        (Decimal, &["", ".", "+", "-.", "1e0", "1,0", " 1", "1.0.0", "INF", "+-1", "\u{661}"]),
        (Integer, &["", "1.0", "1.", "-", "1e3", " 3 ", "0x1"]),
        (NonNegativeInteger, &["-1", "-10000000000000000000000000000000000000000000000"]),
        (PositiveInteger, &["0", "-0", "-1"]),
        (NonPositiveInteger, &["1", "10000000000000000000000000000000000000000000000"]),
        (NegativeInteger, &["0", "1"]),
        (Long, &["9223372036854775808", "-9223372036854775809"]),
        (Int, &["2147483648", "-2147483649", " 3 "]),
        (Short, &["32768", "-32769"]),
        (Byte, &["128", "-129"]),
        (UnsignedLong, &["18446744073709551616", "-1"]),
        (UnsignedInt, &["4294967296", "-1"]),
        (UnsignedShort, &["65536", "-1"]),
        (UnsignedByte, &["256", "-1"]),
        (Float, &["", "inf", "-Inf", "infinity", "nan", "-NaN", "+NaN", "1e", "e1", ".", ".e1", "1e1.0", "1f", " 1"]),
        (Double, &["", "inf", "Infinity", "NAN", "-NaN", "1e+", "--1", "1_000", "0x1p3"]),
        (
            Duration,
            &[
                "", "P", "PT", "P1", "1D", "+P1D", "P-1D", "P1D1Y", "P1H", "PT1D", "P1DT", "P1.5D", "PT1.5H", "P1Y1Y",
                "PTT1S", "PT1S1M", "P1S", "p1d", "PT.S",
            ],
        ),
        (YearMonthDuration, &["P1D", "P1YT0S", "P0D", "PT0S"]),
        (DayTimeDuration, &["P1M", "P0M", "P0Y1D", "P1Y"]),
        (
            DateTime,
            &[
                "", "2000-01-01", "2000-01-01T00:00", "2000-01-01 00:00:00", "2000-13-01T00:00:00",
                "2000-00-01T00:00:00", "2000-01-00T00:00:00", "2001-02-29T00:00:00", "1900-02-29T00:00:00",
                "2000-01-01T24:00:01", "2000-01-01T24:01:00", "2000-01-01T24:00:00.1", "2000-01-01T25:00:00",
                "2000-01-01T00:60:00", "2000-01-01T00:00:60", "2000-01-01T00:00:00.", "2000-01-01T00:00:00z",
                "2000-01-01T00:00:00+14:01", "2000-01-01T00:00:00+15:00", "2000-01-01T00:00:00+1:00",
                "2000-01-01T00:00:00+00:60", "200-01-01T00:00:00", "02000-01-01T00:00:00", "+2000-01-01T00:00:00",
                "2000-1-1T00:00:00", "2000-01-01T00:00:00ZZ", "2000-01-01T00:00:00+01",
            ],
        ),
        (DateTimeStamp, &["2000-01-01T00:00:00", "2000-01-01Z"]),
        (Date, &["2000-02-30", "2000-04-31", "2000-01-01T00:00:00", "2000-01", "99-01-01"]),
        (Time, &["24:00:00.01", "1:00:00", "00:00", "00:00:00,5", "-00:00:00"]),
        (YearMonth, &["2000", "2000-13", "2000-1", "2000-01-01"]),
        (Year, &["", "-", "999", "02000", "2000-01", "+2000"]),
        (MonthDay, &["--02-30", "--04-31", "-02-01", "--2-1", "02-01", "--00-01"]),
        (Day, &["---32", "---00", "--01", "---1"]),
        (Month, &["--13", "--00", "--1", "--01--", "-01"]),
        (HexBinary, &["0", "0g", " 0a", "0a 0b"]),
        (Base64Binary, &["C", "Cg", "Cgo", "Ch==", "Cgp=", "=", "====", "Cg==Cg==", " Cg==", "Cg== ", "Cg  ==", "C-_="]),
        (LangString, &["a"]),
        (DirLangString, &["a"]),
        (
            Json,
            &[
                "", " ", "nul", "True", "01", "+1", ".5", "1.", "1.e1", "-", "1e", "NaN", "INF", "'a'", "\"a", "\"\t\"",
                "\"\\x\"", "\"\\ud800\"", "\"\\uFDD0\"", "\"\u{1FFFE}\"", "[1,]", "[1 2]", "[", "]", "[true1]",
                "{\"a\":1,}", "{\"a\"}", "{a:1}", "{\"a\":1,\"\\u0061\":2}", "{\"a\":1 \"b\":2}", "1 2", "[1]]",
                "/**/1", "\u{A0}1", "\"\\", "\"\u{E9}\\", "1\u{E9}",
            ],
        ),
        (
            XmlLiteral,
            &[
                "<", "&", "&amp", "&nbsp;", "&#0;", "&#xFFFE;", "\u{1}", "\u{7F}", "\0", "]]>", "<a>", "</a>", "<a></b>",
                "</a><a>", "<a/", "<a b/>", "<a b=1/>", "<a b='1' b='2'/>", "<a b='<'/>", "<a b='&c;'/>",
                "<a b='1'c='2'/>", "<p:a/>", "<a p:b='1'/>", "<a xmlns:p=''/>", "<a xmlns:p='u' xmlns:q='u' p:b='1' q:b='2'/>",
                "<xmlns:a/>", "<a:b:c xmlns:a='u'/>", "<1/>", "< a/>", "<a xmlns:xml='u'/>", "<a xmlns:xmlns='u'/>",
                "<!--a--b-->", "<!--a--->", "<!-->", "<![CDATA[", "<?xml version='1.0'?>", "<?XML a?>", "<?a:b?>", "<? a?>",
                "<!DOCTYPE a>", "<!ELEMENT a ANY>", "<a><b></a></b>",
            ],
        ),
    ];
    for (datatype, texts) in texts {
        for text in *texts {
            assert_eq!(read(*datatype, text), Reading::IllTyped, "{datatype:?} {text:?}");
        }
    }
}

#[test]
fn what_is_not_known_is_said_so() {
    let html = NamedNode::new_unchecked("http://www.w3.org/1999/02/22-rdf-syntax-ns#HTML");
    let html = Literal::new_typed_literal("<", html);
    assert_eq!(Datatypes::ALL.read(&html), Reading::Unknown);
    let number = Literal::from(1);
    assert_eq!(Datatypes::RDF.read(&number), Reading::Unknown);
    assert_eq!(Datatypes::RDF.with(Int).read(&number), Reading::Unknown);
    assert!(matches!(Datatypes::RDF.with(Integer).read(&number), Reading::Value(_)));
    let nested = "[".repeat(1_000) + &"]".repeat(1_000);
    assert_eq!(read(Json, &nested), Reading::Unknown);
    let long = "9".repeat(60);
    assert_eq!(read(Duration, &format!("P{long}Y")), Reading::Unknown);
    assert!(matches!(read(Year, &long), Reading::Value(_)));
    assert_eq!(read(DateTime, &format!("{long}-12-31T24:00:00")), Reading::Unknown);
}

#[test]
fn a_language_has_no_case() {
    let read = |literal: Literal| Datatypes::RDF.read(&literal);
    let tagged = |text: &str, tag: &str| read(Literal::new_language_tagged_literal_unchecked(text, tag));
    let directed = |text: &str, tag: &str, direction| {
        read(Literal::new_directional_language_tagged_literal_unchecked(text, tag, direction))
    };
    let values = [
        tagged("a", "en"),
        tagged("A", "en"),
        tagged("a", "fr"),
        tagged("en a", "en"),
        directed("a", "en", BaseDirection::Ltr),
        directed("a", "en", BaseDirection::Rtl),
        read(Literal::from("a")),
        read(Literal::from("en a")),
    ];
    for (at, value) in values.iter().enumerate() {
        assert!(matches!(value, Reading::Value(_)));
        assert!(!values[..at].contains(value), "{value:?}");
    }
    assert_eq!(tagged("a", "EN"), values[0]);
    assert_eq!(directed("a", "eN", BaseDirection::Ltr), values[4]);
}

/// Each of these lies within the next one, or within what is named beside it.
const WITHIN: &[(Datatype, &[Datatype])] = &[
    (Language, &[NcName, Json]),
    (NcName, &[Name]),
    (Name, &[NmToken]),
    (NmToken, &[Token]),
    (Token, &[NormalizedString]),
    (NormalizedString, &[String]),
    (Boolean, &[Json]),
    (Byte, &[Short]),
    (Short, &[Int]),
    (Int, &[Long]),
    (Long, &[Integer]),
    (UnsignedByte, &[UnsignedShort, Short]),
    (UnsignedShort, &[UnsignedInt, Int]),
    (UnsignedInt, &[UnsignedLong, Long]),
    (UnsignedLong, &[NonNegativeInteger]),
    (PositiveInteger, &[NonNegativeInteger]),
    (NonNegativeInteger, &[Integer]),
    (NegativeInteger, &[NonPositiveInteger]),
    (NonPositiveInteger, &[Integer]),
    (Integer, &[Decimal]),
    (YearMonthDuration, &[Duration]),
    (DayTimeDuration, &[Duration]),
    (DateTimeStamp, &[DateTime]),
];

fn within(inner: Datatype, outer: Datatype) -> bool {
    let next = WITHIN.iter().filter(|(datatype, _)| *datatype == inner);
    inner == outer || next.flat_map(|(_, next)| *next).any(|next| within(*next, outer))
}

fn shares(one: Datatype, other: Datatype) -> bool {
    let top = |datatype| {
        let tops = [String, Decimal, Duration, DateTime];
        tops.into_iter().find(|top| within(datatype, *top)).unwrap_or(datatype)
    };
    let below = |datatype| within(datatype, NegativeInteger);
    let above = |datatype| within(datatype, NonNegativeInteger);
    let positive = |datatype| within(datatype, PositiveInteger);
    let apart = |one, other| {
        below(one) && above(other) || positive(one) && within(other, NonPositiveInteger)
    };
    let json = |one, other| one == Json && [String, Boolean, Double].contains(&top(other));
    (top(one) == top(other) || json(one, other) || json(other, one))
        && !apart(one, other)
        && !apart(other, one)
}

#[test]
fn the_samples_show_how_the_datatypes_lie_to_each_other() {
    let samples: Vec<_> = samples()
        .map(|sample| match Datatypes::ALL.read(&sample) {
            Reading::Value(value) => value,
            other => panic!("{sample} is {other:?}"),
        })
        .collect();
    for one in Datatype::ALL {
        assert_eq!(Datatype::from_iri(one.iri().as_str()), Some(*one));
        assert!(samples.iter().any(|value| one.has(value)), "{one:?}");
        for other in Datatype::ALL {
            let both = samples.iter().any(|value| one.has(value) && other.has(value));
            assert_eq!(both, shares(*one, *other), "{one:?} shares with {other:?}");
            let all = samples.iter().all(|value| !one.has(value) || other.has(value));
            assert_eq!(all, within(*one, *other), "{one:?} within {other:?}");
        }
    }
}

#[test]
fn a_set_of_datatypes() {
    assert_eq!(Datatypes::ALL.iter().count(), Datatype::ALL.len());
    assert_eq!(Datatypes::NONE.iter().count(), 0);
    assert_eq!(Datatype::ALL.iter().copied().collect::<Datatypes>(), Datatypes::ALL);
    let two: Datatypes = [Json, String].into_iter().collect();
    assert_eq!(two.iter().collect::<Vec<_>>(), [String, Json]);
    assert_eq!(format!("{two:?}"), "{String, Json}");
}
