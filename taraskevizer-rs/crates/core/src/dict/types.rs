use regex::Regex;
use serde::Deserialize;
use std::borrow::Cow;
use std::fmt::Write as _;

use super::template::Template;

#[derive(Debug, Clone, Deserialize)]
pub struct DictEntry {
    #[serde(alias = "p")]
    pub pattern: String,
    #[serde(alias = "r")]
    pub result: String,
}

enum SequentialEntry {
    Literal(String, String),
    Std(Regex, Template),
}

/// One entry prepared for the matcher: raw text for `str::replace` literals
/// and a parsed template for regex replacements. Nothing here is scanned
/// again when text is converted.
struct PreparedEntry {
    pattern: String,
    result: String,
    template: Template,
}

/// One regex batch applied in a single left-to-right pass.
///
/// The batch compiles to ONE combined regex
/// `(?P<__b0__>p0)|(?P<__b1__>p1)|…` so the regex engine traverses the text
/// once. Dispatch is by which `__b{i}__` wrapper participated. Each
/// alternative carries a template whose capture indices are relative to the
/// original pattern; the wrapper group id is added when expanding, so no
/// replacement string is rewritten or parsed at runtime.
struct RegexBatch {
    re: Regex,
    /// `(wrapper_group_id, template)` per alternative, in order.
    alternatives: Vec<(usize, Template)>,
}

impl RegexBatch {
    fn new(entries: &[PreparedEntry]) -> Self {
        assert!(
            !entries.is_empty(),
            "RegexBatch::new called with empty entries"
        );
        // Group counts per pattern (excluding the wrapper we are about to add).
        let mut group_counts: Vec<usize> = Vec::with_capacity(entries.len());
        for entry in entries {
            let re = Regex::new(&entry.pattern).unwrap_or_else(|_| {
                panic!(
                    "Failed to compile regex pattern: {:?} (result: {:?})",
                    entry.pattern, entry.result
                )
            });
            // `captures_len` includes group 0.
            group_counts.push(re.captures_len().saturating_sub(1));
        }

        let mut combined = String::new();
        let mut alternatives: Vec<(usize, Template)> = Vec::with_capacity(entries.len());
        // wrapper_id for pattern i = 1 + sum_{j<i}(1 + g_j)
        let mut next_id: usize = 1;
        for (i, entry) in entries.iter().enumerate() {
            if i > 0 {
                combined.push('|');
            }
            let wrapper = next_id;
            let _ = write!(combined, "(?P<__b{i}__>{})", entry.pattern);
            alternatives.push((wrapper, entry.template.clone()));
            next_id += 1 + group_counts[i];
        }
        let re = Regex::new(&combined).unwrap_or_else(|_| {
            panic!(
                "Failed to compile combined regex batch ({} entries)",
                entries.len()
            )
        });
        Self { re, alternatives }
    }

    /// Borrowed when nothing matches (no allocation); owned otherwise.
    /// Expansion writes directly into the output buffer (no per-match
    /// intermediate `String`).
    fn replace_all_cow<'t>(&self, text: &'t str) -> Cow<'t, str> {
        if !self.re.is_match(text) {
            return Cow::Borrowed(text);
        }
        let mut result = String::with_capacity(text.len());
        let mut last_end = 0;
        let mut matched = false;
        for cap in self.re.captures_iter(text) {
            let Some(m) = cap.get(0) else { continue };
            matched = true;
            result.push_str(&text[last_end..m.start()]);
            // Exactly one wrapper participates; first hit wins (dict order).
            let mut dispatched = false;
            for (wrapper_id, tpl) in &self.alternatives {
                if cap.get(*wrapper_id).is_some() {
                    // The wrapper is also this pattern's first group, so its
                    // id is exactly the offset of the pattern's own captures
                    // (`$1` → group `wrapper_id + 1`).
                    tpl.expand_into(|i| cap.get(i).map(|g| g.as_str()), *wrapper_id, &mut result);
                    dispatched = true;
                    break;
                }
            }
            if !dispatched {
                // Should be unreachable; copy the match verbatim to stay total.
                result.push_str(m.as_str());
            }
            last_end = m.end();
        }
        if !matched {
            // `is_match` said yes but no match materialized (unreachable in
            // practice); borrow instead of returning an identical copy.
            return Cow::Borrowed(text);
        }
        result.push_str(&text[last_end..]);
        Cow::Owned(result)
    }
}

