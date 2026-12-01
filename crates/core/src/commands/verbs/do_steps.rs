use crate::{Reply, StepReply, VerbError};

use super::{context::VerbContext, step::Step};

pub fn execute(ctx: &mut VerbContext<'_>, steps: Vec<Step>) -> Result<Reply, VerbError> {
    let mut replies = Vec::with_capacity(steps.len());
    for Step { line, app, verb } in steps {
        let command = verb.name();
        let mut step_ctx = VerbContext {
            engine: ctx.engine,
            session: ctx.session,
            deadline: ctx.deadline,
            app: app.as_deref().or(ctx.app),
        };
        let result = verb.execute(&mut step_ctx);
        let failed = result.is_err();
        replies.push(StepReply {
            line,
            command,
            result,
        });
        if failed {
            break;
        }
    }
    Ok(Reply::Steps(replies))
}
