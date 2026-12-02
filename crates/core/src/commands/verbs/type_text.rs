use crate::{EngineAction, Reply, Target, VerbError};
use std::time::Duration;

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
    let remaining = ctx.deadline.remaining();
    let focus_deadline = ctx
        .deadline
        .capped((remaining / 3).min(Duration::from_secs(3)));
    let result = ctx.engine.model(&app, None, &focus_deadline);
    let model = ctx.result(result, Some(&app))?;
    let id = model.focused.or_else(|| {
        model
            .windows
            .iter()
            .find(|window| window.on_screen)
            .or(model.windows.first())
            .map(|window| window.id)
    });
    let Some(id) = id else {
        return Err(VerbError::new("locate_not_found", "no focused control"));
    };
    let outcome = act::perform_with_before(ctx, &app, &Target::Id { id }, &action, Some(&model))?;
    Ok(act::reply(
        ctx,
        &app,
        &action,
        vec![outcome],
        (Some(model), true),
    ))
}

#[cfg(test)]
#[path = "type_text_tests.rs"]
mod tests;