/// A compiled dictionary: a few ordered single-pass batches followed by one
/// ordered sequential tail.
///
/// * Batches `0..n-1` each traverse the text once, replacing several patterns
///   simultaneously (no rescanning of replacement text within the batch).
/// * The last batch (`sequential`) keeps the historical per-entry
///   `str::replace` / `regex` loop for patterns that cannot be batched
///   (order-sensitive exceptions, cascading rules).
///
/// JSON shape is `{p, r}[][]`: outer vec = batches, last inner vec =
/// sequential entries. Replacements are parsed into static [`Template`]s at
/// **compile time** for the built-in dictionaries (see [`dict_batches!`]);
/// no `$` syntax is interpreted while converting text.
pub struct CompiledDict {
    single_pass: Vec<RegexBatch>,
    sequential: Vec<SequentialEntry>,
}

impl CompiledDict {
    /// Flat sequential dictionary (historical behavior): every entry runs in
    /// order, literals via `str::replace`, regexes via the `regex` engine.
    /// Used for tests; production dicts use the batched constructors below.
    pub fn new(entries: &[DictEntry]) -> Self {
        let prepared: Vec<PreparedEntry> = entries.iter().map(prepare_dynamic).collect();
        Self {
            single_pass: Vec::new(),
            sequential: compile_sequential(&prepared),
        }
    }

    /// Batched dictionary from `&[(&str, &str)]` batches (used by examples and
    /// tests that only have raw strings). Parses those strings once here;
    /// the built-in dictionaries use [`Self::new_batched_preparsed`] instead,
    /// which has zero runtime parsing.
    #[must_use]
    pub fn new_batched_str(batches: &[&[(&str, &str)]]) -> Self {
        let owned: Vec<Vec<DictEntry>> = batches
            .iter()
            .map(|b| {
                b.iter()
                    .map(|(p, r)| DictEntry {
                        pattern: (*p).to_string(),
                        result: (*r).to_string(),
                    })
                    .collect()
            })
            .collect();
        Self::new_batched_entries(&owned)
    }

    /// Batched dictionary from owned entry batches (JSON `{p, r}[][]`).
    /// Same contract as [`Self::new_batched_str`]. This is the only path that
    /// parses replacement strings out of runtime data.
    #[must_use]
    pub fn new_batched_entries(batches: &[Vec<DictEntry>]) -> Self {
        let prepared: Vec<Vec<PreparedEntry>> = batches
            .iter()
            .map(|b| b.iter().map(prepare_dynamic).collect())
            .collect();
        Self::build_batched(prepared)
    }

    /// Production constructor: raw pairs for JSON generation/sync plus the
    /// same entries parsed into [`Template`]s at compile time. No replacement
    /// string is ever scanned at runtime.
    ///
    /// # Panics
    /// Panics if the raw batches and template batches have different shapes.
    #[must_use]
    pub fn new_batched_preparsed(
        raw: &[&[(&'static str, &'static str)]],
        templates: &[&[Template]],
    ) -> Self {
        assert_eq!(
            raw.len(),
            templates.len(),
            "raw batches and template batches must match"
        );
        let batches: Vec<Vec<PreparedEntry>> = raw
            .iter()
            .zip(templates)
            .map(|(entries, tpls)| {
                assert_eq!(
                    entries.len(),
                    tpls.len(),
                    "raw entries and templates must match"
                );
                entries
                    .iter()
                    .zip(tpls.iter())
                    .map(|((p, result), tpl)| PreparedEntry {
                        pattern: (*p).to_string(),
                        result: (*result).to_string(),
                        template: tpl.clone(),
                    })
                    .collect()
            })
            .collect();
        Self::build_batched(batches)
    }

    fn build_batched(mut batches: Vec<Vec<PreparedEntry>>) -> Self {
        if batches.is_empty() {
            return Self {
                single_pass: Vec::new(),
                sequential: Vec::new(),
            };
        }
        let tail = batches.pop().expect("non-empty");
        let single_pass = batches
            .into_iter()
            .filter(|b| !b.is_empty())
            .map(|b| RegexBatch::new(&b))
            .collect();
        Self {
            single_pass,
            sequential: compile_sequential(&tail),
        }
    }

