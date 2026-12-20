use super::utf8_char_len;

/// Whether `c` is in `[аеёіоуыэюя\u0301]`.
fn is_vowel_ji(c: char) -> bool {
    matches!(
        c,
        'а' | 'е' | 'ё' | 'і' | 'о' | 'у' | 'ы' | 'э' | 'ю' | 'я' | '́'
    )
}

/// Whether `s` (starting right after `і`) matches an i-word.
///
/// The word list comes from `GrammarDB` (see `crate::dict::grammardb`), not from
/// a hand-written regex. A lone combining acute still matches on its own, as
/// in the original `iwords` pattern.
pub(crate) fn matches_iwords(s: &str) -> bool {
    s.starts_with('\u{301}') || crate::dict::grammardb::iword_prefix(s).is_some()
}

/// Iotacize `і` → `й`/`йі` in phonetic contexts.
///
/// Equivalent to the four sequential replacements in `step_iotacize_ji`:
/// `/([V] )і ў/ → $1й у`, `/([V] )і / → $1й␣`,
/// `/([V] ?)і/ → $1йі`, `/ і(?=iwords)/ → ␣йі`
/// (where `V=[аеёіоуыэюя\u0301]`), but without the regex engine.
///
/// Two passes, like the original: the vowel pass first, then the `iwords`
/// pass. They can't merge into one: e.g. ` індыі ` contains `ыі`, which
/// the vowel pass turns into `ыйі`, breaking the `ндыі␣` lookahead —
/// checking the original text would wrongly match. The reverse needs no
/// loop (`й` ∉ `V`, inserted `і` is always preceded by `й`).
/// Each pass is a single scan, one allocation (output grows only by
/// inserted `й`, 2B each).
pub(crate) fn iotacize_ji(text: &str) -> String {
    iotacize_iwords(&iotacize_vowel_ji(text))
}

/// Vowel part: `/([V] )і ў/ → $1й у`, then `/([V] )і / → $1й␣`,
/// then `/([V] ?)і/ → $1йі` — three sequential passes in dict order.
///
/// They must not fuse: e1 and e2 matches can overlap at different starts
/// (`італіі і …`: e1 `і і ` at one position, e2 `іі` starting a char
/// earlier), and the earlier dict entry wins its full pass first. Fusing
/// lets the earlier-starting e2 destroy e1's match.
fn iotacize_vowel_ji(text: &str) -> String {
    iotacize_opt_space_ji(&iotacize_sp_ji(&iotacize_sp_u_ji(text)))
}

/// Entry 0: `(V )і ў` → `$1й у` (`V` + ` і ў`).
fn iotacize_sp_u_ji(text: &str) -> String {
    // Trailer ` і ў` is space + `і` + space + `ў` (6 bytes).
    const TRAILER: &str = " і ў";
    if !text.contains('і') {
        return text.to_string();
    }
    let bytes = text.as_bytes();
    let len = bytes.len();
    let mut out = String::with_capacity(len + 16);
    let mut flush_from = 0usize;
    let mut i = 0usize;
    while i < len {
        let b = bytes[i];
        // `V` is non-ASCII: ASCII bytes never start a match.
        if b.is_ascii() {
            i += 1;
            continue;
        }
        if let Some(v) = text[i..].chars().next() {
            if is_vowel_ji(v) && text[i + v.len_utf8()..].starts_with(TRAILER) {
                // `V` + space kept, then `й у`.
                let v_end = i + v.len_utf8() + 1;
                out.push_str(&text[flush_from..v_end]);
                out.push('й');
                out.push(' ');
                out.push('у');
                flush_from = i + v.len_utf8() + TRAILER.len();
                i = flush_from;
                continue;
            }
        }
        i += if bytes[i] < 0x80 {
            1
        } else {
            utf8_char_len(bytes[i])
        };
    }
    out.push_str(&text[flush_from..]);
    out
}

/// Entry 1: `(V )і␣` → `$1й␣` (`V` + ` і `, trailing space consumed).
fn iotacize_sp_ji(text: &str) -> String {
    // Trailer ` і ` is space + `і` + space (4 bytes).
    const TRAILER: &str = " і ";
    if !text.contains('і') {
        return text.to_string();
    }
    let bytes = text.as_bytes();
    let len = bytes.len();
    let mut out = String::with_capacity(len + 16);
    let mut flush_from = 0usize;
    let mut i = 0usize;
    while i < len {
        let b = bytes[i];
        // `V` is non-ASCII: ASCII bytes never start a match.
        if b.is_ascii() {
            i += 1;
            continue;
        }
        if let Some(v) = text[i..].chars().next() {
            if is_vowel_ji(v) && text[i + v.len_utf8()..].starts_with(TRAILER) {
                let v_end = i + v.len_utf8() + 1;
                out.push_str(&text[flush_from..v_end]);
                out.push('й');
                out.push(' ');
                flush_from = i + v.len_utf8() + TRAILER.len();
                i = flush_from;
                continue;
            }
        }
        i += if bytes[i] < 0x80 {
            1
        } else {
            utf8_char_len(bytes[i])
        };
    }
    out.push_str(&text[flush_from..]);
    out
}

