use crate::{
    pipeline::{word_list, PipelineContext},
    text::{end_z_soften_and_nia_biaz, soften},
};

pub fn step_taraskevize(ctx: &mut PipelineContext) {
    let t = &mut ctx.text;
    let dict = word_list().replace_all_cow(t);
    *t = soften(dict.as_ref());
    *t = end_z_soften_and_nia_biaz(t);
}
