use serde_json::Value;

use crate::{
    Deadline, EngineCall, Item, MemorySessionState, RefOwner, RoleWord, SessionState, Truncation,
};

use super::super::{test_support::*, verb::Verb};

#[test]
fn find_json_carries_the_exact_ref_printed_for_each_displayed_hit() {
    let app = app(1, "Editor");
    let mut hidden = hit(Some(3), false);
    hidden.expander = Some(crate::NodeId(2));
    let Item::Control(mut hidden_control) = control(3, "Hidden", RoleWord::Button) else {
        panic!()
    };
    hidden_control.state.visible = false;
    let mut hits = vec![hit(Some(4), true), hidden, hit(Some(99), true)];
    hits.extend((0..17).map(|_| hit(None, true)));
    hits.push(hit(Some(2), true));
    let engine = replay(vec![
        search(&app, "Anchor", hits),
        record(
            EngineCall::Model {
                app: app.clone(),
                window: None,
            },
            observation(
                &app,
                vec![
                    control(2, "Expand", RoleWord::Button),
                    Item::Control(hidden_control),
                    control(4, "Shown", RoleWord::Button),
                ],
            )
            .model,
        ),
    ]);
    let mut state = MemorySessionState::new();
    state.set_current_app(&app);
    state.number(&RefOwner {
        app: app.clone(),
        id: crate::NodeId(4),
    });
    let deadline = Deadline::standard().unwrap();
    let reply = Verb::Find {
        text: "Anchor".into(),
        role: None,
    }
    .execute(&mut context(&engine, &mut state, &deadline))
    .unwrap();
    assert_eq!(engine.remaining(), 0);
    let envelope: Value = serde_json::from_str(&reply.json_line("find")).unwrap();
    let text = envelope["text"].as_str().unwrap();
    assert!(text.contains("- [e1 button Shown]"));
    assert!(text.contains("- [button Hidden] (hidden; expand [e2 button Expand])"));
    let hits = envelope["data"]["hits"].as_array().unwrap();
    assert_eq!(hits.len(), 21);
    assert_eq!(hits[0]["ref"], "e1");
    assert_eq!(hits[1]["ref"], "e2");
    assert!(hits[2..].iter().all(|hit| hit.get("ref").is_none()));
    assert!(envelope["data"].get("truncated").is_none());
    assert!(!text.contains("not read:"));
}

#[test]
fn a_truncated_empty_find_prints_the_reason_and_carries_it_in_json() {
    let app = app(1, "Editor");
    let truncated = Truncation {
        nodes_read: 37,
        reason: "core_graphics_window_inventory_stalled".into(),
    };
    let engine = replay(vec![
        truncated_search(&app, "absent", vec![], truncated.clone()),
        record(
            EngineCall::Model {
                app: app.clone(),
                window: None,
            },
            observation(&app, vec![]).model,
        ),
    ]);
    let mut state = MemorySessionState::new();
    state.set_current_app(&app);
    let deadline = Deadline::standard().unwrap();
    let reply = Verb::Find {
        text: "absent".into(),
        role: None,
    }
    .execute(&mut context(&engine, &mut state, &deadline))
    .unwrap();

    assert_eq!(engine.remaining(), 0);
    assert_eq!(
        reply.text().as_deref(),
        Some(
            "no match for \"absent\"\nnot read: core_graphics_window_inventory_stalled (37 nodes read)\n"
        )
    );
    let data = reply.data();
    assert_eq!(data["truncated"], serde_json::to_value(truncated).unwrap());
}
