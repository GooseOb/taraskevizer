---
title: Accuracy and limitations
description: What the converter guarantees today and where it is approximate.
sidebar:
  order: 9
---

taraskevizer's tests assert exact outputs on curated cases; they are not a
statistical accuracy measurement. This page describes what the converter is
verified to do and the known places where its output is approximate, so no
number is implied that was not measured.

## What is verified today

| Check                                               | Scope                                                                            |
| --------------------------------------------------- | -------------------------------------------------------------------------------- |
| `cargo test --locked --workspace`                   | ~186 tests: core unit tests, public-API integration tests, CLI tests, WASM tests |
| `bun run test:wasm`                                 | The WASM bindings against the same core                                          |
| [`bench`](/taraskevizer/guides/benchmarks/) example | Throughput on a corpus slice, not correctness                                    |

The integration tests in `taraskevizer-rs/crates/core/tests/integration.rs`
assert exact input → output pairs for the three pipelines, every alphabet,
the `j`/`g`/variation modes and the HTML/ANSI wrappers. Passing them means
the converter does what the author intended on those cases.

## Known limitations

### `не`/`без` → `ня`/`бяз` uses syllable count and GrammarDB stress data

A following word with one syllable gets the `ня`/`бяз` form directly,
without looking up its stress, unless it is a preposition. For longer words,
`ня` is written when the first syllable is stressed and `не` otherwise. The
converter gets that stress information from
[GrammarDB](https://github.com/Belarus/GrammarDB):
only word forms whose stress (U+0301 in the source) falls on the first vowel
are kept — lowercased, de-stressed and front-coded in
`dict/data/first_stressed.txt` — and `ia_words` in `text/nia_biaz.rs`
converts when the following word is in that set, e.g. `не веды` → `ня веды`,
`без ведаў` → `бязь ведаў`. It also accepts `безь` as input and converts it
to `бязь` under the same conditions.

For multi-syllable words, an explicit acute stress mark (U+0301) in the
following word takes precedence: after the first vowel it marks
first-syllable stress, even for a form absent from GrammarDB; after a later
vowel it overrides the unaccented GrammarDB lookup and the conversion is
skipped.

Coverage is limited to one-syllable words, the first-stressed set and
explicitly marked forms: a multi-syllable following word that is neither in
that set nor carries an acute after its first vowel keeps
`не`/`без`/`безь`, and some of those conversions may be wrong. Prepositions
(`да`, `за`, `на`, `у`, `праз`, …) are never preceded by `ня`/`бяз`, even
when they have one syllable or GrammarDB lists them with first-syllable
stress. There is no heuristic fallback beyond these rules.

### Loanword adaptation is exception-driven

Whether a word takes the loanword spelling (`плян`, `сыстэма`, `энергія`)
depends on its etymology, not its shape. That knowledge lives in the word
list plus the `softeners`/`noSoften` tables. A loanword that is not covered
keeps the native spelling, and a native word that looks like a loanword
needs an explicit exception.

### Conversion is one-way

Only Narkamaŭka → Taraškievica is implemented. There is no reverse pipeline,
and the `alphabetic` pipeline transliterates without undoing spelling
changes.

### The phonetic pipeline is experimental

`phonetic` applies assimilative palatalization, phoneticization and
iotacization. Its output is not covered by the stability guarantees of the
other pipelines and may change between releases.

### Variations are surfaced, not resolved

When the dictionary knows more than one valid spelling, the default output
contains the alternatives, e.g. `(Гродна|Горадня)`. `variations: "first"` or
`"no"` picks one, but that is a presentation choice, not extra confidence in
the pick. There is no per-word confidence or "unresolved" flag beyond this.

### Capitalized runs are protected by default

With `doEscapeCapitalized: true` (the default), capitalized runs such as
acronyms are left untouched so they are not accidentally taraskevized. That
is deliberate, and it means some all-caps text will not change. Set it to
`false` (`-nec` on the CLI) when the text has no acronyms to protect.

### `ґ`/`г` is a policy choice

The 2005 codification treats the letter `ґ` as optional, so both spellings
are correct. `g: true` (the default) keeps and uses `ґ`; `g: false` (`--h`
on the CLI) normalizes it to `г`. Neither setting is an accuracy bug.
