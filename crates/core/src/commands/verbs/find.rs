use crate::{Reply, RoleWord, VerbError};

use super::{context::VerbContext, target::role_name};

pub fn execute(
    ctx: &mut VerbContext<'_>,
    text: &str,
    role: Option<RoleWord>,
) -> Result<Reply, VerbError> {
    let app = ctx.current_app()?;
    let role = role.and_then(role_name);
    let result = ctx.engine.search(&app, text, role.as_deref(), ctx.deadline);
    ctx.result(result, Some(&app))
        .map(|out| Reply::Find(out.hits))
}
