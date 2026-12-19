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

### `не`/`без` → `ня`/`бяз` is a heuristic

`ня` is written before a word whose first syllable is stressed, and `не`
otherwise. The converter has no stress information; it decides with prefix
lists grouped by first letter in `text/nia_biaz.rs` (`NE_D0B1`, `NE_D0B2`,
…). Words outside those lists keep `не`/`без`, and some of those conversions
are wrong.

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

### Punctuation spacing is normalized

The pipeline spaces out punctuation, symbols and digits internally and joins
them back afterwards. The output is consistent, but it may not preserve the
exact spacing of the input.
