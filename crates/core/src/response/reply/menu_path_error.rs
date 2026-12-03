use serde_json::Value;

use crate::actions::menu_path_refusal;

pub(crate) fn message(details: Option<&Value>) -> Option<String> {
    let details = details?;
    let (kind, segment, available, matches) = menu_path_refusal::from_details(details)?;
    let segments = details
        .get("segments")
        .and_then(Value::as_array)?
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect::<Vec<_>>();
    menu_path_refusal::message(&kind, &segments, segment, &available, &matches)
}

#[cfg(test)]
#[path = "menu_path_error_tests.rs"]
mod tests;
