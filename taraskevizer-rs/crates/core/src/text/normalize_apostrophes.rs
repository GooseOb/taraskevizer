use super::utf8_char_len;

/// Whether `c` is a letter from the Cyrillic script.
///
/// Covers the Cyrillic block, its supplement and the extended blocks that
/// contain letters (Belarusian `ґ`, `ё` and historical letters included).
/// `is_alphabetic` filters out the few non-letter code points sharing those
/// blocks (e.g. combining marks).
fn is_cyrillic_letter(c: char) -> bool {
    let cp = c as u32;
    c.is_alphabetic()
        && matches!(
            cp,
            0x0400..=0x052F    // Cyrillic + Cyrillic Supplement
                | 0x1C80..=0x1C8F  // Cyrillic Extended-C
                | 0x1E030..=0x1E08F // Cyrillic Extended-D
                | 0xA640..=0xA69F  // Cyrillic Extended-A/B
        )
}

/// Replace `'`, `` ` ``, `’` with `ʼ` only when it sits between two Cyrillic
/// letters. Apostrophes in Latin words, quotes and code spans are left alone.
///
/// Equivalent to ``/(?<=\p{Cyrillic})['`’](?=\p{Cyrillic})/g``, but without
/// the regex engine: single pass, one allocation, byte-level scanning.
pub(crate) fn normalize_apostrophes(text: &str) -> String {
    let bytes = text.as_bytes();
    let len = bytes.len();
    let mut out = String::with_capacity(len);
    let mut flush_from = 0usize;
    let mut i = 0usize;
    // Quotes are rare, so skip whole chars to step over Cyrillic text
    // 2 bytes at a time instead of byte-by-byte. `i` always stays on a
    // char boundary (`&str` is valid UTF-8), so all slicing is safe.
    while i < len {
        let b = bytes[i];
        // (quote, byte length): `'` / `` ` `` are 1 byte, `’` is 3 bytes.
        // The 3-byte check runs only for 3-byte chars, so ASCII/Cyrillic
        // positions pay just the two comparisons above.
        let qlen = if b == b'\'' || b == b'`' {
            1
        } else if utf8_char_len(b) == 3 && text[i..].starts_with('’') {
            '’'.len_utf8()
        } else {
            i += utf8_char_len(b);
            continue;
        };
        // Both neighbours must be Cyrillic letters. `chars().next_back()`
        // on the prefix and `chars().next()` on the suffix are O(1) here:
        // UTF-8 chars are at most 4 bytes, and `i`/`i + qlen` are boundaries.
        let replace = text[..i]
            .chars()
            .next_back()
            .is_some_and(is_cyrillic_letter)
            && text[i + qlen..]
                .chars()
                .next()
                .is_some_and(is_cyrillic_letter);
        if replace {
            out.push_str(&text[flush_from..i]);
            out.push('ʼ');
            flush_from = i + qlen;
        }
        i += qlen;
    }
    out.push_str(&text[flush_from..]);
    out
}

#[cfg(test)]
mod tests {
    use super::{is_cyrillic_letter, normalize_apostrophes};

    fn check_apos(input: &str, expected: &str) {
        assert_eq!(normalize_apostrophes(input), expected, "input: {input:?}");
    }

    #[test]
    fn apos_replaces_between_cyrillic() {
        check_apos("пад'ём", "падʼём");
        check_apos("пад`ём", "падʼём");
        check_apos("пад’ём", "падʼём");
        check_apos("з'ява", "зʼява");
        check_apos("аб'ект", "абʼект");
        check_apos("ад'езд", "адʼезд");
        check_apos("інтэрв'ю", "інтэрвʼю");
        check_apos("мыш'як", "мышʼяк");
        check_apos("т'юрынґ", "тʼюрынґ"); // `ґ` counts as Cyrillic
        check_apos("Пад'ём", "Падʼём"); // capital on the left
        check_apos("пад'Ём", "падʼЁм"); // capital on the right
        check_apos("пад'ё'м", "падʼёʼм"); // both quotes are flanked
        check_apos("падʼём", "падʼём"); // already normalized, stays untouched
    }

    #[test]
    fn apos_keeps_outside_cyrillic() {
        // Latin words and quotes / code spans.
        check_apos("", "");
        check_apos("'", "'");
        check_apos("`", "`");
        check_apos("’", "’");
        check_apos("don't", "don't");
        check_apos("a'b", "a'b");
        check_apos("'hello'", "'hello'");
        check_apos("`# note`, `hello`, 'hello'", "`# note`, `hello`, 'hello'");
        check_apos("'a", "'a");
        check_apos("a'", "a'");
        check_apos("a'.", "a'.");
        check_apos("a'😀", "a'😀");
        // Missing or non-Cyrillic neighbour on either side.
        check_apos("'ём", "'ём");
        check_apos("пад'", "пад'");
        check_apos("пад' ", "пад' ");
        check_apos("пад'\tb", "пад'\tb");
        check_apos("пад'\nb", "пад'\nb");
        check_apos("пад'😀", "пад'😀");
        check_apos("пад'.", "пад'.");
        check_apos("пад'hello", "пад'hello");
        check_apos("don'ём", "don'ём");
    }

    #[test]
    fn cyrillic_letter_class() {
        for c in ['а', 'я', 'ё', 'ґ', 'Ё', 'І', 'і', 'ў', 'Ԁ', 'Ꙁ'] {
            assert!(is_cyrillic_letter(c), "U+{:04X}", c as u32);
        }
        for c in ['a', 'Z', 'ʼ', '’', '1', ' ', '\u{0301}', '\u{200B}'] {
            assert!(!is_cyrillic_letter(c), "U+{:04X}", c as u32);
        }
    }

    #[test]
    fn apos_matches_fancy_regex() {
        let re = fancy_regex::Regex::new(r"(?<=\p{Cyrillic})['`’](?=\p{Cyrillic})").unwrap();
        let inputs = [
            "",
            "'",
            "`",
            "’",
            "ʼ",
            "a'b",
            "don't",
            "'hello'",
            "пад'ём",
            "пад`ём",
            "пад’ём",
            "з'ява аб'яднанне",
            "пад'ё'м",
            "пад'😀",
            "— ’quote’ —",
            "г'е",
        ];
        for input in inputs {
            let expected = re.replace_all(input, "ʼ").into_owned();
            assert_eq!(normalize_apostrophes(input), expected, "input: {input:?}");
        }
    }
}
