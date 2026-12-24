//! Numbers, each with one text.

pub(super) fn digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit())
}

pub(super) fn boolean(text: &str) -> Option<String> {
    match text {
        "true" | "1" => Some("true".to_owned()),
        "false" | "0" => Some("false".to_owned()),
        _ => None,
    }
}

pub(super) fn integer(text: &str) -> Option<String> {
    digits(text.strip_prefix(['+', '-']).unwrap_or(text)).then(|| decimal(text))?
}

/// The digits that count, with a `-` if it is below zero and a fraction if it is not whole.
pub(super) fn decimal(text: &str) -> Option<String> {
    let (whole, part) = parts(text.strip_prefix(['+', '-']).unwrap_or(text))?;
    let whole = whole.trim_start_matches('0');
    let part = part.trim_end_matches('0');
    let mut read = String::with_capacity(text.len() + 1);
    if text.starts_with('-') && !(whole.is_empty() && part.is_empty()) {
        read.push('-');
    }
    read.push_str(if whole.is_empty() { "0" } else { whole });
    if !part.is_empty() {
        read.push('.');
        read.push_str(part);
    }
    Some(read)
}

/// The digits on both sides of the point. One side can have none.
fn parts(unsigned: &str) -> Option<(&str, &str)> {
    let (whole, part) = unsigned.split_once('.').unwrap_or((unsigned, ""));
    let right = match (whole, part) {
        ("", part) => digits(part),
        (whole, "") => digits(whole),
        (whole, part) => digits(whole) && digits(part),
    };
    right.then_some((whole, part))
}

/// Whether the text of a decimal is a whole number that is not outside of the bounds.
pub(super) fn whole(read: &str, least: Option<i128>, most: Option<i128>) -> bool {
    if read.contains('.') {
        return false;
    }
    match read.parse::<i128>() {
        Ok(number) => {
            least.is_none_or(|least| least <= number) && most.is_none_or(|most| number <= most)
        },
        Err(_) if read.starts_with('-') => least.is_none(),
        Err(_) => most.is_none(),
    }
}

pub(super) fn float(text: &str) -> Option<String> {
    let number: f32 = floating(text)?.parse().ok()?;
    Some(format!("{number:?}"))
}

pub(super) fn double(text: &str) -> Option<String> {
    let number: f64 = floating(text)?.parse().ok()?;
    Some(format!("{number:?}"))
}

/// The text, if XSD has it for a floating-point number. Rust reads more, such as `infinity`.
fn floating(text: &str) -> Option<&str> {
    let unsigned = text.strip_prefix(['+', '-']).unwrap_or(text);
    if text == "NaN" || unsigned == "INF" {
        return Some(text);
    }
    let (number, power) = unsigned.split_once(['e', 'E']).unwrap_or((unsigned, "0"));
    parts(number)?;
    digits(power.strip_prefix(['+', '-']).unwrap_or(power)).then_some(text)
}
