use crate::{
    ActionOutcome, AppId, AppModel, ChangeSet, ChangesSince, EngineAction, Observation, RefOwner,
    RefusalCode, Reply, Target, VerbError,
    view::render::action::{self, Picture},
};

use super::{
    action_error,
    context::VerbContext,
    target::{resolve, validate_ref},
    target_spec::TargetSpec,
};

pub(crate) fn execute(
    ctx: &mut VerbContext<'_>,
    spec: &TargetSpec,
    action: EngineAction,
) -> Result<Reply, VerbError> {
    if matches!(spec, TargetSpec::Menu(_)) && !matches!(action, EngineAction::Click { .. }) {
        let verb = match action {
            EngineAction::Fill { .. } => "fill",
            EngineAction::Type { .. } => "type",
            EngineAction::Select { .. } => "select",
            EngineAction::SetChecked { checked: true }
            | EngineAction::Expand { expanded: true } => "check",
            EngineAction::SetChecked { .. } | EngineAction::Expand { .. } => "uncheck",
            EngineAction::Press { .. } => "press",
            EngineAction::Scroll { .. } => "scroll",
            EngineAction::Focus => "focus",
            EngineAction::Hover => "hover",
            EngineAction::Drag { .. } => "drag",
            EngineAction::SelectText { .. } => "select text",
            EngineAction::Click { .. } => "click",
        };
        return Err(VerbError::new(
            "target_kind",
            format!("{verb} takes a control, not a menu path"),
        ));
    }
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
    let before = before(ctx, app);
    let outcome = perform_with_before(ctx, app, target, action, before.as_ref())?;
    Ok(reply(ctx, app, action, vec![outcome], (before, false)))
}

pub(crate) fn perform_with_before(
    ctx: &mut VerbContext<'_>,
    app: &AppId,
    target: &Target,
    action: &EngineAction,
    before: Option<&AppModel>,
) -> Result<ActionOutcome, VerbError> {
    let result = ctx.engine.act(app, target, action, ctx.deadline);
    let error = match result {
        Ok(outcome) => return Ok(outcome),
        Err(error) => action_error::refusal_context(error, target, action),
    };
    let hidden = (error.code == RefusalCode::ElementHidden)
        .then(|| match target {
            Target::Id { id } => ctx.session.existing(&RefOwner {
                app: app.clone(),
                id: *id,
            }),
            _ => None,
        })
        .flatten();
    let mut converted = ctx.result_for_target_and_model(
        Err::<ActionOutcome, _>(error),
        Some(app),
        Some(target),
        before,
    );
    if let (Some(number), Err(error)) = (hidden, &mut converted) {
        error
            .hint
            .get_or_insert_with(|| format!("deskref do scroll {number}"));
    }
    converted
}

pub(crate) fn before(ctx: &VerbContext<'_>, app: &AppId) -> Option<AppModel> {
    let cached = ctx
        .session
        .cursor(app)
        .and_then(|version| ctx.session.model(app, version));
    if cached.is_some() {
        return cached;
    }
    ctx.engine.model(app, None, ctx.deadline).ok()
}

pub(crate) fn reply(
    ctx: &mut VerbContext<'_>,
    app: &AppId,
    action: &EngineAction,
    outcomes: Vec<ActionOutcome>,
    (before, implicit_type): (Option<AppModel>, bool),
) -> Reply {
    let cursor = ctx.session.cursor(app);
    let before = before.or_else(|| cursor.and_then(|version| ctx.session.model(app, version)));
    let observation = match carried_observation(ctx.session, app, &outcomes, before.as_ref()) {
        Some(observation) => Ok(observation),
        None => ctx.engine.observe(app, None, cursor, ctx.deadline),
    };
    if observation.is_ok() {
        ctx.session.set_current_app(app);
    }
    let changes = fallback_changes(
        &outcomes,
        before.as_ref(),
        observation.as_ref().ok().map(|seen| &seen.model),
    );
    let mut rendered = action::render(
        ctx.session,
        app,
        outcomes,
        action,
        Picture {
            before: before.as_ref(),
            observation,
            fallback_changes: changes.as_ref(),
            implicit_type,
        },
    );
    for outcome in &mut rendered.outcomes {
        outcome.model = None;
    }
    Reply::Action(Box::new(rendered))
}

fn carried_observation(
    session: &dyn crate::SessionState,
    app: &AppId,
    outcomes: &[ActionOutcome],
    before: Option<&AppModel>,
) -> Option<Observation> {
    let outcome = outcomes.last()?;
    let model = outcome
        .model
        .as_ref()
        .filter(|model| model.version == outcome.changes.to)?;
    let Some(cursor) = session.cursor(app) else {
        return Some(Observation {
            model: model.clone(),
            changes: None,
        });
    };
    if outcomes.len() == 1 && cursor == outcome.changes.from {
        return Some(Observation {
            model: model.clone(),
            changes: Some(ChangesSince::Changes(outcome.changes.clone())),
        });
    }
    let first = outcomes.first()?.changes.from;
    let start = session.model(app, cursor).or_else(|| {
        before
            .filter(|model| model.version == cursor && cursor == first)
            .cloned()
    })?;
    let mut churn = Vec::new();
    for outcome in outcomes {
        for &id in &outcome.changes.churn {
            if !churn.contains(&id) {
                churn.push(id);
            }
        }
    }
    let (records, capped) =
        crate::engine::model::cap_records(crate::engine::model::diff(&start, model));
    let changes = ChangeSet {
        from: cursor,
        to: model.version,
        records,
        churn,
        overflow: capped || outcomes.iter().any(|outcome| outcome.changes.overflow),
    };
    Some(Observation {
        model: model.clone(),
        changes: Some(ChangesSince::Changes(changes)),
    })
}

fn fallback_changes(
    outcomes: &[ActionOutcome],
    before: Option<&AppModel>,
    after: Option<&AppModel>,
) -> Option<ChangeSet> {
    if outcomes.len() == 1 {
        return outcomes.first().map(|outcome| outcome.changes.clone());
    }
    if outcomes.is_empty() {
        return None;
    }
    let (before, after) = before.zip(after)?;
    let mut churn = Vec::new();
    for outcome in outcomes {
        for &id in &outcome.changes.churn {
            if !churn.contains(&id) {
                churn.push(id);
            }
        }
    }
    let (records, capped) =
        crate::engine::model::cap_records(crate::engine::model::diff(before, after));
    Some(ChangeSet {
        from: before.version,
        to: after.version,
        records,
        churn,
        overflow: capped || outcomes.iter().any(|outcome| outcome.changes.overflow),
    })
}

#[cfg(test)]
#[path = "act_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "act_invariant_tests.rs"]
mod invariant_tests;

#[cfg(test)]
#[path = "act_read_count_tests.rs"]
mod read_count_tests;
