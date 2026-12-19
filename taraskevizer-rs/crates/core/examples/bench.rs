//! Whole-pipeline throughput benchmark.
//!
//! ```sh
//! cargo run --release --example bench                 # the 10M test dump, 3 runs
//! cargo run --release --example bench -- FILE 5       # any UTF-8 file, 5 runs
//! ```
//!
//! One row per pipeline: the best wall time over N runs (best-of-N filters
//! scheduler noise), input MB/s and words/s. The corpus is read once and
//! reused; each run includes the output `String` allocation, so the numbers
//! describe the public API, not an allocation-free inner loop.
//!
//! The default corpus is a bewiki dump slice under `test/texts/`, which is
//! git-ignored: on a checkout without it, a small embedded sample is
//! repeated to 1 MiB instead, so the benchmark always runs.

use std::{env, fs, hint::black_box, process::ExitCode, time::Instant};

use taraskevizer::{
    alphabetic,
    config::{Alphabet, TaraskConfig},
    phonetic, tarask,
};

/// Narkamaŭka sample used when the dump is absent.
const SAMPLE: &str = "Беларусь — краіна ва Усходняй Еўропе. Сталіца дзяржавы знаходзіцца на беразе ракі Свіслач. Планета Зямля круціцца вакол сваёй восі, а Месяц абарачаецца вакол Зямлі. Мова і культура змяняюцца разам з часам, але памяць пра мінулае застаецца ў тэкстах. Навукоўцы даследуюць энергію, матэрыю і інфармацыю, каб лепш разумець свет. ";

/// The 10M Narkamaŭka dump used by the other corpus examples.
fn default_corpus_path() -> String {
    format!(
        "{}/../../../test/texts/bewiki-20261001-pages-articles-multistream_10M.xml",
        env!("CARGO_MANIFEST_DIR")
    )
}

/// Repeat [`SAMPLE`] until it reaches `min_bytes`.
fn embedded_corpus(min_bytes: usize) -> String {
    let mut text = String::with_capacity(min_bytes + SAMPLE.len());
    while text.len() < min_bytes {
        text.push_str(SAMPLE);
    }
    text
}

/// One benchmarked pipeline: a label and the conversion it runs.
type Case = (&'static str, Box<dyn Fn(&str) -> String>);

fn main() -> ExitCode {
    let mut args = env::args().skip(1);
    let explicit_path = args.next();
    let iters: usize = args
        .next()
        .and_then(|s| s.parse().ok())
        .filter(|&n| n > 0)
        .unwrap_or(3);

    let (path, text) = if let Some(path) = explicit_path {
        match fs::read_to_string(&path) {
            Ok(text) => (path, text),
            Err(err) => {
                eprintln!("cannot read {path}: {err}");
                return ExitCode::FAILURE;
            }
        }
    } else {
        let path = default_corpus_path();
        fs::read_to_string(&path).map_or_else(
            |_| {
                (
                    format!("<embedded sample, {} bytes>", 1 << 20),
                    embedded_corpus(1 << 20),
                )
            },
            |text| (path, text),
        )
    };
    let bytes = text.len();
    let words = text.split_whitespace().count();

    let cases: Vec<Case> = vec![
        (
            "tarask",
            Box::new({
                let cfg = TaraskConfig::default();
                move |text| tarask(text, &cfg)
            }),
        ),
        (
            "tarask (latin)",
            Box::new({
                let cfg = TaraskConfig {
                    abc: Alphabet::Latin,
                    ..TaraskConfig::default()
                };
                move |text| tarask(text, &cfg)
            }),
        ),
        (
            "alphabetic (latin)",
            Box::new({
                let cfg = TaraskConfig {
                    abc: Alphabet::Latin,
                    ..TaraskConfig::default()
                };
                move |text| alphabetic(text, &cfg)
            }),
        ),
        (
            "phonetic",
            Box::new({
                let cfg = TaraskConfig::default();
                move |text| phonetic(text, &cfg)
            }),
        ),
    ];

    println!("corpus: {path}");
    println!("{bytes} bytes, {words} words, best of {iters} runs\n");
    println!(
        "{:<18} {:>9} {:>9} {:>11} {:>9}",
        "case", "best", "MB/s", "Mwords/s", "ns/word"
    );

    for (name, convert) in &cases {
        let mut best = f64::INFINITY;
        for _ in 0..iters {
            let start = Instant::now();
            let out = convert(&text);
            let elapsed = start.elapsed().as_secs_f64();
            black_box(out.len());
            best = best.min(elapsed);
        }
        // Corpus sizes are far below 2^52, so the usize → f64 casts are exact.
        #[allow(clippy::cast_precision_loss)]
        let (mb, mwords, words_f) = (bytes as f64 / 1e6, words as f64 / 1e6, words as f64);
        let ns_per_word = if words == 0 {
            0.0
        } else {
            best * 1e9 / words_f
        };
        println!(
            "{name:<18} {:>8.2}s {:>9.2} {:>11.3} {:>9.0}",
            best,
            mb / best,
            mwords / best,
            ns_per_word
        );
    }

    ExitCode::SUCCESS
}
