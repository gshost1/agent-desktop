use serde_json::{Value, json};

use crate::{SearchHit, WaitOutcome};

use super::{
    action_reply::ActionReply, app_windows::AppWindows, note_reply::NoteReply,
    step_reply::StepReply, verb_error::VerbError, view_reply::ViewReply,
};

#[derive(Debug)]
pub enum Reply {
    View(Box<ViewReply>),
    Action(ActionReply),
    Find(Vec<SearchHit>),
    Read(String),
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
        json!({"version": "2.0", "ok": true, "command": command, "data": self.data()})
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
                let mut data = json!({"observation": view.observation, "notes": view.notes});
                if view.from.is_some()
                    || view.to.is_some()
                    || view.rows.is_some()
                    || view.root.is_some()
                {
                    data["selection"] = json!({"from": view.from, "to": view.to, "rows": view.rows, "root": view.root});
                }
                view.refs.annotate(&mut data);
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
            Self::Find(hits) => json!({"hits": hits}),
            Self::Read(text) => json!({"text": text}),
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
