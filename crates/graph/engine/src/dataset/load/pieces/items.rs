//! JSON-LD can be cut between the items of the array that it is, or that its `@graph` has.
//!
//! Such items know nothing of each other. In `{"@context": …, "@graph": […]}` they know what is before them, so each
//! piece begins with it. But the context or the `@id` of the graph can also stand behind them. Then the pieces are read
//! again with these. If there is no context before the items, all wait for the end of the text.

use memchr::memchr2;

use super::{Cut, End, Look, Unsure};

/// If there is more than this before or behind the items, nothing is cut.
const OPENING: usize = if cfg!(test) { 400 } else { 1 << 16 };

#[derive(Default)]
pub(super) struct Items {
    /// Everything before is looked at.
    at: usize,
    /// How many brackets are open, with the one of the items.
    depth: usize,
    /// All up to the bracket of the items, and an item that says nothing.
    opening: Vec<u8>,
    /// Whether a context stands before the items, if they are in an object.
    context: Option<bool>,
}

impl Items {
    /// Whether the text has come to the items.
    fn open(&mut self, text: &[u8]) -> Result<bool, Unsure> {
        let mut tokens = Tokens { text, at: 0 };
        let Some(context) = tokens.opening().transpose()? else {
            return Ok(false);
        };
        if tokens.at > OPENING {
            return Err(Unsure);
        }
        self.at = tokens.at;
        self.depth = 1;
        self.opening = [&text[..tokens.at], b"{}"].concat();
        self.context = context;
        Ok(true)
    }
}

impl Look for Items {
    fn go_on(&mut self, text: &[u8]) -> Result<Option<Cut>, Unsure> {
        if self.opening.is_empty() && !self.open(text)? {
            return Ok(None);
        }
        let mut cut = None;
        while let Some(&byte) = text.get(self.at) {
            match byte {
                _ if self.depth == 0 => break,
                b'"' => {
                    let Some(end) = end_of_string(text, self.at) else {
                        break;
                    };
                    self.at = end;
                    continue;
                },
                b'[' | b'{' => self.depth += 1,
                b'}' if self.depth == 1 => return Err(Unsure),
                b']' | b'}' => {
                    self.depth -= 1;
                    if self.depth == 0 && self.context.is_some() {
                        cut = Some(self.at);
                    }
                },
                b',' if self.depth == 1 => {
                    // The next piece would hide that there is no item before it
                    if self.opening.len() - 2 == end_of_text(&text[..self.at]) {
                        return Err(Unsure);
                    }
                    cut = Some(self.at);
                },
                _ => {},
            }
            self.at += 1;
        }
        Ok(cut.map(|at| Cut { at, inside: true }))
    }

    fn opening(&self) -> &[u8] {
        &self.opening
    }

    fn closing(&self, _: Cut) -> &[u8] {
        if self.context.is_some() { b"]}" } else { b"]" }
    }

    fn moved(&mut self, from: usize, to: usize) {
        self.at = self.at - from + to;
    }

    fn reader(&mut self) -> Option<super::Reader> {
        None
    }

    fn end(&mut self, text: &[u8]) -> Result<End, Unsure> {
        let cut = self.go_on(text)?;
        let Some(context) = self.context else {
            return Ok(End::Alone);
        };
        if let Some(cut) = cut {
            return Ok(End::Cut(cut));
        }
        let mut tokens = Tokens { text, at: self.at };
        Ok(match tokens.closing().ok_or(Unsure)?? {
            [] if context => End::Alone,
            [] => End::Keys(Vec::new()),
            keys if keys.len() > OPENING => return Err(Unsure),
            keys => End::Keys([keys, b","].concat()),
        })
    }

    fn waits(&self) -> Option<bool> {
        self.context.map(|before| !before)
    }
}

fn is_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\r' | b'\n')
}

fn end_of_text(text: &[u8]) -> usize {
    text.iter()
        .rposition(|&byte| !is_space(byte))
        .map_or(0, |at| at + 1)
}

/// Behind the quote that ends the string which begins here.
fn end_of_string(text: &[u8], start: usize) -> Option<usize> {
    let mut at = start + 1;
    loop {
        at += memchr2(b'"', b'\\', text.get(at..)?)?;
        if text[at] == b'"' {
            return Some(at + 1);
        }
        at += 2;
    }
}

#[derive(PartialEq, Eq)]
enum Token<'t> {
    Sign(u8),
    /// As it is written.
    Text(&'t [u8]),
    Other,
}

impl Token<'_> {
    /// Another key makes a statement about the graph, or it is a name for one of these.
    fn is_for_all(&self) -> bool {
        matches!(self, Self::Text(b"@context" | b"@id"))
    }
}

struct Tokens<'t> {
    text: &'t [u8],
    at: usize,
}

/// Each gives nothing if the text ends before.
impl<'t> Tokens<'t> {
    /// Goes to the first item. If the items are in an object, says whether there is a context before them.
    ///
    /// A mistake here is not looked for, because each piece begins with this text.
    fn opening(&mut self) -> Option<Result<Option<bool>, Unsure>> {
        if self.text.starts_with("\u{FEFF}".as_bytes()) {
            self.at = 3;
        }
        match self.next()? {
            Token::Sign(b'[') => return Some(Ok(None)),
            Token::Sign(b'{') => {},
            _ => return Some(Err(Unsure)),
        }
        let mut context = false;
        loop {
            let (key, _colon) = (self.next()?, self.next()?);
            if key == Token::Text(b"@graph") {
                let items = self.next()? == Token::Sign(b'[');
                return Some(if items {
                    Ok(Some(context))
                } else {
                    Err(Unsure)
                });
            } else if !key.is_for_all() {
                return Some(Err(Unsure));
            }
            context |= key == Token::Text(b"@context");
            self.skip()?;
            let _comma = self.next()?;
        }
    }

    /// Goes from behind the items to the end of the text. Gives the keys there with their values, and with mistakes
    /// that they have.
    fn closing(&mut self) -> Option<Result<&'t [u8], Unsure>> {
        let mut start = None;
        loop {
            let end = self.at;
            match self.next()? {
                Token::Sign(b',') => {
                    start.get_or_insert(self.at);
                },
                Token::Sign(b'}') if end_of_text(self.text) == self.at => {
                    return Some(Ok(&self.text[start.unwrap_or(end)..end]));
                },
                _ => return Some(Err(Unsure)),
            }
            let (key, _colon) = (self.next()?, self.next()?);
            if !key.is_for_all() {
                return Some(Err(Unsure));
            }
            self.skip()?;
        }
    }

    /// Goes behind a value.
    fn skip(&mut self) -> Option<()> {
        let mut depth = 0_usize;
        loop {
            match self.next()? {
                Token::Sign(b'[' | b'{') => depth += 1,
                Token::Sign(b']' | b'}') => depth = depth.saturating_sub(1),
                _ => {},
            }
            if depth == 0 {
                return Some(());
            }
        }
    }

    fn next(&mut self) -> Option<Token<'t>> {
        let text = self.text;
        let start = self.at + text[self.at..].iter().position(|&byte| !is_space(byte))?;
        let (token, end) = match text[start] {
            sign @ (b'{' | b'}' | b'[' | b']' | b':' | b',') => (Token::Sign(sign), start + 1),
            b'"' => {
                let end = end_of_string(text, start)?;
                (Token::Text(&text[start + 1..end - 1]), end)
            },
            _ => {
                let ends = |&byte: &u8| is_space(byte) || b"}],".contains(&byte);
                (Token::Other, start + text[start..].iter().position(ends)?)
            },
        };
        self.at = end;
        Some(token)
    }
}
