use std::borrow::Cow;

use serde_json::{Value, json};

use crate::{
    RefNumber, SearchHit, Truncation, WaitOutcome,
    view::render::{apps, read},
};

use super::{
    action_reply::ActionReply, app_windows::AppWindows, note_reply::NoteReply,
    step_reply::StepReply, verb_error::VerbError, view_reply::ViewReply,
};

#[derive(Debug)]
pub enum Reply {
    View(Box<ViewReply>),
    Action(ActionReply),
    Find(
        Vec<SearchHit>,
        String,
        Vec<Option<RefNumber>>,
        Option<Truncation>,
    ),
    Read(String, Option<Truncation>),
    Apps(Vec<AppWindows>),
    Wait(WaitOutcome),
    Note(NoteReply),
    Steps(Vec<StepReply>),
}

impl Reply {
    pub fn envelope(&self, command: &str) -> Value {
        if let Some(error) = self.error() {
            let mut envelope = Self::error_envelope(command, error);
            if let Self::Steps(steps) = self {
                envelope["error"]["details"] =
                    json!({"cause": error.details, "steps": step_values(steps)});
            }
            return envelope;
        }
        let mut envelope =
            json!({"version": "2.0", "ok": true, "command": command, "data": self.data()});
        if let Some(text) = self.text() {
            envelope["text"] = json!(text);
        }
        envelope
    }

    pub fn json_line(&self, command: &str) -> String {
        let envelope = self.envelope(command);
        if envelope.get("text").is_none() {
            return envelope.to_string();
        }
        format!(
            r#"{{"version":{},"ok":{},"command":{},"text":{},"data":{}}}"#,
            envelope["version"],
            envelope["ok"],
            envelope["command"],
            envelope["text"],
            envelope["data"]
        )
    }

    pub fn text(&self) -> Option<Cow<'_, str>> {
        match self {
            Self::View(view) => Some(Cow::Borrowed(&view.text)),
            Self::Find(_, text, ..) => Some(Cow::Borrowed(text)),
            Self::Read(text, truncated) => Some(Cow::Owned(read::render(text, truncated.as_ref()))),
            Self::Apps(entries) => Some(Cow::Owned(apps::render(entries))),
            _ => None,
        }
    }

    pub fn error_envelope(command: &str, error: &VerbError) -> Value {
        json!({"version": "2.0", "ok": false, "command": command, "error": error.json()})
    }

    pub fn error(&self) -> Option<&VerbError> {
        match self {
            Self::Steps(steps) => steps.last().and_then(|step| step.result.as_ref().err()),
            _ => None,
        }
    }

    pub fn data(&self) -> Value {
        match self {
            Self::View(view) => {
                let mut data = json!({"view": view.observation.model, "notes": view.notes});
                if let Some(changes) = &view.observation.changes {
                    data["changes"] = json!(changes);
                }
                if let Some(selection) = &view.selection {
                    data["selection"] = selection.clone();
                }
                view.refs.annotate_view(&mut data["view"]);
                data
            }
            Self::Action(action) => {
                let mut data = json!({"outcome": action.outcomes.last()});
                if action.outcomes.len() > 1 {
                    data["outcomes"] = json!(action.outcomes);
                }
                action.refs.annotate(&mut data);
                data
            }
            Self::Find(hits, _, refs, truncated) => {
                let hits: Vec<_> = hits
                    .iter()
                    .enumerate()
                    .map(|(index, hit)| {
                        let mut hit = json!(hit);
                        if let Some(Some(number)) = refs.get(index) {
                            hit["ref"] = json!(number.to_string());
                        }
                        hit
                    })
                    .collect();
                let mut data = json!({"hits": hits});
                if let Some(truncated) = truncated {
                    data["truncated"] = json!(truncated);
                }
                data
            }
            Self::Read(text, truncated) => {
                let mut data = json!({"text": text});
                if let Some(truncated) = truncated {
                    data["truncated"] = json!(truncated);
                }
                data
            }
            Self::Apps(apps) => json!({"apps": apps}),
            Self::Wait(outcome) => json!({"outcome": outcome}),
            Self::Note(note) => json!(note),
            Self::Steps(steps) => json!({"steps": step_values(steps)}),
        }
    }
}

fn step_values(steps: &[StepReply]) -> Vec<Value> {
    steps
        .iter()
        .map(|step| {
            let mut envelope = match &step.result {
                Ok(reply) => reply.envelope(step.command),
                Err(error) => Reply::error_envelope(step.command, error),
            };
            envelope["line"] = json!(step.line);
            envelope
        })
        .collect()
}
