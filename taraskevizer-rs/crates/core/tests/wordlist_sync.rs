//! `wordlist.rs` is generated from `flat_wordlist.rs`; this test fails when
//! the two have drifted apart, so `cargo test` never silently tests an old
//! dictionary.
//!
//! Regenerate with:
//! ```sh
//! cargo run --release --example resplit
//! ```

use taraskevizer::dict::{flat_wordlist::WORD_LIST as FLAT, WORD_LIST as BATCHED};

#[test]
fn wordlist_is_in_sync_with_flat_source() {
    let flat: Vec<(&str, &str)> = FLAT.to_vec();
    let batched: Vec<(&str, &str)> = BATCHED
        .iter()
        .flat_map(|batch| batch.iter().copied())
        .collect();

    if let Some(i) = flat.iter().zip(&batched).position(|(a, b)| a != b) {
        panic!(
            "wordlist.rs is out of date with flat_wordlist.rs at entry {i}: \
             flat {:?} vs batched {:?}. Regenerate with \
             `cargo run --release --example resplit`.",
            flat[i], batched[i]
        );
    }
    assert_eq!(
        flat.len(),
        batched.len(),
        "wordlist.rs is out of date with flat_wordlist.rs: {} flat entries vs {} batched. \
         Regenerate with `cargo run --release --example resplit`.",
        flat.len(),
        batched.len()
    );
}
