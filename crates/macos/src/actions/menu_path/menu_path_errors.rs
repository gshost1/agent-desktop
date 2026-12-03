use agent_desktop_core::{AdapterError, DeliverySemantics, ErrorCode};
use serde_json::json;

pub(crate) fn empty_path() -> AdapterError {
    AdapterError::new(
        ErrorCode::InvalidArgs,
        "A menu path needs at least one title",
    )
    .with_disposition(DeliverySemantics::not_delivered())
}

pub(crate) fn segment_missing(index: usize, segment: &str, available: &[String]) -> AdapterError {
    AdapterError::new(
        ErrorCode::ElementNotFound,
        format!(
            "Menu path segment {} \"{segment}\" is not in that menu",
            index + 1
        ),
    )
    .with_suggestion("Use one of the titles listed in details.available")
    .with_details(json!({
        "kind": "menu_path_not_found",
        "segment": index,
        "available": available,
        "retryable": false,
    }))
    .with_disposition(DeliverySemantics::not_delivered())
}

pub(crate) fn segment_ambiguous(index: usize, segment: &str, matches: Vec<String>) -> AdapterError {
    AdapterError::new(
        ErrorCode::AmbiguousTarget,
        format!(
            "Menu path segment {} \"{segment}\" matches more than one item",
            index + 1
        ),
    )
    .with_suggestion("Spell the segment exactly as one of details.matches")
    .with_details(json!({
        "kind": "menu_path_ambiguous",
        "segment": index,
        "matches": matches,
        "retryable": false,
    }))
    .with_disposition(DeliverySemantics::not_delivered())
}

pub(crate) fn segment_disabled(index: usize, segment: &str) -> AdapterError {
    AdapterError::new(
        ErrorCode::ActionFailed,
        format!(
            "Menu item \"{segment}\" (segment {}) is disabled",
            index + 1
        ),
    )
    .with_details(json!({
        "kind": "target_disabled",
        "segment": index,
        "retryable": false,
    }))
    .with_disposition(DeliverySemantics::not_delivered())
}

pub(crate) fn menu_open_timeout(index: usize, pressed: bool) -> AdapterError {
    let disposition = if pressed {
        DeliverySemantics::uncertain()
    } else {
        DeliverySemantics::not_delivered()
    };
    AdapterError::timeout(format!(
        "The menu owned by segment {} did not open within the wait budget",
        index + 1
    ))
    .with_details(json!({
        "kind": "menu_open_timeout",
        "segment": index,
        "pressed": pressed,
        "retryable": !pressed,
    }))
    .with_disposition(disposition)
}

pub(crate) fn not_a_submenu(index: usize, segment: &str) -> AdapterError {
    AdapterError::new(
        ErrorCode::ElementNotFound,
        format!(
            "Menu item \"{segment}\" (segment {}) opens no submenu",
            index + 1
        ),
    )
    .with_details(json!({
        "kind": "menu_path_not_found",
        "segment": index + 1,
        "available": [],
        "retryable": false,
    }))
    .with_disposition(DeliverySemantics::not_delivered())
}

pub(crate) fn press_not_supported(segment: &str) -> AdapterError {
    AdapterError::new(
        ErrorCode::ActionNotSupported,
        format!("Menu item \"{segment}\" does not accept a press"),
    )
    .with_disposition(DeliverySemantics::not_delivered())
}

pub(crate) fn pid_out_of_range() -> AdapterError {
    AdapterError::new(
        ErrorCode::InvalidArgs,
        "The process id does not fit a macOS pid_t",
    )
    .with_disposition(DeliverySemantics::not_delivered())
}
