use crate::{
    pipeline::{phonetic, PipelineContext},
    text::{end_z_soften_and_nia_biaz, ia_words, soften},
};

pub fn step_phonetize(ctx: &mut PipelineContext) {
    let t = &mut ctx.text;
    // `ня`/`бяз` must see the original word: `soften` inserts `ь`, which
    // would stop the GrammarDB stress lookup from recognising e.g. `збегчы`.
    *t = ia_words(t);
    *t = soften(t);
    // Borrowed when the phonetic dict is a no-op (no per-batch clones).
    let dict = phonetic().replace_all_cow(t);
    *t = end_z_soften_and_nia_biaz(dict.as_ref());
}
