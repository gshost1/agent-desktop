use crate::{EngineAction, Reply, Target, VerbError};

use super::{act, context::VerbContext, target_spec::TargetSpec};

pub fn execute(
    ctx: &mut VerbContext<'_>,
    target: Option<&TargetSpec>,
    text: String,
) -> Result<Reply, VerbError> {
    let action = EngineAction::Type { text };
    if let Some(target) = target {
        return act::execute(ctx, target, action);
    }
    let app = ctx.current_app()?;
    let result = ctx.engine.model(&app, None, ctx.deadline);
    let model = ctx.result(result, Some(&app))?;
    let id = model
        .focused
        .ok_or_else(|| VerbError::new("locate_not_found", "no focused control"))?;
    let outcome = act::perform_with_before(ctx, &app, &Target::Id { id }, &action, Some(&model))?;
    Ok(act::reply(
        ctx,
        &app,
        &action,
        vec![outcome],
        (Some(model), true),
    ))
}
