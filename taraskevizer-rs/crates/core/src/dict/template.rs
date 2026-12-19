//! Compile-time parsed replacement templates.
//!
//! A replacement string like `абанэн$1` is *never* scanned while converting
//! text. [`replacement!`] runs a const-fn scanner over the string literals in
//! `dict_batches!` invocations, so the resulting [`Template`] is a static list
//! of literal byte ranges and capture indices. The match loop only copies
//! those pieces into the output buffer.
//!
//! The raw `&str` pairs stay untouched for JSON generation; this module is an
//! additional, pre-digested view of the same literals.
//!
//! The only other entry point, [`Template::parse`], is for dictionaries whose
//! replacements arrive as dynamic strings (the JSON loaders and test oracles).
//! It uses the exact same scanner, so there is one definition of the `$`
//! syntax in the codebase.

use std::borrow::Cow;

/// One pre-parsed piece of a replacement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// Byte range in [`Template::source`].
    Lit(usize, usize),
    /// Numbered capture group. `0` is the whole match; groups in a combined
    /// batch regex get their wrapper offset added when expanding.
    Cap(usize),
    /// `$&` — the whole match.
    Whole,
    /// `$$` or `\$` — a literal dollar sign.
    Dollar,
}

/// A token produced by [`Scanner`], before it becomes a [`Part`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Token {
    Lit(usize, usize),
    Cap(usize),
    Whole,
    Dollar,
}

const fn part_from_token(tok: Token) -> Part {
    match tok {
        Token::Lit(a, b) => Part::Lit(a, b),
        Token::Cap(n) => Part::Cap(n),
        Token::Whole => Part::Whole,
        Token::Dollar => Part::Dollar,
    }
}

impl From<Token> for Part {
    fn from(tok: Token) -> Self {
        part_from_token(tok)
    }
}

/// Byte-level scanner for the replacement mini-language:
/// `$0`…`$N`, `$&`, `$$`, `\$`; a stray `$` stays literal.
pub(crate) struct Scanner<'a> {
    bytes: &'a [u8],
    pos: usize,
    lit_start: usize,
}

impl<'a> Scanner<'a> {
    pub(crate) const fn new(s: &'a str) -> Self {
        Self {
            bytes: s.as_bytes(),
            pos: 0,
            lit_start: 0,
        }
    }

    /// Next token, or `None` once the whole string has been consumed.
    pub(crate) const fn next(&mut self) -> Option<Token> {
        loop {
            if self.pos == self.bytes.len() {
                if self.lit_start < self.bytes.len() {
                    let start = self.lit_start;
                    self.lit_start = self.bytes.len();
                    return Some(Token::Lit(start, self.bytes.len()));
                }
                return None;
            }

            let b = self.bytes[self.pos];
            let backslash_dollar =
                b == b'\\' && self.pos + 1 < self.bytes.len() && self.bytes[self.pos + 1] == b'$';

            if b != b'$' && !backslash_dollar {
                self.pos += 1;
                continue;
            }

            // Token boundary: flush any literal run before it first.
            if self.lit_start < self.pos {
                let start = self.lit_start;
                let end = self.pos;
                self.lit_start = self.pos;
                return Some(Token::Lit(start, end));
            }

            if backslash_dollar {
                self.pos += 2;
                self.lit_start = self.pos;
                return Some(Token::Dollar);
            }

            // b == '$': consume it, then inspect what follows.
            self.pos += 1;
            if self.pos == self.bytes.len() {
                // Trailing '$' stays literal (it is inside the lit run).
                continue;
            }

            let c = self.bytes[self.pos];
            if c.is_ascii_digit() {
                let mut n = 0usize;
                while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_digit() {
                    n = n * 10 + (self.bytes[self.pos] - b'0') as usize;
                    self.pos += 1;
                }
                self.lit_start = self.pos;
                return Some(Token::Cap(n));
            }

            if c == b'&' || c == b'$' {
                self.pos += 1;
                self.lit_start = self.pos;
                return if c == b'&' {
                    Some(Token::Whole)
                } else {
                    Some(Token::Dollar)
                };
            }

            // Stray '$': keep it in the literal run and continue scanning.
        }
    }
}

/// Number of [`Part`]s in `s` at compile time.
#[must_use]
pub const fn part_count(s: &str) -> usize {
    let mut scanner = Scanner::new(s);
    let mut n = 0;
    while scanner.next().is_some() {
        n += 1;
    }
    n
}

