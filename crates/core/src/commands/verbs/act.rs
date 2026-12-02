use crate::{
    ActionOutcome, AppId, AppModel, Change, ChangeSet, ChangesSince, EngineAction, RefOwner,
    RefusalCode, Reply, Target, VerbError,
    view::render::action::{self, Picture},
};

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
    let outcome = perform(ctx, app, target, action)?;
    Ok(reply(ctx, app, action, vec![outcome], (before, false)))
}

pub(crate) fn perform(
    ctx: &mut VerbContext<'_>,
    app: &AppId,
    target: &Target,
    action: &EngineAction,
) -> Result<ActionOutcome, VerbError> {
    let result = ctx.engine.act(app, target, action, ctx.deadline);
    let error = match result {
        Ok(outcome) => return Ok(outcome),
        Err(error) => error,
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
    let mut converted =
        ctx.result_for_target(Err::<ActionOutcome, _>(error), Some(app), Some(target));
    if let (Some(number), Err(error)) = (hidden, &mut converted) {
        error
            .hint
            .get_or_insert_with(|| format!("deskref do scroll {number}"));
    }
    converted
}

pub(crate) fn before(ctx: &VerbContext<'_>, app: &AppId) -> Option<AppModel> {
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
    let mut changes = combine(&outcomes);
    let observation = ctx.engine.observe(app, None, cursor, ctx.deadline);
    let quit = observation
        .as_ref()
        .err()
        .is_some_and(|error| error.code == RefusalCode::AppNotFound)
        && outcomes.last().is_some_and(|outcome| {
            !matches!(outcome.delivery, crate::Delivery::NotDelivered { .. })
        });
    let after = observation.ok();
    if let Some(model) = before.as_ref() {
        ctx.session.remember_model(model);
    }
    if let Some(observation) = &after {
        ctx.session.remember_model(&observation.model);
    }
    let before = before.as_ref();
    let mut full = None;
    if let Some(observation) = &after {
        if cursor.is_none() {
            full = Some("first look: full view");
        } else if matches!(observation.changes, Some(ChangesSince::Gone)) {
            full = Some("page changed: full view");
        } else {
            if let Some(ChangesSince::Changes(since)) = &observation.changes {
                changes = since.clone();
            }
            let exact_before = before.filter(|model| model.version == changes.from);
            if closed_current(exact_before, &observation.model, &changes) {
                full = Some("page changed: full view");
            } else if changes.overflow {
                full = Some("too many changes: full view");
            } else if exact_before.is_none() && !changes.records.is_empty() {
                full = Some("page changed: full view");
            }
        }
    } else if !quit
        && outcomes
            .iter()
            .any(|outcome| !matches!(outcome.delivery, crate::Delivery::NotDelivered { .. }))
    {
        full = Some("page changed: view unavailable");
    }
    if quit {
        if ctx.session.current_app().as_ref() == Some(app) {
            ctx.session.clear_current_app();
        }
    } else if full != Some("page changed: view unavailable") {
        ctx.session.set_current_app(app);
        ctx.session.set_cursor(
            app,
            after
                .as_ref()
                .map_or(changes.to, |after| after.model.version),
        );
    }
    let before = before.filter(|model| model.version == changes.from);
    Reply::Action(Box::new(action::render(
        ctx.session,
        app,
        outcomes,
        action,
        Picture {
            before,
            after: after.as_ref().map(|after| &after.model),
            changes: &changes,
            full,
            quit,
            implicit_type,
        },
    )))
}

fn combine(outcomes: &[ActionOutcome]) -> ChangeSet {
    let mut changes = outcomes
        .first()
        .map(|outcome| outcome.changes.clone())
        .unwrap_or(ChangeSet {
            from: 0,
            to: 0,
            records: Vec::new(),
            churn: Vec::new(),
            overflow: false,
        });
    for outcome in outcomes.iter().skip(1) {
        changes.to = outcome.changes.to;
        changes.overflow |= outcome.changes.overflow;
        changes
            .records
            .extend(outcome.changes.records.iter().cloned());
        for &id in &outcome.changes.churn {
            if !changes.churn.contains(&id) {
                changes.churn.push(id);
            }
        }
    }
    changes
}

fn closed_current(before: Option<&AppModel>, after: &AppModel, changes: &ChangeSet) -> bool {
    let Some((_, window)) = before.and_then(action::current_window) else {
        return false;
    };
    action::current_window(after).is_some()
        && changes
            .records
            .iter()
            .any(|record| matches!(record, Change::WindowClosed { id } if *id == window.id))
}

#[cfg(test)]
#[path = "act_tests.rs"]
mod tests;
