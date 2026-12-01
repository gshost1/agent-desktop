use crate::{EngineAction, Reply, VerbError};

use super::{act, context::VerbContext, target, target_spec::TargetSpec};

pub fn execute(
    ctx: &mut VerbContext<'_>,
    from: &TargetSpec,
    to: &TargetSpec,
) -> Result<Reply, VerbError> {
    target::validate_ref(ctx, Some(from))?;
    target::validate_ref(ctx, Some(to))?;
    let app = ctx.current_app()?;
    let from = target::resolve(ctx, &app, from)?;
    let to = target::resolve(ctx, &app, to)?;
    act::single(ctx, &app, &from, &EngineAction::Drag { to })
}