    /// Apply batches in order: each single-pass batch traverses once, then
    /// the sequential tail runs per-entry. Short-circuits non-matching
    /// batches/passes like the old loop did.
    #[must_use]
    pub fn replace_all(&self, text: &str) -> String {
        self.replace_all_cow(text).into_owned()
    }

    /// Borrowed when the whole dictionary is a no-op (no allocation, not
    /// even the historical initial `text.to_string()`); owned otherwise.
    /// Intermediate batches reuse one buffer instead of cloning per batch.
    ///
    /// # Panics
    ///
    /// Panics if an internal output buffer that was just set cannot be
    /// borrowed (an internal invariant violation).
    pub fn replace_all_cow<'t>(&self, text: &'t str) -> Cow<'t, str> {
        // `buf` is `None` until the first actual change; `cur` borrows either
        // `text` or `buf`. This keeps the common no-match case at zero
        // allocations across all ~100 single-pass batches.
        let mut buf: Option<String> = None;
        let mut cur: &str = text;
        for batch in &self.single_pass {
            if let Cow::Owned(s) = batch.replace_all_cow(cur) {
                buf = Some(s);
                cur = buf.as_ref().expect("just set");
            }
        }
        for entry in &self.sequential {
            match entry {
                SequentialEntry::Literal(pattern, replacement) => {
                    if cur.contains(pattern.as_str()) {
                        // Borrow of `cur` (possibly into `buf`) ends before
                        // the assignment below.
                        let next: String = cur.replace(pattern, replacement);
                        match &mut buf {
                            Some(owned) => *owned = next,
                            None => buf = Some(next),
                        }
                        cur = buf.as_ref().expect("just set");
                    }
                }
                SequentialEntry::Std(re, tpl) => {
                    // NOTE: delegating to `re.replace_all(&result, &str)` uses the
                    // `regex` crate's `&str` Replacer, which (in the current
                    // `regex` 1.13.x) mis-expands a backreference `$N` that is
                    // immediately followed by another letter (e.g. `$1JI` -> ""),
                    // silently dropping characters. The pre-parsed template
                    // expander does not have that problem.
                    if re.is_match(cur) {
                        let next = replace_all_std(re, cur, tpl);
                        if let Some(owned) = &mut buf {
                            *owned = next;
                            cur = buf.as_ref().expect("just set");
                        } else {
                            buf = Some(next);
                            cur = buf.as_ref().expect("just set");
                        }
                    }
                }
            }
        }
        buf.map_or_else(|| Cow::Borrowed(text), Cow::Owned)
    }

    #[must_use]
    pub fn has_entries(&self) -> bool {
        !self.single_pass.is_empty() || !self.sequential.is_empty()
    }

    /// Number of single-pass batches (excludes the sequential tail).
    #[must_use]
    pub fn batch_count(&self) -> usize {
        self.single_pass.len()
    }
}

fn prepare_dynamic(entry: &DictEntry) -> PreparedEntry {
    PreparedEntry {
        pattern: entry.pattern.clone(),
        result: entry.result.clone(),
        template: Template::parse(&entry.result),
    }
}

fn compile_sequential(entries: &[PreparedEntry]) -> Vec<SequentialEntry> {
    let mut compiled: Vec<SequentialEntry> = Vec::with_capacity(entries.len());
    for entry in entries {
        if !has_regex_meta(&entry.pattern) {
            compiled.push(SequentialEntry::Literal(
                entry.pattern.clone(),
                entry.result.clone(),
            ));
        } else if let Ok(re) = Regex::new(&entry.pattern) {
            compiled.push(SequentialEntry::Std(re, entry.template.clone()));
        } else {
            panic!(
                "Failed to compile regex pattern: {:?} (result: {:?})",
                entry.pattern, entry.result
            );
        }
    }
    compiled
}

/// Apply `re` to `text`, expanding the pre-parsed template for every match.
fn replace_all_std(re: &Regex, text: &str, tpl: &Template) -> String {
    let mut result = String::with_capacity(text.len());
    let mut last_end = 0;
    for cap in re.captures_iter(text) {
        let Some(m) = cap.get(0) else { continue };
        result.push_str(&text[last_end..m.start()]);
        tpl.expand_into(|i| cap.get(i).map(|g| g.as_str()), 0, &mut result);
        last_end = m.end();
    }
    result.push_str(&text[last_end..]);
    result
}

