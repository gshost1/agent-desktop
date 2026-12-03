use crate::{EngineAction, Reply, RoleWord, VerbError};

use super::{act, context::VerbContext, kind_check, target_spec::TargetSpec};

pub fn execute(ctx: &mut VerbContext<'_>, spec: &TargetSpec) -> Result<Reply, VerbError> {
    checked(ctx, spec, true)
}

pub(crate) fn checked(
    ctx: &mut VerbContext<'_>,
    spec: &TargetSpec,
    checked: bool,
) -> Result<Reply, VerbError> {
    let (app, target, role) =
        kind_check::resolve_control(ctx, spec, kind_check::ControlKind::Check { checked })?;
    let action = if matches!(role, RoleWord::Disclosure | RoleWord::Row) {
        EngineAction::Expand { expanded: checked }
    } else {
        EngineAction::SetChecked { checked }
    };
    act::single(ctx, &app, &target, &action)
}
