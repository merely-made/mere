use oxrdf::{NamedNode, Term};
use oxsdatatypes::DateTime;
use spareval::QueryEvaluator;

use mere::rules::WORKING;

pub(super) fn with_names(evaluator: QueryEvaluator) -> QueryEvaluator {
    let function = NamedNode::new_unchecked(format!("{WORKING}name"));
    evaluator.with_custom_function(function, |args| {
        name(&args.iter().cloned().map(Term::from).collect::<Vec<_>>()).map(Into::into)
    })
}

/// Tests that read a literal's written form, which `spareval` normalizes away.
pub(super) fn test(function: &NamedNode, terms: &[Term]) -> Option<bool> {
    match (function.as_str().strip_prefix(WORKING)?, terms) {
        ("ill-typed", [term]) => Some(ill_typed(term)),
        ("datatype", [term, Term::NamedNode(datatype)]) => Some(
            matches!(term, Term::Literal(literal) if literal.datatype() == datatype)
                && !ill_typed(term),
        ),
        _ => None,
    }
}

fn name(args: &[Term]) -> Option<Term> {
    let [Term::Literal(kind), node] = args else {
        return None;
    };
    if !kind
        .value()
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric())
    {
        return None;
    }
    let (tag, text) = match node {
        Term::NamedNode(node) => ("iri", node.as_str()),
        Term::BlankNode(node) => ("blank", node.as_str()),
        _ => return None,
    };
    let text = super::hex(text.as_bytes());
    Some(NamedNode::new_unchecked(format!("{WORKING}{}:{tag}:{text}", kind.value())).into())
}

fn ill_typed(term: &Term) -> bool {
    let Term::Literal(literal) = term else {
        return false;
    };
    let datatype = literal.datatype().as_str();
    datatype
        .strip_prefix("http://www.w3.org/2001/XMLSchema#")
        .and_then(|local| in_lexical_space(local, literal.value()))
        == Some(false)
}

fn in_lexical_space(datatype: &str, text: &str) -> Option<bool> {
    Some(match datatype {
        "boolean" => matches!(text, "true" | "false" | "0" | "1"),
        "decimal" => decimal(unsigned(text)),
        "float" | "double" => double(text),
        "integer" => integer(text),
        "nonNegativeInteger" => integer(text) && (!text.starts_with('-') || zero(text)),
        "positiveInteger" => integer(text) && !text.starts_with('-') && !zero(text),
        "nonPositiveInteger" => integer(text) && (text.starts_with('-') || zero(text)),
        "negativeInteger" => integer(text) && text.starts_with('-') && !zero(text),
        "long" => within(text, i64::MIN.into(), i64::MAX.into()),
        "int" => within(text, i32::MIN.into(), i32::MAX.into()),
        "short" => within(text, i16::MIN.into(), i16::MAX.into()),
        "byte" => within(text, i8::MIN.into(), i8::MAX.into()),
        "unsignedLong" => within(text, 0, u64::MAX.into()),
        "unsignedInt" => within(text, 0, u32::MAX.into()),
        "unsignedShort" => within(text, 0, u16::MAX.into()),
        "unsignedByte" => within(text, 0, u8::MAX.into()),
        "hexBinary" => text.len().is_multiple_of(2) && text.bytes().all(|b| b.is_ascii_hexdigit()),
        "language" => language(text),
        "normalizedString" => !text.contains(['\t', '\n', '\r']),
        "token" => {
            !text.contains(['\t', '\n', '\r'])
                && !text.contains("  ")
                && text.trim_matches(' ') == text
        },
        "dateTime" => text.parse::<DateTime>().is_ok(),
        "dateTimeStamp" => text
            .parse::<DateTime>()
            .is_ok_and(|time| time.timezone_offset().is_some()),
        _ => return None,
    })
}

fn unsigned(text: &str) -> &str {
    text.strip_prefix(['+', '-']).unwrap_or(text)
}

fn digits(text: &str) -> bool {
    text.bytes().all(|byte| byte.is_ascii_digit())
}

fn integer(text: &str) -> bool {
    let text = unsigned(text);
    !text.is_empty() && digits(text)
}

fn zero(text: &str) -> bool {
    unsigned(text).bytes().all(|byte| byte == b'0')
}

fn within(text: &str, least: i128, most: i128) -> bool {
    integer(text)
        && text
            .parse::<i128>()
            .is_ok_and(|value| (least..=most).contains(&value))
}

fn decimal(text: &str) -> bool {
    let (whole, part) = text.split_once('.').unwrap_or((text, ""));
    digits(whole) && digits(part) && !(whole.is_empty() && part.is_empty())
}

fn double(text: &str) -> bool {
    let number = unsigned(text);
    if text == "NaN" || number == "INF" {
        return true;
    }
    match number.split_once(['e', 'E']) {
        Some((mantissa, exponent)) => decimal(mantissa) && integer(exponent),
        None => decimal(number),
    }
}

fn language(text: &str) -> bool {
    text.split('-').enumerate().all(|(index, part)| {
        (1..=8).contains(&part.len())
            && part
                .bytes()
                .all(|byte| byte.is_ascii_alphabetic() || index > 0 && byte.is_ascii_digit())
    })
}
