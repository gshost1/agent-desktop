use crate::{EngineAction, Reply, VerbError};

use super::{act, context::VerbContext, target_spec::TargetSpec};

pub fn execute(
    ctx: &mut VerbContext<'_>,
    target: &TargetSpec,
    option: String,
) -> Result<Reply, VerbError> {
    act::execute(ctx, target, EngineAction::Select { option })
}
