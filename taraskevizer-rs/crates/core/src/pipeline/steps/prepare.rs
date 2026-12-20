use crate::{
    pipeline::PipelineContext,
    text::{
        normalize_apostrophes, replace_g_apostrophe, space_out_punct_sym_digits,
        unspace_punct_sym_digits,
    },
};

/// Normalize apostrophes on the *raw* input, before special-syntax resolution
/// stashes uppercase runs / tag contents behind placeholders. Both checks
/// need the real neighbouring chars: `replace_g_apostrophe` looks at the
/// lowercase `г` before `'`, and `normalize_apostrophes` needs a Cyrillic
/// letter on both sides.
pub fn step_prepare_raw(ctx: &mut PipelineContext) {
    let t = &mut ctx.text;
    *t = replace_g_apostrophe(&t);
    *t = normalize_apostrophes(&t);
}

pub fn step_prepare(ctx: &mut PipelineContext) {
    let t = &mut ctx.text;
    // `str::replace` (and the `format!` below) allocate unconditionally; skip
    // when the bracket is absent. With the default `<` this still fires only
    // on real tags.
    if t.contains(ctx.cfg.left_angle_bracket.as_str()) {
        *t = t.replace(
            &ctx.cfg.left_angle_bracket,
            &format!(" {} ", ctx.cfg.left_angle_bracket),
        );
    }
    *t = space_out_punct_sym_digits(&t);
}

pub fn step_unspace(ctx: &mut PipelineContext) {
    let mut t = unspace_punct_sym_digits(&ctx.text);
    // Mirror of `step_prepare`: skip the full copy when absent. The cheap
    // `contains` pre-check avoids even the small `format!` for tag-free text.
    if t.contains(ctx.cfg.left_angle_bracket.as_str()) {
        let spaced = format!(" {} ", ctx.cfg.left_angle_bracket);
        if t.contains(spaced.as_str()) {
            t = t.replace(&spaced, ctx.cfg.left_angle_bracket.as_str());
        }
    }
    ctx.text = t;
}
