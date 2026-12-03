use serde_json::json;

use super::super::super::actions::menu_path_refusal;
use crate::AdapterError;
use crate::actions::menu_path_request::MenuPathRequest;

pub(super) fn normalize(request: &MenuPathRequest, mut error: AdapterError) -> AdapterError {
    let Some(details) = error.details.clone() else {
        return error;
    };
    let Some((kind, segment, available, matches)) = menu_path_refusal::from_details(&details)
    else {
        return error;
    };
    let mut fields = details
        .as_object()
        .cloned()
        .unwrap_or_else(serde_json::Map::new);
    fields.insert("segments".into(), json!(request.segments));
    error.details = Some(serde_json::Value::Object(fields));
    if let Some(message) =
        menu_path_refusal::message(&kind, &request.segments, segment, &available, &matches)
    {
        error.message = message;
    }
    error
}

#[cfg(test)]
#[path = "menu_path_error_tests.rs"]
mod tests;
