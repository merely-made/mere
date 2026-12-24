//! Strings, names and bytes.

/// Whether XSD has all characters of a text.
pub(super) fn characters(text: &str) -> bool {
    !text.contains(['\0', '\u{FFFE}', '\u{FFFF}'])
}

pub(super) fn normalized(text: &str) -> bool {
    !text.contains(['\t', '\n', '\r'])
}

pub(super) fn token(text: &str) -> bool {
    normalized(text) && !text.contains("  ") && text.trim_matches(' ') == text
}

pub(super) fn language(text: &str) -> bool {
    text.split('-').enumerate().all(|(at, part)| {
        let mut bytes = part.bytes();
        (1..=8).contains(&part.len())
            && bytes.all(|byte| byte.is_ascii_alphabetic() || at > 0 && byte.is_ascii_digit())
    })
}

pub(super) fn name_token(text: &str) -> bool {
    !text.is_empty() && text.chars().all(inside_a_name)
}

pub(super) fn name(text: &str) -> bool {
    text.starts_with(first_in_a_name) && text.chars().all(inside_a_name)
}

pub(super) fn name_without_colon(text: &str) -> bool {
    name(text) && !text.contains(':')
}

fn first_in_a_name(c: char) -> bool {
    matches!(c, ':' | '_' | 'A'..='Z' | 'a'..='z' | '\u{C0}'..='\u{D6}' | '\u{D8}'..='\u{F6}'
        | '\u{F8}'..='\u{2FF}' | '\u{370}'..='\u{37D}' | '\u{37F}'..='\u{1FFF}'
        | '\u{200C}'..='\u{200D}' | '\u{2070}'..='\u{218F}' | '\u{2C00}'..='\u{2FEF}'
        | '\u{3001}'..='\u{D7FF}' | '\u{F900}'..='\u{FDCF}' | '\u{FDF0}'..='\u{FFFD}'
        | '\u{10000}'..='\u{EFFFF}')
}

fn inside_a_name(c: char) -> bool {
    first_in_a_name(c)
        || matches!(c, '-' | '.' | '0'..='9' | '\u{B7}' | '\u{300}'..='\u{36F}'
            | '\u{203F}'..='\u{2040}')
}

pub(super) fn hex(text: &str) -> Option<String> {
    let read = text.len().is_multiple_of(2) && text.bytes().all(|byte| byte.is_ascii_hexdigit());
    read.then(|| text.to_ascii_uppercase())
}

/// XSD lets one space follow each character but the last.
pub(super) fn base64(text: &str) -> Option<String> {
    if text.starts_with(' ') || text.ends_with(' ') || text.contains("  ") {
        return None;
    }
    let read: String = text.split(' ').collect();
    let full = read.trim_end_matches('=');
    let known = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'/');
    // The bits that belong to no byte are zero.
    let ends = match read.len() - full.len() {
        0 => true,
        1 => full.ends_with(|c| "AEIMQUYcgkosw048".contains(c)),
        2 => full.ends_with(['A', 'Q', 'g', 'w']),
        _ => false,
    };
    (ends && read.len().is_multiple_of(4) && full.bytes().all(known)).then_some(read)
}
