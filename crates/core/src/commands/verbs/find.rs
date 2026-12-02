use crate::{Reply, RoleWord, VerbError, view::render::find};

use super::{context::VerbContext, target::role_name};

#[cfg(test)]
#[path = "find_tests.rs"]
mod tests;

pub fn execute(
    ctx: &mut VerbContext<'_>,
    text: &str,
    role: Option<RoleWord>,
) -> Result<Reply, VerbError> {
    let app = ctx.current_app()?;
    let role = role.and_then(role_name);
    let result = ctx.engine.search(&app, text, role.as_deref(), ctx.deadline);
    let out = ctx.result(result, Some(&app))?;
    let model = ctx.engine.model(&app, None, ctx.deadline).ok();
    let (output, refs) = find::render(text, &app, &out, model.as_ref(), ctx.session);
    Ok(Reply::Find(out.hits, output, refs, out.truncated))
}
