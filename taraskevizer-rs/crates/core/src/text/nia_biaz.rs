use super::utf8_char_len;

/// Vowel of the `не`/`без` rules: `[аеёіоуыэюя]`.
fn is_zw_vow(ch: char) -> bool {
    matches!(
        ch,
        'а' | 'е' | 'ё' | 'і' | 'о' | 'у' | 'ы' | 'э' | 'ю' | 'я'
    )
}

/// Combining acute stress mark written after the stressed vowel.
const ACUTE: char = '\u{301}';

/// Vowel for explicit-stress scanning, including uppercase letters.
fn is_word_vowel(ch: char) -> bool {
    is_zw_vow(ch)
        || matches!(
            ch,
            'А' | 'Е' | 'Ё' | 'І' | 'О' | 'У' | 'Ы' | 'Э' | 'Ю' | 'Я'
        )
}

/// Characters that continue a word for explicit-stress scanning.
fn is_word_char(ch: char) -> bool {
    ch.is_alphabetic() || matches!(ch, ACUTE | '\'' | 'ʼ' | '’' | '-')
}

/// Result of scanning the following word for an explicit acute mark.
enum WordStress {
    /// No acute mark in the word: use the `GrammarDB` first-stressed set.
    Absent,
    /// The acute follows the first vowel; holds the word's byte length.
    First(usize),
    /// An acute is present, but not after the first vowel: do not convert.
    NotFirst,
}

/// Scan the word at the start of `s` for an explicit acute stress mark.
///
/// An acute immediately after the first vowel marks first-syllable stress.
/// Any acute elsewhere in the word overrides `GrammarDB` and prevents the
/// conversion even when the unaccented form is first-stressed there.
fn word_stress(s: &str) -> WordStress {
    let Some((_, first)) = s.char_indices().next() else {
        return WordStress::Absent;
    };
    if !first.is_alphabetic() {
        return WordStress::Absent;
    }
    let mut seen_vowel = false;
    let mut prev_was_first_vowel = false;
    let mut first_vowel_stressed = false;
    let mut other_vowel_stressed = false;
    let mut end = 0usize;
    for (idx, ch) in s.char_indices() {
        if idx > 0 && !is_word_char(ch) {
            break;
        }
        end = idx + ch.len_utf8();
        if ch == ACUTE {
            if prev_was_first_vowel {
                first_vowel_stressed = true;
            } else {
                other_vowel_stressed = true;
            }
            prev_was_first_vowel = false;
        } else if is_word_vowel(ch) {
            if seen_vowel {
                prev_was_first_vowel = false;
            } else {
                seen_vowel = true;
                prev_was_first_vowel = true;
            }
        } else {
            prev_was_first_vowel = false;
        }
    }
    if first_vowel_stressed {
        WordStress::First(end)
    } else if other_vowel_stressed {
        WordStress::NotFirst
    } else {
        WordStress::Absent
    }
}

/// Byte length of the word at the start of `s` when it has exactly one
/// syllable (one Belarusian vowel). Returns `None` for multi-syllable words,
/// words without vowels, or text that does not start with a word.
fn one_syllable_word_len(s: &str) -> Option<usize> {
    let mut vowels = 0usize;
    let mut end = 0usize;
    for (idx, ch) in s.char_indices() {
        if idx == 0 {
            if !ch.is_alphabetic() {
                return None;
            }
        } else if !is_word_char(ch) {
            break;
        }
        end = idx + ch.len_utf8();
        if is_word_vowel(ch) {
            vowels += 1;
            if vowels > 1 {
                return None;
            }
        }
    }
    (vowels == 1).then_some(end)
}

/// Preposition blacklist of `ia_words`.
///
/// `(?!а[бд]? |б[ея]зь? |[дз]а |д?ля |дзеля |[нп]ад? |пр[аы] |празь? |у `
/// `|церазь? )`, expanded to literals.
fn is_prep(s: &str) -> bool {
    const PREPS: &[&str] = &[
        "а ",
        "аб ",
        "ад ",
        "без ",
        "безь ",
        "бяз ",
        "бязь ",
        "да ",
        "за ",
        "ля ",
        "для ",
        "дзеля ",
        "на ",
        "над ",
        "па ",
        "пад ",
        "пра ",
        "пры ",
        "праз ",
        "празь ",
        "у ",
        "цераз ",
        "церазь ",
    ];
    PREPS.iter().any(|p| s.starts_with(p))
}

