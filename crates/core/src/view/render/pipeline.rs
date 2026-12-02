use std::collections::BTreeMap;

use crate::{
    AppId, AppModel, ChangeSet, ChangesSince, EngineError, NodeId, Observation, RefNumber,
    RefusalCode, ReplyRefs, SessionState,
};

use super::{
    action,
    delta::Delta,
    delta_model::DeltaModel,
    numbers::{Numbers, assign},
    options::Options,
    picture,
};

pub(crate) enum TailMode {
    Delta {
        empty_line: Option<&'static str>,
        allow_first_look: bool,
    },
    ForceFullView,
}

pub(crate) struct ChangeContext<'a> {
    pub live_before: Option<&'a AppModel>,
    pub fallback_changes: Option<&'a ChangeSet>,
    pub authoritative_changes: Option<&'a ChangeSet>,
}

pub(crate) struct ActionContext {
    pub target: Option<NodeId>,
    pub delivered: bool,
}

pub(crate) struct PipelineInput<'a> {
    pub app: &'a AppId,
    pub mode: TailMode,
    pub observation: Result<Observation, EngineError>,
    pub changes: ChangeContext<'a>,
    pub action: ActionContext,
    pub options: Options,
    pub notes: &'a [String],
}

#[derive(Default)]
pub(crate) struct PipelineOutput {
    pub effects: String,
    pub refs: ReplyRefs,
    pub printed_model: Option<AppModel>,
    pub app_quit: bool,
}

pub(crate) fn render_tail(
    session: &mut dyn SessionState,
    input: PipelineInput<'_>,
) -> PipelineOutput {
    let observation = match input.observation {
        Ok(observation) => observation,
        Err(error) => {
            if !input.action.delivered {
                return PipelineOutput::default();
            }
            if error.code == RefusalCode::AppNotFound {
                if session.current_app().as_ref() == Some(input.app) {
                    session.clear_current_app();
                }
                return PipelineOutput {
                    effects: "page changed: app quit\n".into(),
                    app_quit: true,
                    ..PipelineOutput::default()
                };
            }
            return PipelineOutput {
                effects: "page changed: view unavailable\n".into(),
                ..PipelineOutput::default()
            };
        }
    };
    if matches!(input.mode, TailMode::ForceFullView) {
        let (view, refs) = picture::render(&observation.model, session, input.notes, input.options);
        session.record_view(&observation.model);
        return PipelineOutput {
            effects: view,
            refs,
            printed_model: Some(observation.model),
            app_quit: false,
        };
    }

    let (empty_line, allow_first_look) = match input.mode {
        TailMode::Delta {
            empty_line,
            allow_first_look,
        } => (empty_line, allow_first_look),
        _ => (None, false),
    };
    let cursor = session.cursor(input.app);
    let empty = ChangeSet {
        from: cursor.unwrap_or(observation.model.version),
        to: observation.model.version,
        records: Vec::new(),
        churn: Vec::new(),
        overflow: false,
    };
    let mut reason: Option<&'static str> = None;
    let mut changes: &ChangeSet = &empty;
    let authoritative = input.changes.authoritative_changes.is_some();
    if let Some(found) = input.changes.authoritative_changes {
        changes = found;
    } else {
        match observation.changes.as_ref() {
            Some(ChangesSince::Gone) => reason = Some("page changed: full view"),
            Some(ChangesSince::Changes(found)) => changes = found,
            None if cursor.is_none() && allow_first_look => {
                reason = Some("first look: full view");
            }
            None => {
                if let Some(fallback) = input.changes.fallback_changes.filter(|fallback| {
                    fallback.to == observation.model.version && Some(fallback.from) == cursor
                }) {
                    changes = fallback;
                } else if cursor != Some(observation.model.version) {
                    reason = Some("page changed: full view");
                }
            }
        }
    }

    let start_model = session.model(input.app, changes.from).or_else(|| {
        input
            .changes
            .live_before
            .filter(|model| model.version == changes.from)
            .cloned()
    });
    let outcome_model = (authoritative && observation.model.version != changes.to)
        .then(|| {
            start_model
                .as_ref()
                .filter(|model| model.version == changes.from)
                .and_then(|model| {
                    crate::engine::model::apply(model, &changes.records, changes.to).ok()
                })
        })
        .flatten();
    let after = if observation.model.version == changes.to {
        Some(&observation.model)
    } else {
        outcome_model.as_ref()
    };
    let outcome_missing =
        authoritative && observation.model.version != changes.to && outcome_model.is_none();
    if reason.is_none() {
        if closed_current(start_model.as_ref(), after, changes) {
            reason = Some("page changed: full view");
        } else if changes.overflow {
            reason = Some("too many changes: full view");
        } else if outcome_missing
            || (start_model.is_none() && !changes.records.is_empty() && !authoritative)
        {
            reason = Some("page changed: full view");
        }
    }

    let mut output = PipelineOutput::default();
    let mut delta = Delta {
        numbers: Numbers::new(session, input.app),
        before: DeltaModel(start_model.as_ref()),
        after: DeltaModel(after),
        target: input.action.target,
        identities: Vec::new(),
    };
    if let Some(reason) = reason {
        output.effects.push_str(&delta.outside_cap(changes));
        output.effects.push_str(reason);
        output.effects.push('\n');
    } else {
        output.effects.push_str(&delta.render(changes));
        if output.effects == "no visible page change\n" {
            output.effects = empty_line.map_or_else(String::new, |line| line.into());
        }
    }
    let identities = delta.identities;
    let printed = delta.numbers.refs;
    output.refs = finish(session, input.app, printed, identities);
    if reason.is_some() {
        let view_model = after.unwrap_or(&observation.model);
        let (view, refs) = picture::render(view_model, session, &[], Options::default());
        output.effects.push_str(&view);
        output.refs.0.extend(refs.0);
        output.printed_model = Some(view_model.clone());
    }
    if let Some(model) = output.printed_model.clone().or(after.cloned()) {
        session.record_view(&model);
    }
    output
}

fn closed_current(
    before: Option<&AppModel>,
    after: Option<&AppModel>,
    changes: &ChangeSet,
) -> bool {
    let Some((_, window)) = before.and_then(action::current_window) else {
        return false;
    };
    after.and_then(action::current_window).is_some()
        && changes
            .records
            .iter()
            .any(|record| matches!(record, crate::Change::WindowClosed { id } if *id == window.id))
}

pub(super) fn finish(
    session: &mut dyn SessionState,
    app: &AppId,
    printed: BTreeMap<NodeId, RefNumber>,
    identities: Vec<(NodeId, String)>,
) -> ReplyRefs {
    let mut ordered: Vec<_> = printed.into_iter().collect();
    ordered.sort_unstable_by_key(|(_, number)| *number);
    let ids: Vec<_> = ordered.iter().map(|(id, _)| *id).collect();
    let refs = assign(session, app, &ids);
    for (id, identity) in identities {
        if let Some(number) = refs.0.get(&id) {
            session.remember_ref_identity(*number, identity);
        }
    }
    refs
}

#[cfg(test)]
#[path = "pipeline_tests.rs"]
mod tests;
