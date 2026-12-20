pub mod flat_wordlist;
pub(crate) mod grammardb;
pub mod json;
pub mod loader;
pub mod phonetic;
pub mod template;
pub mod types;
pub mod wordlist;

pub use template::{Part, Template};

/// Define a batched wordlist with zero runtime overhead.
///
/// ```ignore
/// crate::dict_batches! {
///     pub WORD_LIST, WORD_LIST_TEMPLATES:
///     batch [
///         (r"аахен", r"аахэн"),
///         (" абасід", " абасыд"),
///     ],
///     batch [
///         (r"абанен([тц])", r"абанэн$1"),
///     ],
///     sequential [
///         (r" ге([^ ])", r"ґе$1"),
///     ]
/// }
/// ```
///
/// Expands to two plain static constants:
///
/// * `$name: &[&[(&str, &str)]]` — the raw pattern/result pairs, used by
///   JSON generation and sync checks (unchanged format).
/// * `$templates: &[&[Template]]` — the same results parsed at **compile
///   time** into literal ranges + capture indices, used by the matcher.
///
/// Batches run in order, each in a single pass (one combined regex per
/// batch); `sequential` is the last batch and keeps per-entry ordered
/// semantics. Move an entry between `batch` and `sequential` blocks to
/// change its execution model; order within and across blocks is preserved.
#[macro_export]
macro_rules! dict_batches {
    (
        $vis:vis $name:ident, $templates:ident :
        $( batch [ $( ($p:expr, $r:expr) ),* $(,)? ] ),* $(,)?
        sequential [ $( ($sp:expr, $sr:expr) ),* $(,)? ]
        $(,)?
    ) => {
        $vis const $name: &[&[(&str, &str)]] = &[
            $( &[ $( ($p, $r)),* ], )*
            &[ $( ($sp, $sr)),* ],
        ];
        $vis const $templates: &[&[$crate::dict::template::Template]] = &[
            $( &[ $( $crate::replacement!($r) ),* ], )*
            &[ $( $crate::replacement!($sr) ),* ],
        ];
    };
}

pub use loader::*;
pub use phonetic::{PHONETIC, PHONETIC_TEMPLATES};
pub use types::*;
pub use wordlist::{WORD_LIST, WORD_LIST_TEMPLATES};
