//! Selects one occurrence of a text inside an editable element through its selected-text range.

use crate::tree::{AXElement, surface_read};
use agent_desktop_core::actions::select_text_request::SelectTextRequest;
use agent_desktop_core::actions::text_range_locate::{TextRangeQuery, locate_text_range};
use agent_desktop_core::actions::text_range_pick::TextRangePick;
use agent_desktop_core::{
    Action, ActionResult, ActionStep, AdapterError, Deadline, DeliverySemantics, ErrorCode,
};
use core_foundation::base::{CFType, TCFType};
use core_foundation::string::CFString;
use std::time::Instant;

const RANGE_ATTRIBUTE: &str = "AXSelectedTextRange";

/// Refuses before the selection changes when the element has no text value, the text is missing or repeated
/// without context, or the range cannot be set; then sets the range and reads the selected text back.
pub(crate) fn select_text(
    element: &AXElement,
    request: &SelectTextRequest,
    deadline: Deadline,
) -> Result<ActionResult, AdapterError> {
    let until = Instant::now() + deadline.remaining();
    if may_be_secure(element, until) {
        return Err(no_text_value(
            "Text in a secure field cannot be selected by its content",
        ));
    }
    let value = match surface_read::string(element, "AXValue", until) {
        Ok(Some(value)) => value,
        Ok(None) => return Err(no_text_value("The element has no text value to select in")),
        Err(error) => {
            return Err(no_text_value(&format!(
                "The element's text could not be read: {}",
                error.message
            )));
        }
    };
    let query = TextRangeQuery {
        text: &request.text,
        before: request.before.as_deref(),
        after: request.after.as_deref(),
    };
    let (start, length) = match locate_text_range(&value, query) {
        TextRangePick::Found { start, length } => (start, length),
        TextRangePick::Missing => return Err(text_missing(&request.text)),
        TextRangePick::Ambiguous(count) => return Err(text_ambiguous(&request.text, count)),
    };
    let settable = crate::actions::ax_helpers::is_attr_settable(element, RANGE_ATTRIBUTE, deadline)
        .map_err(|error| error.with_disposition(DeliverySemantics::not_delivered()))?;
    if !settable {
        return Err(refused(
            ErrorCode::ActionNotSupported,
            "The element's selection cannot be set",
        ));
    }
    let range = range_value(start, length)?;
    let attribute = CFString::new(RANGE_ATTRIBUTE);
    let error = crate::tree::properties::ax_ipc::set_attribute_value(
        element,
        attribute.as_concrete_TypeRef(),
        range.as_CFTypeRef(),
        deadline,
    )?;
    let delivered = crate::actions::ax_mutation::classify_result(
        RANGE_ATTRIBUTE,
        "AXUIElementSetAttributeValue",
        error,
    )?;
    if !delivered {
        return Err(refused(
            ErrorCode::ActionFailed,
            "The element rejected the selection range",
        ));
    }
    let until = Instant::now() + deadline.remaining();
    let selected = surface_read::string(element, "AXSelectedText", until)
        .ok()
        .flatten();
    if let Some(selected) = selected.as_deref()
        && selected != request.text
    {
        return Err(wrong_selection(&request.text, selected));
    }
    let verified = selected.is_some();
    let step = ActionStep::succeeded("ax_set_selected_text_range").with_verified(verified);
    Ok(ActionResult::from_execution(&Action::SetFocus, vec![step]))
}

fn range_value(start: usize, length: usize) -> Result<CFType, AdapterError> {
    use accessibility_sys::{AXValueCreate, kAXValueTypeCFRange};
    use core_foundation_sys::base::CFRange;
    let range = CFRange {
        location: isize::try_from(start).map_err(|_| too_long())?,
        length: isize::try_from(length).map_err(|_| too_long())?,
    };
    let raw = unsafe { AXValueCreate(kAXValueTypeCFRange, (&range as *const CFRange).cast()) };
    if raw.is_null() {
        return Err(AdapterError::internal(
            "AXValueCreate returned no range value",
        ));
    }
    Ok(unsafe { CFType::wrap_under_create_rule(raw as _) })
}

/// A secure field's text never leaves the adapter, so matching against it would turn select-text into an oracle.
/// The check fails closed: a role or subrole that cannot be read counts as secure.
fn may_be_secure(element: &AXElement, until: Instant) -> bool {
    ["AXRole", "AXSubrole"].iter().any(|attribute| {
        match surface_read::string(element, attribute, until) {
            Ok(value) => value.as_deref() == Some("AXSecureTextField"),
            Err(_) => true,
        }
    })
}

fn no_text_value(message: &str) -> AdapterError {
    refused(ErrorCode::ActionNotSupported, message)
}

fn wrong_selection(wanted: &str, selected: &str) -> AdapterError {
    AdapterError::new(
        ErrorCode::ActionFailed,
        format!(
            "Selected \"{selected}\" instead of \"{wanted}\": the text changed while selecting"
        ),
    )
    .with_disposition(DeliverySemantics::uncertain())
}

fn too_long() -> AdapterError {
    refused(
        ErrorCode::InvalidArgs,
        "The text range does not fit a selection range",
    )
}

fn refused(code: ErrorCode, message: &str) -> AdapterError {
    AdapterError::new(code, message).with_disposition(DeliverySemantics::not_delivered())
}

fn text_missing(text: &str) -> AdapterError {
    refused(
        ErrorCode::ElementNotFound,
        &format!("\"{text}\" is not in the element's text"),
    )
    .with_details(serde_json::json!({ "kind": "text_not_found", "retryable": false }))
}

fn text_ambiguous(text: &str, count: usize) -> AdapterError {
    refused(
        ErrorCode::AmbiguousTarget,
        &format!("\"{text}\" occurs {count} times; give the text before or after it"),
    )
    .with_details(
        serde_json::json!({ "kind": "text_ambiguous", "count": count, "retryable": false }),
    )
}
