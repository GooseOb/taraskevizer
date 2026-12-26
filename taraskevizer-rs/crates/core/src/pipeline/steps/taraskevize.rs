use crate::{
    pipeline::{PipelineContext, WORD_LIST},
    text::{ia_words, soften},
};

pub fn step_taraskevize(ctx: &mut PipelineContext) {
    let t = &mut ctx.text;
    *t = ia_words(t);
    let text = WORD_LIST.replace_all_cow(t);
    *t = soften(text.as_ref());
}
