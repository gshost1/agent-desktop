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
