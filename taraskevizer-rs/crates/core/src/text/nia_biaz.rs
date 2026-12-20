use super::utf8_char_len;

/// Consonant cluster of the `не`/`без` rules: `[бвгджзйклмнпрстфхцчшўьʼ]`.
fn is_zw_cons(ch: char) -> bool {
    matches!(
        ch,
        'б' | 'в'
            | 'г'
            | 'д'
            | 'ж'
            | 'з'
            | 'й'
            | 'к'
            | 'л'
            | 'м'
            | 'н'
            | 'п'
            | 'р'
            | 'с'
            | 'т'
            | 'ф'
            | 'х'
            | 'ц'
            | 'ч'
            | 'ш'
            | 'ў'
            | 'ь'
            | 'ʼ'
    )
}

/// Vowel of the `не`/`без` rules: `[аеёіоуыэюя]`.
fn is_zw_vow(ch: char) -> bool {
    matches!(
        ch,
        'а' | 'е' | 'ё' | 'і' | 'о' | 'у' | 'ы' | 'э' | 'ю' | 'я'
    )
}

/// ` ...[ая]ў | ну␣` lookahead of the `б[ея]з` / `(пра|цера)?з` rules.
///
/// ` і\S*[ая]ў`: after ` і`, some non-whitespace run containing `[ая]ў`
/// (greedy `\S*` backtracks, so any position works); `ну ` is literal.
fn has_nu_imlau(s: &str) -> bool {
    if s.starts_with("ну ") {
        return true;
    }
    if !s.starts_with(" і") {
        return false;
    }
    // After ` і` (space + 2-byte `і`): scan a non-whitespace run for `[ая]ў`.
    let mut i = 1 + 'і'.len_utf8();
    while i < s.len() {
        let ch = s[i..].chars().next().unwrap_or('\0');
        if ch.is_whitespace() {
            break;
        }
        if ch == 'а' || ch == 'я' {
            let j = i + ch.len_utf8();
            if s[j..].starts_with('ў') {
                return true;
            }
        }
        i += ch.len_utf8();
    }
    false
}

/// `[бвгджзйклмнпрстфхцчшўьʼ]*.\u{301}` lookahead: a stress mark preceded by
/// one arbitrary (`\n`-less) char after a consonant run.
///
/// The regex backtracks the run, so this holds iff an acute sits at
/// char-index `m` with `1 <= m <= run+1` and a non-`\n` char before it.
///
/// Streaming: only chars `0..=run+1` are ever inspected, so this runs in
/// O(run) time with O(1) memory. (The old version `collect()`ed the whole
/// remainder into a `Vec<char>` per call — O(chunk²) on `не`-heavy text.)
fn has_acute(s: &str) -> bool {
    let mut run = 0usize;
    let mut open = true;
    let mut prev = '\0';
    for (idx, ch) in s.chars().enumerate() {
        if idx >= 1 {
            // While the run is still open, `run == idx`, so the check
            // below always applies; once closed, `run` is final.
            let r = if open { idx } else { run };
            if idx > r + 1 {
                break;
            }
            if ch == '́' && prev != '\n' {
                return true;
            }
        }
        if open {
            if is_zw_cons(ch) {
                run += 1;
            } else {
                open = false;
            }
        }
        prev = ch;
    }
    false
}

/// `[бвгджзйклмнпрстфхцчшўьʼ]*[аеёіоуыэюя][бвгджзйклмнпрстфхцчшўьʼ]*␣`
/// lookahead: a phonetic word (consonants, vowel, consonants, space).
///
/// Deterministic left-to-right: the sets are disjoint, so no backtracking
/// can ever succeed where the greedy run fails.
fn has_phonetic_word(s: &str) -> bool {
    let mut it = s.chars();
    let mut c = it.next();
    while matches!(c, Some(ch) if is_zw_cons(ch)) {
        c = it.next();
    }
    if !matches!(c, Some(ch) if is_zw_vow(ch)) {
        return false;
    }
    c = it.next();
    while matches!(c, Some(ch) if is_zw_cons(ch)) {
        c = it.next();
    }
    matches!(c, Some(' '))
}

/// Preposition blacklist of the generic `не → ня` rule.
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

