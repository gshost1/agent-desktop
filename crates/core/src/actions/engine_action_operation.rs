use crate::EngineAction;

pub(crate) fn operation_word(action: &EngineAction) -> &'static str {
    match action {
        EngineAction::Click { count, button } => match (count, button) {
            (2, crate::PointerButton::Left) => "double-click",
            (3, crate::PointerButton::Left) => "triple-click",
            (_, crate::PointerButton::Right) => "right-click",
            _ => "click",
        },
        EngineAction::Fill { .. } => "fill",
        EngineAction::Type { .. } => "type",
        EngineAction::Select { .. } => "select",
        EngineAction::SetChecked { checked: true } => "check",
        EngineAction::SetChecked { checked: false } => "uncheck",
        EngineAction::Expand { expanded: true } => "expand",
        EngineAction::Expand { expanded: false } => "collapse",
        EngineAction::Press { .. } => "press",
        EngineAction::Focus => "focus",
        EngineAction::Hover => "hover",
        EngineAction::Scroll { .. } => "scroll",
        EngineAction::SelectText { .. } => "select text",
        EngineAction::Drag { .. } => "drag",
    }
}

pub(crate) fn with_action_context(
    mut error: crate::EngineError,
    id: Option<crate::NodeId>,
    action: &EngineAction,
) -> crate::EngineError {
    if !matches!(
        error.code,
        crate::RefusalCode::ElementDisabled
            | crate::RefusalCode::ElementHidden
            | crate::RefusalCode::ElementReadonly
            | crate::RefusalCode::ElementZeroSize
            | crate::RefusalCode::ElementNotPressable
            | crate::RefusalCode::NotEditable
            | crate::RefusalCode::ActionFailed
            | crate::RefusalCode::ActionNotSupported
            | crate::RefusalCode::OptionUnavailable
            | crate::RefusalCode::OptionAmbiguous
    ) {
        return error;
    }
    let mut fields = match error.details.take() {
        Some(serde_json::Value::Object(fields)) => fields,
        Some(extra) => serde_json::Map::from_iter([("engine".into(), extra)]),
        None => serde_json::Map::new(),
    };
    if let Some(id) = id {
        fields.insert("node_id".into(), serde_json::json!(id.0));
    }
    fields.insert(
        "operation".into(),
        serde_json::json!(operation_word(action)),
    );
    error.details = Some(serde_json::Value::Object(fields));
    error
}
