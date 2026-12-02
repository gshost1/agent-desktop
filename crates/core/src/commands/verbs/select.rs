use crate::{EngineAction, Reply, VerbError};

use super::{act, context::VerbContext, kind_check, target_spec::TargetSpec};

pub fn execute(
    ctx: &mut VerbContext<'_>,
    target: &TargetSpec,
    option: String,
) -> Result<Reply, VerbError> {
    let (app, target, _) =
        kind_check::resolve_control(ctx, target, kind_check::ControlKind::Select)?;
    act::single(ctx, &app, &target, &EngineAction::Select { option })
}
