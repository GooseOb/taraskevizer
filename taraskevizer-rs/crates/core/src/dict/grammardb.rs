//! Word sets derived from [GrammarDB](https://github.com/Belarus/GrammarDB)
//! v1.11.0 (RELEASE-202611), distributed under CC BY-SA 4.0.
//!
//! This is a *derived* data set: the source's stressed word forms were
//! lowercased, de-stressed, deduplicated, sorted and front-coded. See
//! `THIRD_PARTY_NOTICES.md` for attribution, changes and licence text.
//!
//! The files are front-coded (each line stores the number of characters
//! shared with the previous word plus the remaining suffix), so the binary
//! carries ~1.2 MB instead of the 31 MB source list. They are decoded once
//! into a contiguous blob plus a `u32` offset table; lookups are exact binary
//! searches (the rare word-boundary/uppercase paths allocate a small temporary
//! buffer) and need no third-party crate.

use std::sync::OnceLock;

const FIRST_STRESSED_SRC: &str = include_str!("data/first_stressed.txt");
const IWORDS_SRC: &str = include_str!("data/iwords.txt");

/// Sorted words stored in one blob, with `offsets[word]..offsets[word + 1]`
/// delimiting each word. `offsets` has `words + 1` entries.
struct WordSet {
    blob: String,
    offsets: Vec<u32>,
    max_word_bytes: usize,
    max_word_chars: usize,
}

impl WordSet {
    fn new(src: &str) -> Self {
        let mut blob = String::with_capacity(src.len());
        let mut tmp = String::new(); // reusable word buffer (no per-word allocation)
        let mut offsets = vec![0u32]; // leading start of the first word
        for line in src.lines() {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (shared, suffix) = line.split_once('\t').expect("invalid front-coded line");
            let shared: usize = shared.parse().expect("invalid shared count");
            // `blob` ends with the previous full word. Append this word in
            // full: its shared character prefix (copied from the previous
            // word) followed by the stored suffix. Words overlap logically
            // but are stored contiguously so offsets can be binary-searched.
            let last = offsets.len() - 1;
            let prev_start = if last == 0 {
                0
            } else {
                offsets[last - 1] as usize
            };
            let prev = &blob[prev_start..];
            let shared_bytes = prev
                .char_indices()
                .nth(shared)
                .map_or(prev.len(), |(i, _)| i);
            tmp.clear();
            tmp.push_str(&blob[prev_start..prev_start + shared_bytes]);
            tmp.push_str(suffix);
            blob.push_str(&tmp);
            offsets.push(u32::try_from(blob.len()).expect("data blob exceeds u32"));
        }
        let mut max_word_bytes = 0usize;
        let mut max_word_chars = 0usize;
        for w in offsets.windows(2) {
            let word = &blob[w[0] as usize..w[1] as usize];
            max_word_bytes = max_word_bytes.max(word.len());
            max_word_chars = max_word_chars.max(word.chars().count());
        }
        Self {
            blob,
            offsets,
            max_word_bytes,
            max_word_chars,
        }
    }

    #[inline]
    fn len(&self) -> usize {
        self.offsets.len() - 1
    }

    #[inline]
    fn word(&self, i: usize) -> &str {
        &self.blob[self.offsets[i] as usize..self.offsets[i + 1] as usize]
    }

    fn position(&self, word: &str) -> Result<usize, usize> {
        let mut lo = 0usize;
        let mut hi = self.len();
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            if self.word(mid) < word {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        if lo < self.len() && self.word(lo) == word {
            Ok(lo)
        } else {
            Err(lo)
        }
    }

    fn contains(&self, word: &str) -> bool {
        self.position(word).is_ok()
    }

    /// Byte length of the longest dictionary word that is a prefix of `s`,
    /// or `None`. Only the first `max_word_bytes` of `s` are inspected.
    fn longest_prefix(&self, s: &str) -> Option<usize> {
        let mut limit = s.len().min(self.max_word_bytes);
        while !s.is_char_boundary(limit) {
            limit -= 1;
        }
        let s = &s[..limit];
        if self.contains(s) {
            return Some(s.len());
        }
        for (i, _) in s.char_indices().rev() {
            if i > 0 && self.contains(&s[..i]) {
                return Some(i);
            }
        }
        None
    }

    /// Lowercase the bounded prefix of `s` before probing the (lowercased)
    /// set — the ` і/І(?=iwords)` latinJi rule has a separate uppercase branch.
    fn longest_prefix_upper(&self, s: &str) -> Option<usize> {
        let lower: String = s
            .chars()
            .take(self.max_word_chars)
            .flat_map(char::to_lowercase)
            .collect();
        self.longest_word_prefix(&lower)
    }

    /// Like [`Self::longest_prefix`], but the match must end at a word
    /// boundary (next char is not a letter). Without it, short words like
    /// `і` or `м` would match inside every `і…`/`мама…` prefix.
    fn longest_word_prefix(&self, s: &str) -> Option<usize> {
        let mut limit = s.len().min(self.max_word_bytes);
        while !s.is_char_boundary(limit) {
            limit -= 1;
        }
        let s = &s[..limit];
        let mut candidates = Vec::new();
        if self.contains(s) {
            candidates.push(s.len());
        }
        for (i, _) in s.char_indices().rev() {
            if i > 0 && self.contains(&s[..i]) {
                candidates.push(i);
            }
        }
        for end in candidates {
            match s[end..].chars().next() {
                None => return Some(end),
                Some(c) if !c.is_alphabetic() => return Some(end),
                Some(_) => {}
            }
        }
        None
    }
}

static FIRST: OnceLock<WordSet> = OnceLock::new();
static IWORDS: OnceLock<WordSet> = OnceLock::new();

fn first() -> &'static WordSet {
    FIRST.get_or_init(|| WordSet::new(FIRST_STRESSED_SRC))
}

fn iwords() -> &'static WordSet {
    IWORDS.get_or_init(|| WordSet::new(IWORDS_SRC))
}

/// Whether `word` has stress on its first syllable in `GrammarDB`.
#[cfg(test)]
#[must_use]
pub(crate) fn is_first_stressed(word: &str) -> bool {
    first().contains(word)
}

/// Longest first-syllable-stressed word that prefixes `s` at a word
/// boundary (bytes). See [`WordSet::longest_word_prefix`].
#[must_use]
pub(crate) fn first_stressed_prefix(s: &str) -> Option<usize> {
    first().longest_word_prefix(s)
}

/// Longest i-word that prefixes `s` (bytes).
#[must_use]
pub(crate) fn iword_prefix(s: &str) -> Option<usize> {
    iwords().longest_word_prefix(s)
}

/// Longest uppercase i-word that prefixes `s` (bytes).
#[must_use]
pub(crate) fn iword_prefix_upper(s: &str) -> Option<usize> {
    iwords().longest_prefix_upper(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sets_are_sorted_and_unique() {
        for set in [first(), iwords()] {
            for i in 1..set.len() {
                assert!(set.word(i - 1) < set.word(i), "unsorted at {i}");
            }
        }
    }

    #[test]
    fn known_words() {
        assert!(is_first_stressed("веды"));
        assert!(is_first_stressed("буду"));
        assert!(is_first_stressed("мост"));
        assert!(is_first_stressed("стану"));
        assert!(!is_first_stressed("ідуць"));
        assert_eq!(first_stressed_prefix("веды і іншыя"), Some(8));
        assert!(iword_prefix("біс").is_some());
        assert!(iword_prefix("хны").is_some());
        assert!(iword_prefix("б").is_none());
        assert!(iword_prefix_upper("БІС").is_some());
    }
}
