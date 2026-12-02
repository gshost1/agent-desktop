use serde_json::{Value, json};

use crate::{
    AppId, AppModel, EngineError, NodeId, RefOwner, RefusalCode, SessionError, SessionState,
    view::render::error::candidate_token,
};

const POINTER_HINT: &str = "add --pointer to let this command move it";

/// An engine refusal names what it needs in `details.needs`; the hint keys on that, never on message text.
fn needs_pointer(details: Option<&Value>) -> bool {
    details.and_then(|details| details.get("needs")) == Some(&Value::from("pointer"))
}

#[derive(Debug)]
pub struct VerbError {
    pub code: String,
    pub message: String,
    pub hint: Option<String>,
    pub details: Option<Value>,
    pub(crate) render: Option<Box<ErrorRender>>,
}

#[derive(Debug, Default)]
pub(crate) struct ErrorRender {
    notes: String,
    tail: Option<String>,
}

impl VerbError {
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
            hint: None,
            details: None,
            render: None,
        }
    }

    pub fn usage(message: impl Into<String>) -> Self {
        let mut error = Self::new("usage", message);
        error.hint = Some("deskref --help".into());
        error
    }

    pub fn exit_code(&self) -> u8 {
        if self.code == "usage" { 2 } else { 1 }
    }

    pub fn json(&self) -> Value {
        json!({"code": self.code, "message": self.message, "hint": self.hint, "details": self.details})
    }

    pub fn text(&self) -> String {
        let mut out = format!("error {}: {}\n", self.code, self.message);
        if let Some(hint) = &self.hint {
            out.push_str(&format!("hint: {hint}\n"));
        }
        if let Some(render) = &self.render {
            out.push_str(&render.notes);
            if let Some(tail) = &render.tail {
                out.push_str(tail);
            }
        }
        out
    }

    pub(crate) fn set_notes(&mut self, notes: String) {
        self.render.get_or_insert_with(Default::default).notes = notes;
    }

    pub(crate) fn set_tail(&mut self, tail: Option<String>) {
        self.render.get_or_insert_with(Default::default).tail = tail;
    }

    pub(crate) fn refusal(code: RefusalCode, message: impl Into<String>) -> Self {
        let name = match serde_json::to_value(code) {
            Ok(Value::String(name)) => name,
            _ => String::from("internal"),
        };
        Self::new(name, message)
    }

    pub(crate) fn engine(
        error: EngineError,
        state: &mut dyn SessionState,
        app: Option<&AppId>,
    ) -> Self {
        Self::engine_with_model(error, state, app, None)
    }

    pub(crate) fn engine_with_model(
        error: EngineError,
        state: &mut dyn SessionState,
        app: Option<&AppId>,
        model: Option<&AppModel>,
    ) -> Self {
        let code = error.code;
        let candidates = error.candidates;
        let mut result = Self::refusal(code, error.message);
        if code == RefusalCode::PolicyDenied && needs_pointer(error.details.as_ref()) {
            result.hint = Some(POINTER_HINT.into());
        }
        if code == RefusalCode::DeadlineBeforeSend {
            result.hint = Some("raise --timeout".into());
        }
        if code == RefusalCode::PermDenied {
            result.hint = Some("System Settings > Privacy & Security > Accessibility".into());
        }
        if code == RefusalCode::AppUnresponsive {
            result.hint = Some("deskref wait --window \"<title>\"".into());
        }
        if code == RefusalCode::LocateAmbiguous {
            result.hint = Some("add nth N or in \"<text near it>\"".into());
        }
        result.details = error.details;
        if let Some(app) = app {
            result.add_candidates(state, app, candidates, model);
        }
        result
    }

    pub(crate) fn add_candidates(
        &mut self,
        state: &mut dyn SessionState,
        app: &AppId,
        ids: Vec<NodeId>,
        model: Option<&AppModel>,
    ) {
        if ids.is_empty() {
            return;
        }
        let mut printed = Vec::new();
        let mut refs = Vec::new();
        for id in ids {
            let owner = RefOwner {
                app: app.clone(),
                id,
            };
            let number = state.number(&owner);
            refs.push(number.to_string());
            if let Some(model) = model {
                if let Some(token) = candidate_token(model, state, app, id) {
                    printed.push(token);
                } else {
                    printed.push(number.to_string());
                }
            } else {
                printed.push(number.to_string());
            }
        }
        let shown: Vec<_> = printed.iter().take(3).cloned().collect();
        let mut list = shown.join(", ");
        if printed.len() > 3 {
            list.push_str(&format!(", … {} more", printed.len() - 3));
        }
        if self.code == "locate_not_found" {
            self.message.push_str(&format!("; closest: {list}"));
        } else {
            self.message.push_str(&format!(": {list}"));
        }
        let details = self.details.take();
        let mut fields = match details {
            Some(Value::Object(fields)) => fields,
            Some(extra) => serde_json::Map::from_iter([("engine".into(), extra)]),
            None => serde_json::Map::new(),
        };
        fields.insert("candidates".into(), json!(refs));
        self.details = Some(Value::Object(fields));
    }
}

impl From<SessionError> for VerbError {
    fn from(error: SessionError) -> Self {
        match error {
            SessionError::NoteTooLong { .. } => {
                Self::new("note_too_long", "a note holds at most 80 characters")
            }
            SessionError::Storage { .. } => Self::refusal(RefusalCode::Internal, error.to_string()),
            SessionError::Busy { .. } => {
                let mut busy = Self::refusal(
                    RefusalCode::Timeout,
                    "another command of this session holds its lock",
                );
                busy.hint = Some(
                    "another command of this session is still running; wait for it, or raise --timeout".into(),
                );
                busy
            }
            SessionError::InvalidId { .. } => Self::usage(error.to_string()),
        }
    }
}

#[cfg(test)]
#[path = "verb_error_tests.rs"]
mod tests;