/// `IA_WORDS` replacement, now driven by `GrammarDB` stress data.
///
/// ` не`/` без` become ` ня`/` бяз` when the following word has stress on
/// its first syllable. The word set comes from the verified `GrammarDB`
/// release (see `crate::dict::grammardb`); the old hand-maintained prefix
/// lists are gone. Both heads are handled in one scan: anchors are disjoint
/// and a match consumes its whole word, so merged == sequential.
pub(crate) fn ia_words(text: &str) -> String {
    const HEADS: &[(&str, &str)] = &[(" не", " ня"), (" без", " бяз")];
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
                // Disjoint 2nd byte: the other head cannot match at `i`.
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
                    if let Some(n) = crate::dict::grammardb::first_stressed_prefix(&text[p..]) {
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

/// The four generic rules merged into one scan over spaces.
///
/// Anchors are disjoint (`не␣`, `без`/`бяз`, `(пра|цера)?з`), and at a
/// ` без` position the original order (`без → бяз`, then `б[ея]з → бязь`)
/// is chained: after `без → бяз`, the same spot is re-tested for `бязь`.
/// Every other anchor maps to exactly one rule, so one pass equals the four
/// sequential `replace_all` calls.
fn explicit_pass(text: &str) -> String {
    if !text.contains(' ') {
        return text.to_string();
    }
    let bytes = text.as_bytes();
    let len = bytes.len();
    let mut out = String::with_capacity(len + 16);
    let mut flush = 0usize;
    let mut i = 0usize;
    while i < len {
        if bytes[i] != b' ' {
            i += if bytes[i] < 0x80 {
                1
            } else {
                utf8_char_len(bytes[i])
            };
            continue;
        }
        // ` не ` → ` ня ` with phonetic lookahead + preposition guard.
        // ` не ` is space(1) + `н`(2) + `е`(2) + space(1) = 6 bytes.
        if text[i..].starts_with(" не ") {
            let after = i + " не ".len();
            if (has_acute(&text[after..]) || has_phonetic_word(&text[after..]))
                && !is_prep(&text[after..])
            {
                out.push_str(&text[flush..i]);
                out.push_str(" ня ");
                flush = after;
                i = after;
                continue;
            }
        }
        // ` без` / ` бяз` (+ optional `ь` for `без`).
        // Both heads are space(1) + 3×2 bytes = 7 bytes.
        if text[i..].starts_with(" без") || text[i..].starts_with(" бяз") {
            let is_bez = text[i..].starts_with(" без");
            let after = i + " без".len();
            if is_bez {
                // ` без(?=ь? (?:acute|phonetic))` → ` бяз`, then chain `бязь`.
                let mut p = after;
                if text[p..].starts_with('ь') {
                    p += 'ь'.len_utf8();
                }
                if text[p..].starts_with(' ')
                    && (has_acute(&text[p + 1..]) || has_phonetic_word(&text[p + 1..]))
                {
                    out.push_str(&text[flush..i]);
                    out.push_str(" бяз");
                    flush = after;
                    if has_nu_imlau(&text[after..]) {
                        out.push('ь');
                    }
                    i = after;
                    continue;
                }
            }
            // ` б[ея]з(?= і\S*[ая]ў|ну )` → ` бязь`.
            if has_nu_imlau(&text[after..]) {
                out.push_str(&text[flush..i]);
                out.push_str(" бязь");
                flush = after;
                i = after;
                continue;
            }
        }
        // ` (?:пра|цера)?з(?= і\S*[ая]ў|ну )` → `$0ь`.
        let zlen = if text[i..].starts_with(" цераз") {
            " цераз".len() // 11
        } else if text[i..].starts_with(" праз") {
            " праз".len() // 9
        } else if text[i..].starts_with(" з") {
            " з".len() // 3
        } else {
            0
        };
        if zlen > 0 && has_nu_imlau(&text[i + zlen..]) {
            out.push_str(&text[flush..i + zlen]);
            out.push('ь');
            flush = i + zlen;
            i += zlen;
            continue;
        }
        i += 1;
    }
    out.push_str(&text[flush..]);
    out
}

/// `end_z_soften_and_nia_biaz` without the regex engine or `iawords.json`.
///
/// `IA_WORDS` entries first (word-list `не → ня`, `без → бяз`), then the
/// four generic rules — the same order as the original sequential
/// `replace_all` calls.
pub(crate) fn end_z_soften_and_nia_biaz(text: &str) -> String {
    explicit_pass(&ia_words(text))
}

#[cfg(test)]
mod tests {
    use super::{
        end_z_soften_and_nia_biaz, explicit_pass, has_acute, has_nu_imlau, has_phonetic_word,
        ia_words, is_prep,
    };

    // Oracle for the four *generic* rules only. The word list is now data
    // driven (GrammarDB), so it is tested separately below.
    fn fancy_explicit(text: &str) -> String {
        use super::super::fancy_test::fancy_replace_all;
        let mut t = text.to_string();
        for (pat, rep) in [
            (
                r" не (?=[бвгджзйклмнпрстфхцчшўьʼ]*.\u{301}|[бвгджзйклмнпрстфхцчшўьʼ]*[аеёіоуыэюя][бвгджзйклмнпрстфхцчшўьʼ]* )(?!а[бд]? |б[ея]зь? |[дз]а |д?ля |дзеля |[нп]ад? |пр[аы] |празь? |у |церазь? )",
                " ня ",
            ),
            (
                r" без(?=ь? (?:[бвгджзйклмнпрстфхцчшўьʼ]*.\u{301}|[бвгджзйклмнпрстфхцчшўьʼ]*[аеёіоуыэюя][бвгджзйклмнпрстфхцчшўьʼ]* ))",
                " бяз",
            ),
            (r" б[ея]з(?= і\S*[ая]ў|ну )", " бязь"),
            (r" (?:пра|цера)?з(?= і\S*[ая]ў|ну )", "$0ь"),
        ] {
            let re = fancy_regex::Regex::new(pat).unwrap();
            t = fancy_replace_all(&re, &t, rep);
        }
        t
    }

    fn check_explicit(input: &str) {
        assert_eq!(
            explicit_pass(input),
            fancy_explicit(input),
            "input: {input:?}"
        );
    }

    #[test]
    fn explicit_ne_nia() {
        for input in [
            "не маю часу",
            "не ма",
            "не мост",
            "не ста́ну",
            "не ста\u{301}ну",
            "не веды",
            "не буду ",
        ] {
            check_explicit(input);
        }
    }

    #[test]
    fn explicit_prep_blacklist() {
        for prep in [
            "а",
            "аб",
            "ад",
            "без",
            "безь",
            "бяз",
            "бязь",
            "да",
            "за",
            "ля",
            "для",
            "дзеля",
            "на",
            "над",
            "па",
            "пад",
            "пра",
            "пры",
            "праз",
            "празь",
            "у",
            "цераз",
            "церазь",
        ] {
            check_explicit(&format!("не {prep} x"));
        }
    }

    #[test]
    fn explicit_bez_biaz() {
        for input in [
            "без вокнаў",
            "без ма",
            "без мост",
            "без ведаў",
            "безь ма ",
            "безь ведаў",
            "без клубных",
            "без  ма",
        ] {
            check_explicit(input);
        }
    }

    #[test]
    fn bez_imlau_and_nu() {
        for input in [
            "без імглаў",
            "без імяў",
            "без іаў",
            "без іх",
            "без ну ",
            "без ну",
            "бяз імглаў",
            "з імглаў",
            "з імяў",
            "з ну ",
            "праз імглаў",
            "праз ну ",
            "цераз ну ",
            "цераз імяў",
            "праз іх",
            "з іх",
            "праца",
            "праз",
            "без",
        ] {
            check_explicit(input);
        }
    }

    #[test]
    fn consumption_order() {
        for input in [
            "не буду не ма",
            "не буду без ведаў",
            "без ведаў не ма",
            "не веды не веды",
            "не буду не буду не ма",
            "без мела без ведаў",
            "не трэба не ма",
            "не кашамі не ма",
        ] {
            check_explicit(input);
        }
    }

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
            ("x не веды y", "x ня веды y"),
            // Not first-stressed in GrammarDB → unchanged.
            (" не імглаў", " не імглаў"),
            (" не забудзьцеся", " не забудзьцеся"),
            (" без імглаў", " без імглаў"),
            ("не", "не"),
            (" не ", " не "),
        ] {
            assert_eq!(ia_words(input), expected, "input: {input:?}");
        }
    }

    #[test]
    fn full_pipeline_uses_stress_data() {
        assert_eq!(end_z_soften_and_nia_biaz(" не веды"), " ня веды");
        assert_eq!(end_z_soften_and_nia_biaz(" не мост"), " ня мост");
        assert_eq!(end_z_soften_and_nia_biaz(" без ведаў"), " бяз ведаў");
    }

    #[test]
    fn helpers() {
        assert!(has_acute("ма\u{301}"));
        assert!(has_acute("вма\u{301}x"));
        assert!(!has_acute("ма"));
        assert!(!has_acute(""));
        assert!(!has_acute("\u{301}"));
        assert!(has_phonetic_word("ма "));
        assert!(has_phonetic_word("мост "));
        assert!(has_phonetic_word("а "));
        assert!(!has_phonetic_word("ма"));
        assert!(!has_phonetic_word("ведаў "));
        assert!(!has_phonetic_word(""));
        assert!(is_prep("а x"));
        assert!(is_prep("безь x"));
        assert!(is_prep("церазь x"));
        assert!(!is_prep("ма x"));
        assert!(!is_prep(""));
        assert!(has_nu_imlau("ну "));
        assert!(has_nu_imlau(" імяў"));
        assert!(has_nu_imlau(" іаў"));
        assert!(!has_nu_imlau("ну"));
        assert!(!has_nu_imlau(" іх"));
        assert!(!has_nu_imlau(""));
    }
}
