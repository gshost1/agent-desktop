use serde_json::{Value, json};

use crate::{
    AppId, AppModel, EngineError, Item, NodeId, RefOwner, RefusalCode, SessionError, SessionState,
    Target,
    response::reply::menu_path_error,
    view::render::{
        error::{candidate_exists, candidate_token},
        literal, token,
    },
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

pub(crate) fn refusal_node(error: &EngineError, target: Option<&Target>) -> Option<NodeId> {
    error
        .details
        .as_ref()
        .and_then(|details| details.get("node_id"))
        .and_then(Value::as_u64)
        .map(NodeId)
        .or(match target {
            Some(Target::Id { id }) => Some(*id),
            _ => None,
        })
        .or(match error.candidates.as_slice() {
            [id] if matches!(
                error.code,
                RefusalCode::ElementDisabled
                    | RefusalCode::ElementHidden
                    | RefusalCode::ElementReadonly
                    | RefusalCode::ElementZeroSize
                    | RefusalCode::ElementNotPressable
                    | RefusalCode::NotEditable
                    | RefusalCode::ActionFailed
                    | RefusalCode::ActionNotSupported
                    | RefusalCode::OptionUnavailable
                    | RefusalCode::OptionAmbiguous
            ) =>
            {
                Some(*id)
            }
            _ => None,
        })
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
        Self::engine_for_target(error, state, app, model, None)
    }

    pub(crate) fn engine_for_target(
        error: EngineError,
        state: &mut dyn SessionState,
        app: Option<&AppId>,
        model: Option<&AppModel>,
        target: Option<&Target>,
    ) -> Self {
        let code = error.code;
        let node = refusal_node(&error, target);
        let mut candidates = error.candidates;
        if node.is_some() && candidates.len() == 1 && node == candidates.first().copied() {
            candidates.clear();
        }
        let control = node.and_then(|id| {
            model.and_then(|model| control_at(model, id).map(|control| (id, control)))
        });
        let target_token = control.map(|(id, control)| {
            let number = app.map(|app| {
                state.number(&RefOwner {
                    app: app.clone(),
                    id,
                })
            });
            if let Some(number) = number {
                state.remember_ref_identity(number, token::identity(control, Some(number)));
            }
            (control.clone(), number)
        });
        let mut result = Self::refusal(code, error.message.clone());
        let menu_message = menu_path_error::message(error.details.as_ref());
        if let Some(message) = &menu_message {
            result.message = message.clone();
        }
        if let (Some(app), Some((control, number))) = (app, target_token.as_ref()) {
            let identity = token::identity(control, *number);
            let delta = token::delta(control, *number);
            let operation = error
                .details
                .as_ref()
                .and_then(|details| details.get("operation"))
                .and_then(Value::as_str)
                .unwrap_or("action");
            match code {
                RefusalCode::ElementDisabled => {
                    result.message = format!("{delta} is disabled");
                }
                RefusalCode::ElementReadonly => {
                    let mut stateless = (*control).clone();
                    stateless.value = None;
                    result.message = format!("{} is read-only", token::delta(&stateless, *number));
                }
                RefusalCode::ElementHidden => {
                    result.message = format!("{identity} is not visible");
                }
                RefusalCode::ElementZeroSize => {
                    result.message = format!("{identity} has no size on screen");
                }
                RefusalCode::ElementNotPressable => {
                    result.message = format!("{identity} takes no input");
                }
                RefusalCode::NotEditable => {
                    result.message = format!("{identity} takes no text");
                }
                RefusalCode::ActionNotSupported => {
                    result.message = format!("{identity} takes no {operation}");
                }
                RefusalCode::ActionFailed => {
                    result.message = format!("{} refused the {operation} on {identity}", app.name);
                }
                RefusalCode::OptionUnavailable => {
                    let option = error
                        .details
                        .as_ref()
                        .and_then(|details| details.get("option"))
                        .and_then(Value::as_str)
                        .map(str::to_owned)
                        .unwrap_or_else(|| error.message.clone());
                    let options = error
                        .details
                        .as_ref()
                        .and_then(|details| details.get("options"))
                        .and_then(Value::as_array)
                        .map(|options| {
                            options
                                .iter()
                                .filter_map(Value::as_str)
                                .map(str::to_owned)
                                .collect::<Vec<_>>()
                        })
                        .or_else(|| control.state.options.clone())
                        .unwrap_or_default();
                    let options = options
                        .iter()
                        .map(|option| literal::option(option))
                        .collect::<Vec<_>>()
                        .join(" | ");
                    result.message = format!(
                        "{identity} has no option {}; options: {options}",
                        literal::quote(&literal::one_line(&option))
                    );
                }
                RefusalCode::OptionAmbiguous => {
                    let option = error
                        .details
                        .as_ref()
                        .and_then(|details| details.get("option"))
                        .and_then(Value::as_str)
                        .map(str::to_owned)
                        .unwrap_or_else(|| error.message.clone());
                    let matches = error
                        .details
                        .as_ref()
                        .and_then(|details| details.get("matches"))
                        .and_then(Value::as_array)
                        .map(|matches| {
                            matches
                                .iter()
                                .filter_map(Value::as_str)
                                .map(literal::option)
                                .collect::<Vec<_>>()
                                .join(", ")
                        })
                        .filter(|matches| !matches.is_empty())
                        .unwrap_or_else(|| error.message.clone());
                    let count = error
                        .details
                        .as_ref()
                        .and_then(|details| details.get("matches"))
                        .and_then(Value::as_array)
                        .map_or(0, Vec::len);
                    result.message = format!(
                        "{count} options of {identity} match {}: {matches}",
                        literal::quote(&literal::one_line(&option))
                    );
                }
                _ => {}
            }
        }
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
        if code == RefusalCode::LocateAmbiguous && menu_message.is_none() {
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
        let mut renderable = 0;
        for id in ids {
            let Some(model) = model else {
                continue;
            };
            if !candidate_exists(model, id) {
                continue;
            }
            renderable += 1;
            if renderable > 3 {
                continue;
            }
            let Some((candidate, number)) = candidate_token(model, state, app, id) else {
                continue;
            };
            printed.push(candidate);
            if let Some(number) = number {
                refs.push(number.to_string());
            }
        }
        if printed.is_empty() {
            return;
        }
        let mut list = printed.join(", ");
        if renderable > 3 {
            list.push_str(&format!(", … {} more", renderable - 3));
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

fn control_at(model: &AppModel, id: NodeId) -> Option<&crate::Control> {
    model
        .windows
        .iter()
        .map(|window| &window.body)
        .chain(model.menubar.iter())
        .find_map(|block| control_in(block, id))
}

fn control_in(block: &crate::Block, id: NodeId) -> Option<&crate::Control> {
    block.items.iter().find_map(|item| match item {
        Item::Control(control) if control.id == id => Some(control),
        Item::Block(inner) => control_in(inner, id),
        _ => None,
    })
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