/// Check if a pattern string contains regex metacharacters.
/// Used to split sequential-tail entries into `str::replace` literals vs
/// `regex` entries (single-pass batches always use the combined regex).
pub(crate) fn has_regex_meta(pattern: &str) -> bool {
    pattern.contains('\\')
        || pattern.contains('(')
        || pattern.contains(')')
        || pattern.contains('[')
        || pattern.contains(']')
        || pattern.contains('.')
        || pattern.contains('*')
        || pattern.contains('+')
        || pattern.contains('?')
        || pattern.contains('^')
        || pattern.contains('$')
        || pattern.contains('|')
        || pattern.contains('{')
        || pattern.contains('}')
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::replacement;

    fn make_entry(p: &str, r: &str) -> DictEntry {
        DictEntry {
            pattern: p.to_string(),
            result: r.to_string(),
        }
    }

    #[test]
    fn test_literal_simple() {
        let entries = vec![make_entry("планета", "плянэта")];
        let dict = CompiledDict::new(&entries);
        assert_eq!(dict.replace_all("планета"), "плянэта");
    }

    #[test]
    fn test_regex_simple() {
        let entries = vec![make_entry("се(?:к?)(ц)ы[ія]", "сэ$1ыя")];
        let dict = CompiledDict::new(&entries);
        assert_eq!(dict.replace_all("секцыя"), "сэцыя");
    }

    #[test]
    fn test_mixed_literal_and_regex() {
        let entries = vec![
            make_entry("планета", "плянэта"),
            make_entry("се(?:к?)(ц)ы[ія]", "сэ$1ыя"),
        ];
        let dict = CompiledDict::new(&entries);
        assert_eq!(dict.replace_all("планета секцыя"), "плянэта сэцыя");
    }

    #[test]
    fn test_soften_loop() {
        let dict =
            crate::text::FancyDict::new(&[("пэндзлік", "пэндзлік"), ("дз(?=[еёіюяь])", "дзь")]);
        assert_eq!(dict.replace_all("пэндзлік"), "пэндзлік");
        assert_eq!(dict.replace_all("дзі"), "дзьі");
    }

    #[test]
    fn test_order_preserved() {
        // Simulate the ганконг case: regex then literal AC
        let dict =
            crate::text::FancyDict::new(&[(" ган(?=к|ак )", " ґан"), ("ґанконг", "ганконґ")]);
        let result = dict.replace_all(" ганконг ");
        assert_eq!(result, " ганконґ ", "got: {result:?}");
    }

    fn make_batches(raw: &[&[(&str, &str)]]) -> Vec<Vec<DictEntry>> {
        raw.iter()
            .map(|b| b.iter().map(|(p, r)| make_entry(p, r)).collect())
            .collect()
    }

    #[test]
    fn test_batched_literal_single_pass() {
        // Two literals in one batch replace simultaneously in one pass.
        let batches = make_batches(&[&[("аахен", "аахэн"), (" абасід", " абасыд")], &[("x", "y")]]);
        let dict = CompiledDict::new_batched_entries(&batches);
        assert_eq!(dict.batch_count(), 1);
        assert_eq!(dict.replace_all("аахен  абасід x"), "аахэн  абасыд y");
    }

    #[test]
    fn test_batched_literal_no_rescan() {
        // Simultaneous: replacement text is not rescanned within the batch.
        // Sequential would double-expand брэстам → ((брэста|…)…); single-pass
        // keeps one variation level.
        let batches = make_batches(&[
            &[
                ("брэстам", "(брэста|берасьце)м"),
                ("брэста", "(брэста|берасьця)"),
            ],
            &[("q", "q")],
        ]);
        let dict = CompiledDict::new_batched_entries(&batches);
        assert_eq!(dict.replace_all("брэстам"), "(брэста|берасьце)м");
    }

    #[test]
    fn test_batched_regex_backrefs() {
        // Combined regex batch maps template capture indices onto the
        // combined group numbers.
        let batches = make_batches(&[
            &[
                ("абанен([тц])", "абанэн$1"),
                (" абвер(а[мў]? |[ыу] | )", " абвэр$1"),
            ],
            &[("z", "z")],
        ]);
        let dict = CompiledDict::new_batched_entries(&batches);
        assert_eq!(dict.replace_all("абанент"), "абанэнт");
        assert_eq!(dict.replace_all(" абвера "), " абвэра ");
        assert_eq!(dict.replace_all("абаненц  абверы "), "абанэнц  абвэры ");
    }

    #[test]
    fn test_batched_cross_batch_cascade() {
        // General → exception across batches preserves cascading (village
        // protection): batch 1 converts, batch 2 reverts.
        let batches = make_batches(&[
            &[(" берн", " бэрн")],
            &[(" бэрнік", " бернік")],
            &[("w", "w")],
        ]);
        let dict = CompiledDict::new_batched_entries(&batches);
        assert_eq!(dict.batch_count(), 2);
        // " бернік" (е): batch 1 fires (берн prefix), batch 2 reverts.
        assert_eq!(dict.replace_all(" бернік"), " бернік");
        // " бэрнік" (э): batch 1 misses, batch 2 converts.
        assert_eq!(dict.replace_all(" бэрнік"), " бернік");
    }

    #[test]
    fn test_batched_gankong_split() {
        // Ганконг needs general (with backref) in an earlier batch than the
        // exception; same-batch simultaneous would stop after the first step.
        let batches = make_batches(&[
            &[(" ган(к|ак )", " ґан$1")],
            &[("ґанконг", "ганконґ")],
            &[("e", "e")],
        ]);
        let dict = CompiledDict::new_batched_entries(&batches);
        assert_eq!(dict.replace_all(" ганконг"), " ганконґ");
    }

    #[test]
    fn test_batched_str_constructor() {
        let dict = CompiledDict::new_batched_str(&[&[("a", "b"), ("c", "d")], &[("e", "f")]]);
        assert_eq!(dict.batch_count(), 1);
        assert_eq!(dict.replace_all("a c e"), "b d f");
    }

    #[test]
    fn test_compile_time_batched_templates() {
        // Same entries as test_batched_regex_backrefs, but with replacements
        // parsed by `replacement!` at compile time.
        const RAW: &[&[(&str, &str)]] = &[
            &[
                ("абанен([тц])", "абанэн$1"),
                (" абвер(а[мў]? |[ыу] | )", " абвэр$1"),
            ],
            &[("z", "z")],
        ];
        const TPL: &[&[Template]] = &[
            &[replacement!("абанэн$1"), replacement!(" абвэр$1")],
            &[replacement!("z")],
        ];
        let dict = CompiledDict::new_batched_preparsed(RAW, TPL);
        assert_eq!(dict.replace_all("абанент"), "абанэнт");
        assert_eq!(dict.replace_all(" абвера "), " абвэра ");
        assert_eq!(dict.replace_all("абаненц  абверы "), "абанэнц  абвэры ");
    }

    #[test]
    fn builtin_templates_match_raw_results() {
        // The compile-time templates must be a faithful parse of the raw
        // strings that feed the JSON derivatives.
        for (raw_batches, tpl_batches) in [
            (crate::dict::WORD_LIST, crate::dict::WORD_LIST_TEMPLATES),
            (crate::dict::PHONETIC, crate::dict::PHONETIC_TEMPLATES),
        ] {
            assert_eq!(raw_batches.len(), tpl_batches.len());
            for (raw, tpl) in raw_batches.iter().zip(tpl_batches.iter()) {
                assert_eq!(raw.len(), tpl.len());
                for ((_, result), template) in raw.iter().zip(tpl.iter()) {
                    assert_eq!(
                        template.parts(),
                        Template::parse(result).parts(),
                        "{result:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn test_compile_time_offsets() {
        // Wrapper for pattern 0 is group 1; its $1 → group 2. Pattern 1
        // wrapper is 3 (g0=1), so its $1 → group 4.
        const RAW: &[&[(&str, &str)]] = &[
            &[
                ("абанен([тц])", "абанэн$1"),
                (" абвер(а[мў]? |[ыу] | )", " абвэр$1"),
            ],
            &[("z", "z")],
        ];
        const TPL: &[&[Template]] = &[
            &[replacement!("абанэн$1"), replacement!(" абвэр$1")],
            &[replacement!("z")],
        ];
        let dict = CompiledDict::new_batched_preparsed(RAW, TPL);
        assert_eq!(dict.replace_all("абанент абвера "), "абанэнт абвэра ");
    }
}