/// Entry 2: `(V ?)і` → `$1йі` (optional single space kept in `$1`).
fn iotacize_opt_space_ji(text: &str) -> String {
    if !text.contains('і') {
        return text.to_string();
    }
    let bytes = text.as_bytes();
    let len = bytes.len();
    let mut out = String::with_capacity(len + 16);
    let mut flush_from = 0usize;
    let mut i = 0usize;
    while i < len {
        let b = bytes[i];
        // `V` is non-ASCII: ASCII bytes never start a match.
        if b.is_ascii() {
            i += 1;
            continue;
        }
        if let Some(v) = text[i..].chars().next() {
            if is_vowel_ji(v) {
                let mut j = i + v.len_utf8();
                if text[j..].starts_with(' ') {
                    j += 1;
                }
                if text[j..].starts_with('і') {
                    out.push_str(&text[flush_from..j]);
                    out.push('й');
                    out.push('і');
                    flush_from = j + 'і'.len_utf8();
                    i = flush_from;
                    continue;
                }
            }
        }
        i += if bytes[i] < 0x80 {
            1
        } else {
            utf8_char_len(bytes[i])
        };
    }
    out.push_str(&text[flush_from..]);
    out
}

/// `iwords` part: `/ і(?=iwords)/ → ␣йі`, single scan over `␣і`
/// occurrences with trie lookahead. Must run *after* the vowel pass:
/// e.g. ` індыі ` contains `ыі` which the vowel pass turns into `ыйі`,
/// breaking the `ндыі␣` lookahead — checking the original would wrongly match.
fn iotacize_iwords(text: &str) -> String {
    if !text.contains('і') {
        return text.to_string();
    }
    let bytes = text.as_bytes();
    let len = bytes.len();
    let mut out = String::with_capacity(len + 16);
    let mut flush_from = 0usize;
    let mut i = 0usize;
    // ` і` is space(1) + `і`(2).
    while i < len {
        let b = bytes[i];
        // The pattern starts with a space.
        if b != b' ' {
            i += if b.is_ascii() { 1 } else { utf8_char_len(b) };
            continue;
        }
        if text[i..].starts_with(" і") && matches_iwords(&text[i + 3..]) {
            out.push_str(&text[flush_from..=i]);
            out.push('й');
            out.push('і');
            flush_from = i + 3;
            i += 3;
            continue;
        }
        i += if bytes[i] < 0x80 {
            1
        } else {
            utf8_char_len(bytes[i])
        };
    }
    out.push_str(&text[flush_from..]);
    out
}

#[cfg(test)]
mod tests {
    use super::{iotacize_ji, matches_iwords};

    fn check(input: &str, expected: &str) {
        assert_eq!(iotacize_ji(input), expected, "input: {input:?}");
    }

    #[test]
    fn vowel_space_iu() {
        check("а і ў", "а й у");
        check("е і ў б", "е й у б");
        check("о і ў", "о й у");
        // No vowel before → unchanged by rules 1-3.
        check("б і ў", "б і ў");
        check(" і ў", " і ў");
    }

    #[test]
    fn vowel_space_i_space() {
        check("а і ", "а й ");
        check("а і б", "а й б");
        check("е і ", "е й ");
        check("б і ", "б і ");
    }

    #[test]
    fn vowel_opt_space_i() {
        check("аі", "айі");
        check("а і", "а йі");
        check("еі", "ейі");
        check("оі", "ойі");
        check("эі", "эйі");
        check("ббі", "ббі");
        check("аіў", "айіў");
    }

    #[test]
    fn iwords_from_grammardb() {
        // The i-word list now comes from `GrammarDB`, not the old hand-built
        // regex: words that exist in GrammarDB start to match, and entries
        // that don't (e.g. `р `, `ітры`) no longer do.
        for (input, expected) in [
            (" ібіс", " йібіс"),
            (" іксі", " іксі"),
            (" іх", " йіх"),
            (" і́", " йі́"),
            (" іб", " іб"),
            (" імама", " імама"),
            (" ім ", " йім "),
            (" ір ", " ір "),
            (" іл ", " йіл "),
            (" іва ", " іва "),
            (" ітары", " ітары"),
            (" ітар", " ітар"),
            (" ітры", " ітры"),
            (" іхны", " йіхны"),
            (" іцвін", " йіцвін"),
            (" іцьвін", " іцьвін"),
            (" ішыяс", " йішыяс"),
        ] {
            check(input, expected);
        }
    }

    #[test]
    fn overlap_non_overlapping() {
        // `ііі`: first `іі` → `ійі`, third stays (regex skips consumed `і`).
        check("ііі", "ійіі");
        check("а іі", "а йіі");
        // Trailing-space priority: `V␣і␣` wins over `V␣і`.
        check("а і ", "а й ");
        // `V␣і␣ў` wins over `V␣і␣`.
        check("а і ў", "а й у");
        // Cross-entry overlap: e1 (`V␣і␣`) wins its full pass over e2
        // (`V ?і`) starting a char earlier.
        check("італіі і імператар", "італійі й імператар");
        check("а і і б", "а й і б");
    }

    #[test]
    fn data_driven_regressions() {
        for (input, expected) in [
            ("", ""),
            ("і", "і"),
            ("іі", "ійі"),
            ("а і ў", "а й у"),
            ("а і б", "а й б"),
            ("б і ў", "б і ў"),
            (" ібіс", " йібіс"),
            (" ібсэн", " ібсэн"),
            (" ібіс іксі", " йібіс іксі"),
            ("а ібіс", "а йібіс"),
            ("з іншага", "з йіншага"),
            ("а і ў ібіс", "а й у йібіс"),
            (" і м іксі", " і м іксі"),
            ("emoji 😀 ібіс end", "emoji 😀 йібіс end"),
            ("а́ і ў", "а́ й у"),
            ("але і ён", "але й ён"),
            ("я і смяяўся", "я й смяяўся"),
        ] {
            check(input, expected);
        }
        // Matcher spot checks (the set holds the part after the `і`).
        assert!(matches_iwords("біс"));
        assert!(matches_iwords("хны"));
        assert!(matches_iwords("́"));
        assert!(!matches_iwords("б"));
        assert!(!matches_iwords(""));
    }
}
