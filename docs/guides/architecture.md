---
title: Architecture
description: How the converter is put together, from the Rust core to the JS API, the CLI and the JSON dictionaries.
sidebar:
  order: 8
---

This page is for people who want to change taraskevizer, not just call it. It
maps the repository, the pipeline and the data, and points at the code that
owns each part.

## One core, several surfaces

The Rust core in `taraskevizer-rs/crates/core` is the only implementation of
the conversion logic. Everything else is a surface over it:

```
                    ┌──────────────────────────┐
   npm package ───► │ taraskevizer (Rust core) │ ◄─── tarask CLI
   (WASM via JS)    └───────────┬──────────────┘      (crates/cli)
                                │
                                ▼
                    JSON dictionaries (json/)
```

| Surface       | Path                          | What it adds                                                |
| ------------- | ----------------------------- | ----------------------------------------------------------- |
| Rust library  | `taraskevizer-rs/crates/core` | `tarask`, `alphabetic`, `phonetic`, config, text utilities  |
| CLI           | `taraskevizer-rs/crates/cli`  | argument parsing, stdin streaming, parallel chunks          |
| WASM bindings | `taraskevizer-rs/crates/wasm` | `wasm-bindgen` exports, JS config parsing                   |
| npm package   | `src/`                        | typed wrapper, `TaraskConfig`, browser bundle, CLI launcher |
| Dictionaries  | `json/`                       | release dictionaries: generated exports plus tracked tables |

## Repository map

| Path                                        | Contents                                                                                                              |
| ------------------------------------------- | --------------------------------------------------------------------------------------------------------------------- |
| `src/`                                      | TypeScript package: `index.ts` (pipelines), `config.ts`, `node.ts`, `bundle.ts`, `cli.ts`, `html-tag-interactions.ts` |
| `taraskevizer-rs/crates/core/src/pipeline/` | pipeline order and one file per step                                                                                  |
| `taraskevizer-rs/crates/core/src/dict/`     | word lists, compiled matcher, JSON export, GrammarDB stress sets                                                      |
| `taraskevizer-rs/crates/core/src/text/`     | the text algorithms called by the steps                                                                               |
| `taraskevizer-rs/crates/core/examples/`     | corpus tools: `bench`, `resplit`, `bisect`, `gen_dict_json`                                                           |
| `taraskevizer-rs/crates/core/tests/`        | integration tests through the public API                                                                              |
| `taraskevizer-rs/crates/cli/tests/`         | CLI tests (flags, modes, stdin)                                                                                       |
| `docs/`                                     | this documentation; `website/` symlinks it into Starlight                                                             |
| `test/texts/`                               | git-ignored bewiki dump slices used by the corpus examples                                                            |

## The conversion pipeline

Every entry point builds a `PipelineContext` and runs an ordered list of
steps (`pipeline/mod.rs`). `tarask` and `phonetic` share almost the whole
list; only the middle step differs.

### Shared start

| Step                                     | What it does                                                             |
| ---------------------------------------- | ------------------------------------------------------------------------ |
| `step_trim`                              | Pins leading/trailing whitespace so conversion cannot eat it             |
| `step_resolve_special_syntax`            | Extracts `<…>`-protected spans and the fix/no-fix syntax                 |
| `step_prepare`                           | Normalizes apostrophes, spaces out punctuation/symbols/digits, pads `<`  |
| `collapse_whitespaces`                   | Turns the text into space-separated words, remembering the original runs |
| `step_store_splitted_abc_converted_orig` | Keeps the alphabet-converted original for case restore and diffing       |
| `step_to_lower_case`                     | Lowercases; case is restored later per word                              |

### Mode step

- `tarask`: `step_taraskevize` runs `ia_words`, then the word list, then
  `soften`.
- `phonetic`: `step_phonetize` runs `ia_words`, then `soften`, then the
  phonetic dictionary; `step_iotacize_ji` follows.
- `alphabetic`: skips this section entirely.

`ia_words` converts before a one-syllable non-preposition word directly;
longer words use explicit acute marks or the embedded GrammarDB stress set.

### Shared finish

| Step                             | What it does                                               |
| -------------------------------- | ---------------------------------------------------------- |
| `step_replace_i_by_j`            | Applies the `j` option (`і` → `й` after vowels)            |
| `step_convert_alphabet_lower`    | Transliterates to the target alphabet                      |
| `step_store_splitted_text`       | Indexes the converted words for the remaining steps        |
| `step_restore_case`              | Re-applies capitalization from the original                |
| `step_highlight_diff`            | Emits `tarF`/`tarL`/`tarH` or ANSI wrappers around changes |
| `step_escape_left_angle_bracket` | Escapes user `<` according to config                       |
| `step_join_splitted_text`        | Joins words back into one string                           |
| `restore_whitespaces`            | Puts the original whitespace runs back                     |
| `step_apply_g`                   | Keeps the optional `ґ` or normalizes it to `г`             |
| `step_apply_variations`          | Renders `(a                                                | b)` as all / first / main form |
| `step_unspace`                   | Reverses the punctuation spacing from `prepare`            |
| `step_apply_no_fix`              | Restores the protected spans                               |
| `step_finalize`                  | `&nbsp;`, newline replacement, trimming                    |
| `step_untrim`                    | Restores the pinned edge whitespace                        |

`run_alphabetic` uses a shorter list: trim, special syntax, prepare,
whitespace collapse, alphabet conversion, restore, unspace, no-fix, finalize,
untrim.

## The word-list engine

The dictionary is the part most people end up changing, so its data flow is
worth knowing:

1. **`dict/flat_wordlist.rs` is the source of truth.** It is one flat,
   ordered list of `(pattern, replacement)` pairs.
