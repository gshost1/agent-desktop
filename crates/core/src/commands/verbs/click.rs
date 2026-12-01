use crate::{EngineAction, PointerButton, Reply, VerbError};

use super::{act, context::VerbContext, target_spec::TargetSpec};

pub fn execute(
    ctx: &mut VerbContext<'_>,
    target: &TargetSpec,
    double: bool,
    right: bool,
) -> Result<Reply, VerbError> {
    let action = EngineAction::Click {
        count: if double { 2 } else { 1 },
        button: if right {
            PointerButton::Right
        } else {
            PointerButton::Left
        },
    };
    act::execute(ctx, target, action)
}
