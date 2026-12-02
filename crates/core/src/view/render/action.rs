use crate::{
    ActionOutcome, ActionReply, AppId, AppModel, Change, ChangeSet, EngineAction, Readback,
    ReplyRefs, SessionState, Settle,
};

use super::{
    delta::Delta,
    delta_model::DeltaModel,
    header,
    numbers::{Numbers, assign},
    options::Options,
    picture, receipt,
};

pub(crate) struct Picture<'a> {
    pub(crate) before: Option<&'a AppModel>,
    pub(crate) after: Option<&'a AppModel>,
    pub(crate) changes: &'a ChangeSet,
    pub(crate) full: Option<&'static str>,
    pub(crate) quit: bool,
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
    let before = DeltaModel(picture.before);
    let after = DeltaModel(picture.after);
    let mut delta = Delta {
        numbers: Numbers::new(session, app),
        before,
        after,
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
        delta.control(control, false)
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
    reply.effects = if picture.quit {
        "page changed: app quit\n".into()
    } else if let Some(reason) = picture.full {
        format!("{}{reason}\n", delta.outside_cap(picture.changes))
    } else {
        delta.render(picture.changes)
    };
    let identities = delta.identities;
    let mut ordered: Vec<_> = delta.numbers.refs.into_iter().collect();
    ordered.sort_unstable_by_key(|(_, number)| *number);
    let ids: Vec<_> = ordered.iter().map(|(id, _)| *id).collect();
    reply.refs = assign(session, app, &ids);
    for (id, identity) in identities {
        if let Some(number) = reply.refs.0.get(&id) {
            session.remember_ref_identity(*number, identity);
        }
    }
    if picture.full.is_some()
        && !picture.quit
        && let Some(model) = picture.after
    {
        let (text, ReplyRefs(refs)) = picture::render(model, session, &[], Options::default());
        reply.effects.push_str(&text);
        reply.refs.0.extend(refs);
        reply.view = Some(model.clone());
    }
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

pub(crate) fn settle_line(settle: Settle, timeout_ms: Option<u64>) -> &'static str {
    match settle {
        Settle::Quiet { .. } => "",
        Settle::Capped { ms: 5_000 } if timeout_ms.is_none_or(|timeout| timeout > 5_000) => {
            "settle: cap 5s, still changing\n"
        }
        Settle::Capped { .. } => "settle: deadline, still changing\n",
    }
}

pub(crate) fn current_window(model: &AppModel) -> Option<(usize, &crate::WindowModel)> {
    header::window(model, Options::default())
}

#[cfg(test)]
#[path = "action_tests.rs"]
mod tests;
