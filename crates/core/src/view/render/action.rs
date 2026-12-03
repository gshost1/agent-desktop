use crate::{
    ActionOutcome, ActionReply, AppId, AppModel, Change, ChangeSet, EngineAction, EngineError,
    Observation, Readback, SessionState, Settle,
    view::render::pipeline::{ActionContext, ChangeContext, PipelineInput, TailMode},
};

use super::{delta::Delta, delta_model::DeltaModel, header, numbers::Numbers, pipeline, receipt};

pub(crate) struct Picture<'a> {
    pub(crate) before: Option<&'a AppModel>,
    pub(crate) observation: Result<Observation, EngineError>,
    pub(crate) fallback_changes: Option<&'a ChangeSet>,
    pub(crate) implicit_type: bool,
}

pub(crate) fn render(
    session: &mut dyn SessionState,
    app: &AppId,
    outcomes: Vec<ActionOutcome>,
    action: &EngineAction,
    picture: Picture<'_>,
) -> ActionReply {
    let mut reply = ActionReply {
        notes: header::render_notes(&session.notes()),
        ..ActionReply::default()
    };
    let Some(outcome) = outcomes.last() else {
        return reply;
    };
    let after = picture.observation.as_ref().ok().map(|seen| &seen.model);
    let before = DeltaModel(picture.before);
    let after_model = DeltaModel(after);
    let mut delta = Delta {
        numbers: Numbers::new(session, app),
        before,
        after: after_model,
        target: Some(outcome.target),
        identities: Vec::new(),
    };
    let implicit_type = picture.implicit_type;
    let show_target = !matches!(
        action,
        EngineAction::Press {
            in_target: false,
            ..
        }
    ) && !matches!(action, EngineAction::Scroll { to } if !matches!(to, crate::ScrollTo::Into { .. }));
    let control = show_target
        .then(|| receipt_control(outcome, &delta))
        .flatten();
    let token = if let Some(control) = &control {
        delta.control(control)
    } else if show_target
        && !implicit_type
        && let Some(number) = delta.numbers.existing(outcome.target)
    {
        delta.numbers.refs.insert(outcome.target, number);
        session.ref_identity(number).unwrap_or_default()
    } else {
        String::new()
    };
    reply.receipt = receipt::render(action, outcome, control.as_ref(), &token, implicit_type);
    let identities = delta.identities;
    let printed = delta.numbers.refs;
    reply.refs = pipeline::finish(session, app, printed, identities);
    let delivered = outcomes
        .iter()
        .any(|outcome| !matches!(outcome.delivery, crate::Delivery::NotDelivered { .. }));
    let tail = pipeline::render_tail(
        session,
        PipelineInput {
            app,
            mode: TailMode::Delta {
                empty_line: Some("no visible page change\n"),
                allow_first_look: true,
            },
            observation: picture.observation,
            changes: ChangeContext {
                live_before: picture.before,
                fallback_changes: picture.fallback_changes,
                authoritative_changes: None,
            },
            action: ActionContext {
                target: Some(outcome.target),
                delivered,
            },
            options: super::options::Options::default(),
            notes: &[],
        },
    );
    let _quit = tail.app_quit;
    reply.effects = tail.effects;
    reply.refs.0.extend(tail.refs.0);
    reply.view = tail.printed_model;
    reply.outcomes = outcomes;
    reply
}

fn receipt_control(outcome: &ActionOutcome, delta: &Delta<'_, '_>) -> Option<crate::Control> {
    let id = outcome.target;
    let mut control = delta
        .after
        .control(id)
        .or_else(|| {
            outcome
                .changes
                .records
                .iter()
                .find_map(|record| match record {
                    Change::Added {
                        item: crate::Item::Control(control),
                        ..
                    }
                    | Change::Replaced {
                        item: crate::Item::Control(control),
                        ..
                    } if control.id == id => Some(control),
                    _ => None,
                })
        })
        .or_else(|| delta.before.control(id))?
        .clone();
    if delta.after.control(id).is_none() {
        for record in &outcome.changes.records {
            match record {
                Change::Value {
                    id: changed, new, ..
                } if *changed == id => control.value.clone_from(new),
                Change::States {
                    id: changed,
                    added,
                    removed,
                } if *changed == id => {
                    control
                        .state
                        .states
                        .retain(|state| !removed.contains(state));
                    control.state.states.extend(added.iter().cloned());
                }
                _ => {}
            }
        }
    }
    if !control.state.states.iter().any(|state| state == "secure")
        && let Some(Readback::Value { value }) = &outcome.readback
    {
        control.value = Some(value.clone());
    }
    Some(control)
}

pub(crate) fn settle_line(settle: Settle) -> &'static str {
    match settle {
        Settle::Quiet { .. } => "",
        Settle::Capped { .. } => "settle: cap 5s, still changing\n",
        Settle::Deadline { .. } => "settle: deadline, still changing\n",
    }
}

pub(crate) fn current_window(model: &AppModel) -> Option<(usize, &crate::WindowModel)> {
    header::window(model, super::options::Options::default())
}

#[cfg(test)]
#[path = "action_tests.rs"]
mod tests;
