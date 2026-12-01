use crate::{EngineAction, Reply, Target, VerbError};

use super::{act, context::VerbContext, target_spec::TargetSpec, window};

pub fn execute(
    ctx: &mut VerbContext<'_>,
    key: String,
    target: Option<&TargetSpec>,
) -> Result<Reply, VerbError> {
    let action = EngineAction::Press {
        key,
        in_target: target.is_some(),
    };
    if let Some(target) = target {
        return act::execute(ctx, target, action);
    }
    let app = ctx.current_app()?;
    let id = window::select_window(ctx, &app, None)?;
    act::single(ctx, &app, &Target::Id { id }, &action)
}
