use std::borrow::Cow;

use crate::{
    pipeline::PipelineContext,
    text::{
        normalize_apostrophes, replace_g_apostrophe, replace_literal_cow, replace_literal_cow_with,
        space_out_punct_sym_digits, unspace_punct_sym_digits,
    },
};

/// Normalize apostrophes on the *raw* input, before special-syntax resolution
/// stashes uppercase runs / tag contents behind placeholders. Both checks
/// need the real neighbouring chars: `replace_g_apostrophe` looks at the
/// lowercase `г` before `'`, and `normalize_apostrophes` needs a Cyrillic
/// letter on both sides.
pub fn step_prepare_raw(ctx: &mut PipelineContext) {
    let t = &mut ctx.text;
    *t = replace_g_apostrophe(t);
    *t = normalize_apostrophes(t);
}

pub fn step_prepare(ctx: &mut PipelineContext) {
    let t = &mut ctx.text;
    let bracket = &ctx.cfg.left_angle_bracket;
    // One memmem scan with a lazy replacement: the closure only runs on a
    // match, so tag-free text pays neither a `format!` nor an output copy.
    if let Cow::Owned(s) = replace_literal_cow_with(t, bracket, |out| {
        out.push(' ');
        out.push_str(bracket);
        out.push(' ');
    }) {
        *t = s;
    }
    *t = space_out_punct_sym_digits(t);
}

pub fn step_unspace(ctx: &mut PipelineContext) {
    let t = &mut ctx.text;
    *t = unspace_punct_sym_digits(t);
    // Mirror of `step_prepare`: the outer guard avoids building `spaced` for
    // tag-free text; the inner replace borrows when nothing matched.
    let bracket = &ctx.cfg.left_angle_bracket;
    if t.contains(bracket) {
        let spaced = format!(" {bracket} ");
        if let Cow::Owned(s) = replace_literal_cow(t, &spaced, bracket) {
            *t = s;
        }
    }
}
