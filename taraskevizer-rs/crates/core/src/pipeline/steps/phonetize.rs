use crate::{
    pipeline::{phonetic, PipelineContext},
    text::{end_z_soften_and_nia_biaz, ia_words, soften},
};

pub fn step_phonetize(ctx: &mut PipelineContext) {
    let t = &mut ctx.text;
    *t = soften(t);
    *t = ia_words(t);
    // Borrowed when the phonetic dict is a no-op (no per-batch clones).
    let dict = phonetic().replace_all_cow(t);
    *t = end_z_soften_and_nia_biaz(dict.as_ref());
}
