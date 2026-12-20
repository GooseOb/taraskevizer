use std::borrow::Cow;

use crate::{pipeline::PipelineContext, text::replace_literal_cow};

pub fn step_finalize(ctx: &mut PipelineContext) {
    let t = &mut ctx.text;
    if let Cow::Owned(s) = replace_literal_cow(t, "&nbsp;", " ") {
        *t = s;
    }
    if ctx.cfg.new_line != "\n" {
        if let Cow::Owned(s) = replace_literal_cow(t, "\n", &ctx.cfg.new_line) {
            *t = s;
        }
    }
    // Trim in place (no allocation): `drain`/`truncate` memmove instead of
    // cloning. This trims the `" {} "` padding added by `step_trim`.
    // (`tlen == 0` covers all-whitespace, where `end < start` would
    // underflow the naive `end - start`.)
    let tlen = t.trim().len();
    if tlen == 0 {
        t.clear();
        return;
    }
    let start = t.len() - t.trim_start().len();
    if start > 0 {
        t.drain(..start);
    }
    t.truncate(tlen);
}
