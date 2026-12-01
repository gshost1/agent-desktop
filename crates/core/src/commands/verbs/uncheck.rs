use crate::{Reply, VerbError};

use super::{check, context::VerbContext, target_spec::TargetSpec};

pub fn execute(ctx: &mut VerbContext<'_>, target: &TargetSpec) -> Result<Reply, VerbError> {
    check::checked(ctx, target, false)
}
