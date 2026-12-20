use crate::{
    pipeline::{PipelineContext, WORD_LIST},
    text::{end_z_soften_and_nia_biaz, soften},
};

pub fn step_taraskevize(ctx: &mut PipelineContext) {
    let t = &mut ctx.text;
    let dict = WORD_LIST.replace_all_cow(t);
    *t = soften(dict.as_ref());
    *t = end_z_soften_and_nia_biaz(t);
}
