//! Test-only `fancy-regex` helpers (the crate is a dev-dependency).
//!
//! [`FancyDict`] replicates the pre-manual-rewiring production dictionary
//! semantics — sequential entries, literal `str::replace` (with `$&`
//! expansion) for patterns without metacharacters, `fancy_replace_all`
//! otherwise — so oracles keep verifying against the exact old behavior.

use fancy_regex::Regex as FancyRegex;

use crate::dict::{types::has_regex_meta, Template};

enum FancyEntry {
    Literal(String, String),
    Fancy(FancyRegex, String),
}

/// Test-only compiled dictionary with the original (fancy-backed) behavior.
pub(crate) struct FancyDict {
    entries: Vec<FancyEntry>,
}

impl FancyDict {
    pub(crate) fn new(entries: &[(&str, &str)]) -> Self {
        let mut compiled = Vec::with_capacity(entries.len());
        for (pattern, result) in entries {
            if !has_regex_meta(pattern) {
                // Plain string replacement (no regex metacharacters).
                let expanded = result.replace("$&", pattern);
                compiled.push(FancyEntry::Literal((*pattern).to_string(), expanded));
            } else if let Ok(re) = FancyRegex::new(pattern) {
                compiled.push(FancyEntry::Fancy(re, (*result).to_string()));
            } else {
                panic!("Failed to compile fancy pattern: {pattern:?} (result: {result:?})");
            }
        }
        Self { entries: compiled }
    }

    /// Apply all entries sequentially in the given order.
    pub(crate) fn replace_all(&self, text: &str) -> String {
        let mut result = text.to_string();
        for entry in &self.entries {
            match entry {
                FancyEntry::Literal(pattern, replacement) => {
                    if result.contains(pattern) {
                        result = result.replace(pattern, replacement);
                    }
                }
                FancyEntry::Fancy(re, result_tpl) => {
                    if re.is_match(&result).unwrap_or(false) {
                        result = fancy_replace_all(re, &result, result_tpl);
                    }
                }
            }
        }
        result
    }
}

/// Custom `replace_all` for the test oracle: `fancy_regex::Regex::replace_all()`
/// does not properly handle `$1`/`$2` backreferences, so use the shared
/// pre-parsed template expander instead.
pub(crate) fn fancy_replace_all(re: &FancyRegex, text: &str, replacement: &str) -> String {
    let tpl = Template::parse(replacement);
    let mut result = String::with_capacity(text.len());
    let mut last_end = 0;
    for cap in re.captures_iter(text) {
        let Ok(cap) = cap else { continue };
        let Some(m) = cap.get(0) else { continue };
        result.push_str(&text[last_end..m.start()]);
        tpl.expand_into(|i| cap.get(i).map(|m| m.as_str()), 0, &mut result);
        last_end = m.end();
    }
    result.push_str(&text[last_end..]);
    result
}
