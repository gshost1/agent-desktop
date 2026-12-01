use crate::{EngineAction, Reply, VerbError};

use super::{act, context::VerbContext, target_spec::TargetSpec};

pub fn execute(ctx: &mut VerbContext<'_>, target: &TargetSpec) -> Result<Reply, VerbError> {
    act::execute(ctx, target, EngineAction::Hover)
}