2. **`dict/wordlist.rs` is generated from it** by
   `cargo run --release --example resplit`. The example groups entries into
   batches of patterns that are fully independent of each other, and puts
   order-sensitive entries in a sequential tail. Do not edit this file by
   hand.
3. **`dict_batches!`** turns that into two plain static constants with no
   startup work: `&[&[(&str, &str)]]` (the raw pairs, unchanged for JSON
   export) and `&[&[Template]]` (the same replacements pre-parsed at
   **compile time** by `replacement!` into literal byte ranges and capture
   indices).
4. **`CompiledDict`** (`dict/types.rs`) compiles each batch into _one_
   combined regex `(?P<__b0__>p0)|(?P<__b1__>p1)|…`, so the engine walks the
   text once per batch instead of once per entry. Capture indices in the
   compile-time templates are offset by the wrapper group id while expanding;
   no replacement string is ever parsed or rewritten at runtime. Batches run
   in order; the last one keeps per-entry sequential semantics.
5. At runtime the batches are compiled once, lazily
   (`LazyLock` in `pipeline/mod.rs`). The JSON loaders, which take dynamic
   strings, use the same scanner via `Template::parse`; that is the only
   place runtime input is parsed, and it is outside the conversion loop.

`PHONETIC` uses the same mechanism for its small list.

### JSON export

`examples/gen_dict_json.rs` serializes the same constants:

```sh
DEST_DIR=json cargo run --example gen_dict_json   # bun run json
```

It writes `json/wordlist.json` and `json/phonetic.json`. Those two files are
generated and git-ignored. The other files in `json/` (`alphabets.json`,
`g.json`, `softeners.json`, `noSoften.json`) are tracked in git and are not
written by `gen_dict_json`.

## The text layer

`text/` holds the algorithms the steps call. The important ones:

| Concern                               | Modules                                                        |
| ------------------------------------- | -------------------------------------------------------------- |
| Alphabet conversion                   | `apply_abc.rs`, `convert_latin.rs`, `convert_arabic.rs`        |
| Assimilative softness                 | `soften.rs`                                                    |
| `не`/`без`/`безь` → `ня`/`бяз`/`бязь` | `nia_biaz.rs`, `dict/grammardb.rs`                             |
| Stress data (GrammarDB)               | `dict/data/first_stressed.txt`, `tools/gen_grammardb_data.py`  |
| `і`/`й` and iotacization              | `replace_i_by_j.rs`, `iotacize_ji.rs`                          |
| Apostrophes                           | `normalize_apostrophes.rs`, `replace_g_apostrophe.rs`          |
| `ґ`/`г`                               | `replace_g.rs`                                                 |
| Punctuation spacing                   | `space_out_punct_sym_digits.rs`, `unspace_punct_sym_digits.rs` |
| Diff highlighting                     | `highlight_diff.rs`                                            |
| Parallel chunking                     | `split_into_chunks.rs`                                         |

Most modules carry their own unit tests next to the code. `fancy_test.rs`
and `test_oracle.rs` are test-only helpers: they re-implement the old
`fancy-regex` behaviour so a rewrite can be checked against it.

## Configuration

`TaraskConfig` is a TypeScript class in `src/config.ts`; Rust only parses the
resulting shape (`crates/core/src/config.rs`, and `Reflect`-based parsing in
the WASM crate). Values are validated at the Rust boundary, not in JS.

Wrappers are function pointers, not callbacks: arbitrary JS functions cannot
cross into WASM, so only the predefined HTML and ANSI sets are available. See
[Configuration](/taraskevizer/guides/configuration/) for every option.

## Parallelism and memory (CLI)

For piped input the CLI:

1. reads stdin fully (zero-copy when it is valid UTF-8),
2. splits it with `split_into_chunks` into word-safe chunks of about 16k
   chars,
3. processes chunks with rayon in bounded groups (at most 256 chunks or
   8 MiB at a time), preserving output order,
4. streams results through a `BufWriter`.

The bound matters: it keeps peak memory at roughly the input size instead of
input × worker count, which is what lets a multi-GB dump run in constant extra
memory. `--single-thread` disables rayon. The WASM build is single-threaded;
the JS package exposes `splitIntoChunks` so callers can parallelize across
workers themselves.

## Testing and benchmarks

```sh
cargo test --locked --workspace        # bun run test
cargo run --release --example bench    # whole-pipeline throughput
```

The workspace has ~186 passing tests: core unit tests beside each module,
`tests/integration.rs` through the public API, CLI tests, and WASM tests
(`bun run test:wasm`). The benchmark example and the measured numbers are
described in [Benchmarks](/taraskevizer/guides/benchmarks/). For the quality
picture see [Accuracy and limitations](/taraskevizer/guides/accuracy/).

## Where to change what

| Goal                       | Edit                                                          |
| -------------------------- | ------------------------------------------------------------- |
| A word/spelling conversion | `dict/flat_wordlist.rs`, then `resplit`                       |
| Softening rules            | `text/soften.rs` (and the data it reads)                      |
| `не`/`ня` behaviour        | `text/nia_biaz.rs`                                            |
| GrammarDB stress data      | `dict/data/first_stressed.txt` (generated, see header)        |
| Alphabet tables            | `text/apply_abc.rs`, `convert_latin.rs`, `convert_arabic.rs`  |
| Pipeline order             | `pipeline/mod.rs`                                             |
| A config option            | `config.rs`, the WASM parser, and `src/config.ts`             |
| A CLI flag                 | `crates/cli/src/main.rs` and [CLI](/taraskevizer/guides/cli/) |
| The JS API                 | `src/index.ts`, `src/config.ts`                               |
| These docs                 | `docs/` (the website reads it through a symlink)              |
