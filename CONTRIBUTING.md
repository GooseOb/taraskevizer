# Contributing

Thanks for helping. This project is a Rust core with several surfaces over
it, so the first question is usually *which layer* a change belongs to.

## Prerequisites

- Rust (the workspace declares `rust-version = "1.73"`; CI uses stable) and
  Cargo
- [Bun](https://bun.sh) for the TypeScript package and docs
- `wasm-pack` and the `wasm32-unknown-unknown` target for the JS build:

  ```sh
  rustup target add wasm32-unknown-unknown
  cargo install wasm-pack
  ```

## Setup

```sh
bun install          # installs JS deps and the git hooks (Husky)
```

## Common commands

| Command | What it does |
| --- | --- |
| `bun run build` | Build WASM, type-check, compile `dist/`, bundle the browser build |
| `bun run test` | `cargo test --locked --workspace` |
| `bun run test:wasm` | WASM binding tests (`wasm-pack test --node`) |
| `bun run lint` | `cargo clippy --all-targets --all-features --locked` |
| `bun run format` | Biome for TS/JSON + `cargo fmt` |
| `bun run json` | Regenerate the release JSON dictionaries into `json/` |
| `bun run docs:dev` | Preview the documentation site |
| `bun run docs:build` | Build the documentation site |

For a single crate or test:

```sh
cargo test -p taraskevizer                    # core only
cargo test -p tarask                         # CLI only
cargo test -p taraskevizer --test integration
```

## Where things live

- `taraskevizer-rs/crates/core` — the conversion itself (see
  [Architecture](docs/guides/architecture.md)).
- `taraskevizer-rs/crates/cli` — the `tarask` command.
- `taraskevizer-rs/crates/wasm` — `wasm-bindgen` exports.
- `src/` — the TypeScript API (`index.ts`, `config.ts`, `bundle.ts`, …).
- `docs/` — the documentation source; `website/` renders it.
- `json/` — release dictionaries: generated `wordlist.json`/`phonetic.json`
  (git-ignored) plus tracked `alphabets.json`, `g.json`, `softeners.json`,
  `noSoften.json`.

## Changing a conversion

Most spelling changes are data, not code:

1. Edit `taraskevizer-rs/crates/core/src/dict/flat_wordlist.rs` (the source
   of truth).
2. Regenerate the batched form:

   ```sh
   cd taraskevizer-rs
   cargo run --release --example resplit
   ```

3. Run the tests. Add a regression case to
   `crates/core/tests/integration.rs` for anything user-visible.
4. If the release dictionaries should change too, run `bun run json` from the
   repository root (the output is git-ignored; it is attached to releases).

Do not edit `dict/wordlist.rs` by hand — it is generated and says so at the
top.

## Benchmarks

```sh
cd taraskevizer-rs
cargo run --release --example bench
```

The measured baseline and methodology are in
[Benchmarks](docs/guides/benchmarks.md). Include before/after numbers in a
pull request that touches a hot path.

## Documentation

The Markdown in `docs/` is the source; `website/` symlinks it into Starlight,
so a new file under `docs/guides/` appears in the sidebar automatically
(order it with `sidebar.order` in the frontmatter). Preview with
`bun run docs:dev`. Keep code paths and commands in docs tested against the
repository, not remembered.

## Pull requests

- Keep the change focused, and say which behaviour it changes.
- Add a `CHANGELOG.md` entry under the unreleased section for user-facing
  changes; release notes are extracted from it.
- Make sure `bun run test` and `bun run lint` pass.
- By contributing you agree your work is licensed under the project's MIT
  license.