/// Fill a compile-time sized array with the parts of `s`.
#[must_use]
pub const fn parse_into<const N: usize>(s: &'static str) -> [Part; N] {
    let mut scanner = Scanner::new(s);
    let mut parts = [Part::Cap(0); N];
    let mut i = 0;
    while let Some(tok) = scanner.next() {
        parts[i] = part_from_token(tok);
        i += 1;
    }
    parts
}

#[derive(Clone, Debug)]
enum Parts {
    Static(&'static [Part]),
    Owned(Box<[Part]>),
}

impl Parts {
    fn as_slice(&self) -> &[Part] {
        match self {
            Parts::Static(p) => p,
            Parts::Owned(p) => p,
        }
    }
}

/// A replacement string parsed once, with byte ranges into `source` instead
/// of `$` syntax to interpret at match time.
#[derive(Clone, Debug)]
pub struct Template {
    source: Cow<'static, str>,
    parts: Parts,
}

impl Template {
    /// Build from a compile-time parsed array. Used by [`replacement!`].
    #[must_use]
    pub const fn from_static(source: &'static str, parts: &'static [Part]) -> Self {
        Self {
            source: Cow::Borrowed(source),
            parts: Parts::Static(parts),
        }
    }

    /// Parse a dynamic replacement string (JSON loaders, test oracles).
    /// This is the only place runtime input is scanned; the conversion loop
    /// never sees `$` handling.
    #[must_use]
    pub fn parse(s: &str) -> Self {
        let mut scanner = Scanner::new(s);
        let mut parts = Vec::new();
        while let Some(tok) = scanner.next() {
            parts.push(Part::from(tok));
        }
        Self {
            source: Cow::Owned(s.to_string()),
            parts: Parts::Owned(parts.into_boxed_slice()),
        }
    }

    /// Append the expanded replacement to `out`.
    ///
    /// `capture(i)` resolves a group number (`0` is the whole match);
    /// `base` is the wrapper offset for a combined batch regex. Missing
    /// captures contribute nothing, matching the historical behavior.
    pub fn expand_into<'c, F>(&self, mut capture: F, base: usize, out: &mut String)
    where
        F: FnMut(usize) -> Option<&'c str>,
    {
        for part in self.parts.as_slice() {
            match *part {
                Part::Lit(a, b) => out.push_str(&self.source[a..b]),
                Part::Cap(0) | Part::Whole => {
                    if let Some(s) = capture(0) {
                        out.push_str(s);
                    }
                }
                Part::Cap(n) => {
                    if let Some(s) = capture(n + base) {
                        out.push_str(s);
                    }
                }
                Part::Dollar => out.push('$'),
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn parts(&self) -> &[Part] {
        self.parts.as_slice()
    }
}

/// Parse a replacement string literal at compile time.
///
/// ```ignore
/// const T: Template = replacement!("абанэн$1");
/// ```
#[macro_export]
macro_rules! replacement {
    ($s:expr) => {{
        const __N: usize = $crate::dict::template::part_count($s);
        const __P: [$crate::dict::template::Part; __N] =
            $crate::dict::template::parse_into::<__N>($s);
        $crate::dict::template::Template::from_static($s, &__P)
    }};
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIMPLE: Template = replacement!("абанэн$1");
    const MULTI: Template = replacement!("$1($2|ая) $3");

    fn expand(t: &Template, groups: &[&str], base: usize) -> String {
        let mut out = String::new();
        t.expand_into(|i| groups.get(i).copied(), base, &mut out);
        out
    }

    #[test]
    fn compile_time_template() {
        assert_eq!(SIMPLE.parts(), &[Part::Lit(0, 12), Part::Cap(1)]);
        assert_eq!(expand(&SIMPLE, &["", "т"], 0), "абанэнт");
        // With a combined-regex base of 2, `$1` resolves to group 3.
        assert_eq!(expand(&SIMPLE, &["", "", "", "ц"], 2), "абанэнц");
        assert_eq!(expand(&MULTI, &["", "а", "б", "в"], 0), "а(б|ая) в");
    }

    #[test]
    fn matches_dynamic_parse() {
        const N: usize = 16;
        for s in [
            "абанэн$1",
            "$1ар ",
            "$0 $& $$ $1x",
            "\\$1 $2",
            "plain",
            "",
            "$",
            "x$",
            "$&y",
        ] {
            let dynamic = Template::parse(s);
            let static_parts = parse_into::<N>(s);
            assert_eq!(dynamic.parts(), &static_parts[..part_count(s)], "{s:?}");
        }
    }

    #[test]
    fn escapes() {
        let t = Template::parse("$0 $& $$ \\$ $1x");
        assert_eq!(expand(&t, &["M", "c"], 0), "M M $ $ cx");
    }
}
