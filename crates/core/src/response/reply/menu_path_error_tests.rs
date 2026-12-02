use serde_json::json;

use super::message;

#[test]
fn the_surface_uses_normalized_menu_details_not_the_adapter_message() {
    let details = json!({
        "kind": "menu_path_not_found",
        "segment": 1,
        "segments": ["File", "Export"],
        "available": ["New", "Open…", "Save", "Save As…", "Close"]
    });
    assert_eq!(
        message(Some(&details)).as_deref(),
        Some("no \"Export\" in menu \"File\"; it has: New, Open…, Save, Save As…, Close")
    );
}

#[test]
fn menu_titles_are_escaped_and_kept_on_one_line() {
    let details = json!({
        "kind": "menu_path_not_found",
        "segment": 1,
        "segments": ["File\nRecent", "Export \"PDF\""],
        "available": ["Print [odd]", "Line\nBreak"]
    });
    assert_eq!(
        message(Some(&details)).as_deref(),
        Some(
            "no \"Export \\\"PDF\\\"\" in menu \"File Recent\"; it has: Print \\[odd\\], Line Break"
        )
    );
}
