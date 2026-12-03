use crate::{EngineAction, Reply, VerbError};

use super::{act, context::VerbContext, target, target_spec::TargetSpec};

pub fn execute(ctx: &mut VerbContext<'_>, spec: &TargetSpec) -> Result<Reply, VerbError> {
    checked(ctx, spec, true)
}

pub(crate) fn checked(
    ctx: &mut VerbContext<'_>,
    spec: &TargetSpec,
    checked: bool,
) -> Result<Reply, VerbError> {
    target::validate_ref(ctx, Some(spec))?;
    let app = ctx.current_app()?;
    let resolved = target::resolve(ctx, &app, spec)?;
    let action = EngineAction::SetChecked { checked };
    act::single(ctx, &app, &resolved, &action)
}
