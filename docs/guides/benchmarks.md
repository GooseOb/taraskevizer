---
title: Benchmarks
description: Measured throughput of the library and CLI, and how to reproduce it.
sidebar:
  order: 10
---

These are measured numbers, not targets. They are machine-specific: treat
them as a baseline for "did this change make things slower?" on the same
machine, not as a promise about another one.

## Setup

|          |                                                      |
| -------- | ---------------------------------------------------- |
| CPU      | Intel Core i5-1135G7, 4 cores / 8 threads @ 2.40 GHz |
| RAM      | 15 GiB                                               |
| OS       | Linux x86_64                                         |
| Compiler | rustc 1.97.1                                         |
| Profile  | `--release` (workspace profile enables LTO)          |
| Method   | best of 3 runs, wall clock                           |

The corpus is a slice of the October 2026 bewiki dump, the same files the
corpus examples use. They live in `test/texts/`, which is git-ignored, so a
fresh checkout does not have them; `bench` falls back to a 1 MiB embedded
sample when the default file is missing.

Sizes below are decimal megabytes of the XML file. "Words" are
whitespace-separated tokens, so they include markup.

## CLI end to end

`tarask -nc < dump.xml > /dev/null`, best of 3:

| Dump | Input   | Parallel | Single-thread (`-st`) | Speedup | Parallel MB/s | Single MB/s |
| ---- | ------- | -------- | --------------------- | ------- | ------------- | ----------- |
| 2M   | 2.1 MB  | 0.186 s  | 0.490 s               | 2.6×    | 11.3          | 4.3         |
| 10M  | 10.5 MB | 0.605 s  | 2.264 s               | 3.7×    | 17.3          | 4.6         |
| 30M  | 31.5 MB | 1.720 s  | 6.523 s               | 3.8×    | 18.3          | 4.8         |

The 2M file is dominated by process startup and fixed costs; the larger files
show the steady-state rate. On this 4-core/8-thread CPU, parallel processing
gives about 3.8× at steady state, not 8×.

A single clean 30M run reports its own split: 0.07 s to split 31.4M chars
into 1,964 chunks, then 1.69 s to process them in parallel (7.53 s
single-threaded). Splitting is a fraction of a percent of the total.

## Library pipelines

`cargo run --release --example bench -- <10M dump>`, best of 3, one thread:

| Case                         | Time   | MB/s  | Mwords/s | ns/word |
| ---------------------------- | ------ | ----- | -------- | ------- |
| `tarask`                     | 2.27 s | 4.61  | 0.306    | 3,270   |
| `tarask`, Latin alphabet     | 2.53 s | 4.15  | 0.275    | 3,634   |
| `alphabetic`, Latin alphabet | 0.46 s | 22.61 | 1.499    | 667     |
| `phonetic`                   | 0.70 s | 14.96 | 0.991    | 1,009   |

`tarask` is the expensive pipeline (word list + softening + `не`/`без`),
`alphabetic` is mostly transliteration, and `phonetic` sits between them.
The CLI's single-thread rate (4.6–4.8 MB/s) matches the library `tarask`
rate within noise.

Repeat sessions on the same machine varied by up to about 10% (`tarask`
ranged 4.4–4.9 MB/s across three runs), which is normal for a laptop CPU
without pinning or frequency control. Differences smaller than that are not
signal.

## Payload sizes

From a local build of the npm package:

| Artifact                                   | Size   |
| ------------------------------------------ | ------ |
| `dist/wasm/taraskevizer_wasm_bg.wasm`      | 1.3 MB |
| `dist/bundle.js` (minified, WASM embedded) | 1.8 MB |

These depend on the version and on the wasm optimization settings; rebuild
before quoting them.

## Reproducing

```sh
# library benchmark (falls back to an embedded sample without the dump)
cd taraskevizer-rs
cargo run --release --example bench

# CLI end to end
cargo build --release -p tarask
./target/release/tarask -nc < ../test/texts/bewiki-20261001-pages-articles-multistream_30M.xml > /dev/null
./target/release/tarask -nc -st < ../test/texts/bewiki-20261001-pages-articles-multistream_30M.xml > /dev/null
```

Compare only runs from the same machine and the same corpus. If you change
the converter, re-run the benchmark and put both numbers in the pull request.

## What is not measured

- **WASM throughput.** The numbers above are the native Rust library and CLI.
  Browser performance depends on the engine and on how many workers you run.
- **Peak memory.** The CLI is designed to stream in roughly the input size of
  memory, but this page has no measured RSS figure.
- **Accuracy.** Throughput says nothing about whether the output is right;
  see [Accuracy and limitations](/taraskevizer/guides/accuracy/).
