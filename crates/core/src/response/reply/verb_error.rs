use serde_json::{Value, json};

use crate::{
    AppId, EngineError, NodeId, RefNumber, RefOwner, RefusalCode, SessionError, SessionState,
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
}

impl VerbError {
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
            hint: None,
            details: None,
        }
    }

    pub fn usage(message: impl Into<String>) -> Self {
        Self::new("usage", message)
    }

    pub fn exit_code(&self) -> u8 {
        if self.code == "usage" { 2 } else { 1 }
    }

    pub fn json(&self) -> Value {
        json!({"code": self.code, "message": self.message, "hint": self.hint, "details": self.details})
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
        let mut result = Self::refusal(error.code, error.message);
        if error.code == RefusalCode::PolicyDenied && needs_pointer(error.details.as_ref()) {
            result.hint = Some(POINTER_HINT.into());
        }
        result.details = error.details;
        if let Some(app) = app {
            result.add_candidates(state, app, error.candidates);
        }
        result
    }

    pub(crate) fn add_candidates(
        &mut self,
        state: &mut dyn SessionState,
        app: &AppId,
        ids: Vec<NodeId>,
    ) {
        if ids.is_empty() {
            return;
        }
        let refs: Vec<_> = ids
            .into_iter()
            .map(|id| {
                state.number(&RefOwner {
                    app: app.clone(),
                    id,
                })
            })
            .map(|number: RefNumber| number.to_string())
            .collect();
        self.message
            .push_str(&format!("; candidates: {}", refs.join(", ")));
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
            SessionError::NoteTooLong { .. } => Self::new("note_too_long", error.to_string()),
            SessionError::Storage { .. } => Self::refusal(RefusalCode::Internal, error.to_string()),
            SessionError::Busy { .. } => {
                let mut busy = Self::refusal(RefusalCode::Timeout, error.to_string());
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
