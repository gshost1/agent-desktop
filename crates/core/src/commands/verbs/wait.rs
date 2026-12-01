use serde_json::json;

use crate::{EngineLocator, Reply, Target, VerbError, WaitCondition};

use super::{context::VerbContext, target, wait_spec::WaitSpec};

pub fn execute(ctx: &mut VerbContext<'_>, spec: WaitSpec) -> Result<Reply, VerbError> {
    if let WaitSpec::State { target, .. } = &spec {
        target::validate_ref(ctx, Some(target))?;
    }
    let app = ctx.current_app()?;
    let condition = match spec {
        WaitSpec::Text(text) => WaitCondition::Text { text },
        WaitSpec::Gone(text) => WaitCondition::Gone {
            target: Target::Locate {
                locator: EngineLocator::Match {
                    name: None,
                    role: None,
                    text: Some(text),
                    within: None,
                    nth: None,
                    after: None,
                },
            },
        },
        WaitSpec::Window(title) => WaitCondition::Window {
            title: Some(title),
            kind: None,
        },
        WaitSpec::State { target, state } => WaitCondition::State {
            target: target::resolve(ctx, &app, &target)?,
            state,
        },
    };
    let result = ctx.engine.wait(&app, &condition, ctx.deadline);
    let outcome = ctx.result(result, Some(&app))?;
    if !outcome.met {
        let mut error = VerbError::new("wait_timeout", "condition was not met before the deadline");
        error.details = Some(json!(outcome));
        return Err(error);
    }
    Ok(Reply::Wait(outcome))
}
