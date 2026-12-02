use crate::{Deadline, EngineCall, MemorySessionState, ReadOut, SessionState, Truncation};

use super::super::{test_support::*, verb::Verb};

#[test]
fn a_truncated_read_prints_the_reason_before_the_footer_and_carries_it_in_json() {
    let app = app(1, "Editor");
    let truncated = Truncation {
        nodes_read: 37,
        reason: "core_graphics_window_inventory_stalled".into(),
    };
    let engine = replay(vec![record(
        EngineCall::Read {
            app: app.clone(),
            scope: None,
        },
        ReadOut {
            text: "Partial text".into(),
            truncated: Some(truncated.clone()),
        },
    )]);
    let mut state = MemorySessionState::new();
    state.set_current_app(&app);
    let deadline = Deadline::standard().unwrap();
    let reply = Verb::Read(None)
        .execute(&mut context(&engine, &mut state, &deadline))
        .unwrap();

    assert_eq!(engine.remaining(), 0);
    assert_eq!(
        reply.text().as_deref(),
        Some(
            "Partial text\nnot read: core_graphics_window_inventory_stalled (37 nodes read)\n-- 1 line, 13 chars, all shown\n"
        )
    );
    let data = reply.data();
    assert_eq!(data["truncated"], serde_json::to_value(truncated).unwrap());
}

#[test]
fn a_complete_read_has_no_truncation_in_text_or_json() {
    let app = app(1, "Editor");
    let engine = replay(vec![record(
        EngineCall::Read {
            app: app.clone(),
            scope: None,
        },
        ReadOut {
            text: "Complete text".into(),
            truncated: None,
        },
    )]);
    let mut state = MemorySessionState::new();
    state.set_current_app(&app);
    let deadline = Deadline::standard().unwrap();
    let reply = Verb::Read(None)
        .execute(&mut context(&engine, &mut state, &deadline))
        .unwrap();

    assert_eq!(engine.remaining(), 0);
    assert!(!reply.text().unwrap().contains("not read:"));
    assert!(reply.data().get("truncated").is_none());
}
