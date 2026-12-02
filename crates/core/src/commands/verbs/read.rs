use crate::{Reply, VerbError};

use super::{context::VerbContext, model_target, target, target_spec::TargetSpec};

#[cfg(test)]
#[path = "read_tests.rs"]
mod tests;

pub fn execute(ctx: &mut VerbContext<'_>, spec: Option<&TargetSpec>) -> Result<Reply, VerbError> {
    target::validate_ref(ctx, spec)?;
    let app = ctx.current_app()?;
    let scope = if let Some(spec) = spec {
        let target = target::resolve(ctx, &app, spec)?;
        Some(model_target::node_id(ctx, &app, target)?)
    } else {
        None
    };
    let result = ctx.engine.read(&app, scope, ctx.deadline);
    ctx.result(result, Some(&app))
        .map(|out| Reply::Read(out.text, out.truncated))
}
