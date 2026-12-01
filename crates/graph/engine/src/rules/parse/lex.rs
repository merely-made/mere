// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

/// Tokens are slices into the source. SPARQL term and expression syntax stays
/// with spargebra. This scanner only finds the draft's structural delimiters.
pub(super) fn tokens(mut text: &str) -> Vec<&str> {
    let mut result = Vec::new();
    while !text.is_empty() {
        text = text.trim_start_matches(char::is_whitespace);
        let Some(first) = text.chars().next() else {
            break;
        };
        if first == '#' {
            text = text.find(['\n', '\r']).map_or("", |end| &text[end..]);
            continue;
        }
        let len = match first {
            '\'' | '"' => {
                let delimiter = if text.as_bytes().get(..3) == Some(&[first as u8; 3]) {
                    3
                } else {
                    1
                };
                let mut escaped = false;
                let mut end = text.len();
                for (offset, character) in text[delimiter..].char_indices() {
                    let offset = offset + delimiter;
                    if !escaped
                        && text[offset..].as_bytes().get(..delimiter)
                            == Some(&[first as u8; 3][..delimiter])
                    {
                        end = offset + delimiter;
                        break;
                    }
                    escaped = !escaped && character == '\\';
                }
                end
            },
            '<' if text.starts_with("<<") => 2,
            '<' => text[1..]
                .find(|c: char| c.is_whitespace() || matches!(c, '<' | '>' | '{' | '}' | '"'))
                .filter(|index| text.as_bytes()[index + 1] == b'>')
                .map_or(1, |end| end + 2),
            ':' if text.starts_with(":=") => 2,
            '.' if !text.as_bytes().get(1).is_some_and(u8::is_ascii_digit) => 1,
            '?' | '$' => text[1..]
                .char_indices()
                .find(|(_, c)| {
                    !(c.is_alphanumeric() || *c == '_' || !c.is_ascii() && !c.is_whitespace())
                })
                .map_or(text.len(), |(index, _)| index + 1),
            '{' | '}' | '(' | ')' | '[' | ']' | ',' | '>' | '|' => 1,
            _ => {
                let mut escaped = false;
                text.char_indices()
                    .skip(1)
                    .find_map(|(index, c)| {
                        let stop = !escaped
                            && (c.is_whitespace()
                                || "{}()[],<>|#\"'".contains(c)
                                || text[index..].starts_with(":="));
                        escaped = !escaped && c == '\\';
                        stop.then_some(index)
                    })
                    .unwrap_or(text.len())
            },
        };
        result.push(&text[..len]);
        text = &text[len..];
    }
    result
}