/// `IA_WORDS` replacement driven by syllable count and `GrammarDB` stress data.
///
/// ` не`/` без`/` безь` become ` ня`/` бяз`/` бязь` when the following word
/// has one syllable and is not a preposition, without an accent lookup.
/// Otherwise the following word must have stress on its first syllable — in
/// the verified `GrammarDB` set (see `crate::dict::grammardb`) or marked with
/// an explicit acute after the first vowel. All heads are handled in one
/// scan: a match consumes its whole word, so merged == sequential.
pub(crate) fn ia_words(text: &str) -> String {
    const HEADS: &[(&str, &str)] = &[(" не", " ня"), (" безь", " бязь"), (" без", " бяз")];
    if !HEADS.iter().any(|(head, _)| text.contains(head)) {
        return text.to_string();
    }
    let bytes = text.as_bytes();
    let len = bytes.len();
    let mut out = String::with_capacity(len);
    let mut flush = 0usize;
    let mut i = 0usize;
    while i < len {
        if bytes[i] == b' ' {
            let mut done = false;
            for (head, repl) in HEADS {
                if !text[i..].starts_with(head) {
                    continue;
                }
                // `без` is a prefix of `безь`: the longer head must come first.
                let after = i + head.len();
                if after < len && bytes[after] == b' ' {
                    let mut p = after + 1;
                    if p < len && bytes[p] == b'(' {
                        p += 1;
                    }
                    // Prepositions are never preceded by `ня`/`бяз`, even
                    // when GrammarDB lists them with first-syllable stress.
                    // The original generic rule had this guard; the old
                    // hand-made word list simply didn't contain prepositions.
                    if is_prep(&text[p..]) {
                        break;
                    }
                    let n = if let Some(n) = one_syllable_word_len(&text[p..]) {
                        Some(n)
                    } else {
                        match word_stress(&text[p..]) {
                            WordStress::First(n) => Some(n),
                            WordStress::NotFirst => None,
                            WordStress::Absent => {
                                crate::dict::grammardb::first_stressed_prefix(&text[p..])
                            }
                        }
                    };
                    if let Some(n) = n {
                        let end = p + n;
                        out.push_str(&text[flush..i]);
                        out.push_str(repl);
                        out.push_str(&text[after..end]);
                        flush = end;
                        i = end;
                        done = true;
                    }
                }
                break;
            }
            if done {
                continue;
            }
            i += 1;
            continue;
        }
        i += if bytes[i] < 0x80 {
            1
        } else {
            utf8_char_len(bytes[i])
        };
    }
    out.push_str(&text[flush..]);
    out
}

#[cfg(test)]
mod tests {
    use super::{ia_words, is_prep, one_syllable_word_len, word_stress, WordStress};

    #[test]
    fn ia_words_from_grammardb() {
        // First-syllable stress comes from the GrammarDB release data.
        for (input, expected) in [
            (" не веды", " ня веды"),
            (" не буду", " ня буду"),
            (" не мост", " ня мост"),
            (" не (веды", " ня (веды"),
            (" не стану", " ня стану"),
            (" не зробіш", " ня зробіш"),
            (" без ведаў", " бяз ведаў"),
            (" без клубных", " бяз клубных"),
            (" безь ведаў", " бязь ведаў"),
            (" безь клубных", " бязь клубных"),
            ("x не веды y", "x ня веды y"),
            // One-syllable words convert directly, without an accent lookup or
            // a GrammarDB entry (`пса` is not in GrammarDB).
            (" не пса", " ня пса"),
            (" без пса", " бяз пса"),
            (" безь пса", " бязь пса"),
            (" не пса,", " ня пса,"),
            (" не пса́", " ня пса́"),
            // Explicit acute after the first vowel marks first-syllable stress,
            // including for forms absent from GrammarDB.
            (" не ста́ну", " ня ста́ну"),
            (" не ста\u{301}ну", " ня ста\u{301}ну"),
            (" не з'я́вішся", " ня з'я́вішся"),
            (" без клу́бных", " бяз клу́бных"),
            (" безь клу́бных", " бязь клу́бных"),
            // An acute after a later vowel overrides GrammarDB's first-stressed form.
            (" не стану́", " не стану́"),
            (" не веда́ў", " не веда́ў"),
            (" без веда́ў", " без веда́ў"),
            (" безь веда́ў", " безь веда́ў"),
            (" не забудзьцеся", " не забудзьцеся"),
            (" безь імглаў", " безь імглаў"),
            // Prepositions stay unchanged even when one-syllable or stressed.
            (" не пра ", " не пра "),
            (" без пра ", " без пра "),
            (" безь пра ", " безь пра "),
            ("не", "не"),
            (" не ", " не "),
        ] {
            assert_eq!(ia_words(input), expected, "input: {input:?}");
        }
    }

    #[test]
    fn helpers() {
        assert!(is_prep("а x"));
        assert!(is_prep("безь x"));
        assert!(is_prep("церазь x"));
        assert!(!is_prep("ма x"));
        assert!(!is_prep(""));
        assert_eq!(one_syllable_word_len("ма "), Some("ма".len()));
        assert_eq!(one_syllable_word_len("пса,"), Some("пса".len()));
        assert_eq!(one_syllable_word_len("стану "), None);
        assert_eq!(one_syllable_word_len(""), None);
        assert_eq!(one_syllable_word_len("!"), None);
        assert!(matches!(word_stress("ста́ну"), WordStress::First(_)));
        assert!(matches!(word_stress("стану́"), WordStress::NotFirst));
        assert!(matches!(word_stress("стану"), WordStress::Absent));
        assert!(matches!(word_stress(""), WordStress::Absent));
    }
}
