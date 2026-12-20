use std::borrow::Cow;

use memchr::memmem;

/// Replace every literal `from` with `to`, borrowing the input when nothing
/// matched (no output allocation, nothing to write back).
///
/// One SIMD-accelerated `memmem` scan in the common no-match case; the output
/// buffer is created lazily on the first match. This is cheaper than a
/// `contains` guard followed by `str::replace`, which scans twice and
/// allocates even on a miss.
#[must_use]
pub(crate) fn replace_literal_cow<'a>(text: &'a str, from: &str, to: &str) -> Cow<'a, str> {
    replace_literal_cow_with(text, from, |out| out.push_str(to))
}

/// Like [`replace_literal_cow`], but builds the replacement into the output
/// buffer with a closure. Useful when `to` would itself need an allocation
/// (e.g. `format!(" {} ", bracket)`): the closure only runs on an actual
/// match, so the no-match path stays allocation-free.
#[must_use]
pub(crate) fn replace_literal_cow_with<'a, F>(
    text: &'a str,
    from: &str,
    mut push_to: F,
) -> Cow<'a, str>
where
    F: FnMut(&mut String),
{
    if from.is_empty() {
        // Match `str::replace` semantics: insert between chars and at both
        // ends (std reports empty matches at every char boundary).
        let mut out = String::with_capacity(text.len());
        push_to(&mut out);
        for (_, ch) in text.char_indices() {
            out.push(ch);
            push_to(&mut out);
        }
        return Cow::Owned(out);
    }
    let mut out: Option<String> = None;
    let mut last = 0usize;
    // `from` is valid UTF-8 and occurs inside valid UTF-8 `text`, so every
    // match offset (and `last + from.len()`) is a char boundary.
    for i in memmem::find_iter(text.as_bytes(), from.as_bytes()) {
        let buf = out.get_or_insert_with(|| String::with_capacity(text.len()));
        buf.push_str(&text[last..i]);
        push_to(buf);
        last = i + from.len();
    }
    match out {
        Some(mut buf) => {
            buf.push_str(&text[last..]);
            Cow::Owned(buf)
        }
        None => Cow::Borrowed(text),
    }
}

#[cfg(test)]
mod tests {
    use std::borrow::Cow;

    use super::{replace_literal_cow, replace_literal_cow_with};

    fn check(text: &str, from: &str, to: &str) {
        assert_eq!(
            replace_literal_cow(text, from, to).as_ref(),
            text.replace(from, to),
            "text: {text:?}, from: {from:?}, to: {to:?}"
        );
        assert_eq!(
            replace_literal_cow_with(text, from, |out| out.push_str(to)).as_ref(),
            text.replace(from, to),
            "closure: text: {text:?}, from: {from:?}, to: {to:?}"
        );
    }

    #[test]
    fn borrows_when_absent() {
        assert!(matches!(
            replace_literal_cow("пад'ём", "&nbsp;", " "),
            Cow::Borrowed("пад'ём")
        ));
        assert!(matches!(
            replace_literal_cow_with("пад'ём", "&nbsp;", |out| out.push(' ')),
            Cow::Borrowed("пад'ём")
        ));
    }

    #[test]
    fn matches_str_replace() {
        for (text, from, to) in [
            ("", "x", "y"),
            ("abc", "x", "y"),
            ("a&nbsp;b", "&nbsp;", " "),
            ("&nbsp;&nbsp;", "&nbsp;", " "),
            ("a\nb\n", "\n", "<br>"),
            ("пад'ём", "'", "ʼ"),
            ("Ꙁб", "Ꙁ", "ґ"),
            ("abc", "", "-"),
            ("яб", "", "ʼ"),
        ] {
            check(text, from, to);
        }
    }
}
