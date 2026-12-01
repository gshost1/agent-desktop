use crate::{ActionOutcome, ActionReply, AppId, EngineAction, Reply, ReplyRefs, Target, VerbError};

use super::{
    context::VerbContext,
    target::{resolve, validate_ref},
    target_spec::TargetSpec,
};

pub(crate) fn execute(
    ctx: &mut VerbContext<'_>,
    spec: &TargetSpec,
    action: EngineAction,
) -> Result<Reply, VerbError> {
    validate_ref(ctx, Some(spec))?;
    let app = ctx.current_app()?;
    let target = resolve(ctx, &app, spec)?;
    single(ctx, &app, &target, &action)
}

pub(crate) fn single(
    ctx: &mut VerbContext<'_>,
    app: &AppId,
    target: &Target,
    action: &EngineAction,
) -> Result<Reply, VerbError> {
    let outcome = perform(ctx, app, target, action)?;
    let mut reply = ActionReply {
        outcomes: Vec::new(),
        refs: ReplyRefs::default(),
    };
    record(ctx, app, &mut reply, outcome);
    Ok(Reply::Action(reply))
}

pub(crate) fn perform(
    ctx: &mut VerbContext<'_>,
    app: &AppId,
    target: &Target,
    action: &EngineAction,
) -> Result<ActionOutcome, VerbError> {
    let result = ctx.engine.act(app, target, action, ctx.deadline);
    ctx.result(result, Some(app))
}

pub(crate) fn record(
    ctx: &mut VerbContext<'_>,
    app: &AppId,
    reply: &mut ActionReply,
    outcome: ActionOutcome,
) {
    ctx.session.set_current_app(app);
    ctx.session.set_cursor(app, outcome.changes.to);
    if let Some(number) = ctx.session.existing(&crate::RefOwner {
        app: app.clone(),
        id: outcome.target,
    }) {
        reply.refs.0.insert(outcome.target, number);
    }
    reply.refs.changes(ctx.session, app, &outcome.changes);
    reply.outcomes.push(outcome);
}
