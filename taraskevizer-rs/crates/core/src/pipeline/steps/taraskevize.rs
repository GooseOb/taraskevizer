use crate::{
    pipeline::{word_list, PipelineContext},
    text::{end_z_soften_and_nia_biaz, soften},
};

pub fn step_taraskevize(ctx: &mut PipelineContext) {
    // Borrowed when the 100+ batch dict is a no-op (no per-batch clones).
    let dict = word_list().replace_all_cow(&ctx.text);
    let mut text = soften(dict.as_ref());
    text = end_z_soften_and_nia_biaz(&text);
    ctx.text = text;
}
