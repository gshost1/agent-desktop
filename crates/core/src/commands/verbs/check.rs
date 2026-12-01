use crate::{EngineAction, Reply, RoleWord, Target, VerbError};

use super::{act, context::VerbContext, model_target, target, target_spec::TargetSpec};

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
    let mut resolved = target::resolve(ctx, &app, spec)?;
    let role = match spec {
        TargetSpec::Name {
            role: Some(role), ..
        } => Some(*role),
        TargetSpec::Menu(_) => None,
        _ => {
            let result = ctx.engine.model(&app, None, ctx.deadline);
            let model = ctx.result(result, Some(&app))?;
            let id = model_target::model_node(ctx, &app, &model, resolved)?;
            resolved = Target::Id { id };
            model_target::control_at(&model, id).map(|control| control.role)
        }
    };
    let action = if matches!(role, Some(RoleWord::Disclosure | RoleWord::Row)) {
        EngineAction::Expand { expanded: checked }
    } else {
        EngineAction::SetChecked { checked }
    };
    act::single(ctx, &app, &resolved, &action)
}
