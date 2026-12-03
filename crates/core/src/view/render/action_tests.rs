use crate::{
    ActionOutcome, AppModel, Block, BlockKind, Change, ChangeSet, ChangesSince, Control,
    ControlState, Delivery, EngineAction, Item, MemorySessionState, NodeId, Observation,
    PointerButton, RefOwner, RoleWord, SessionState, Settle, StableKey, WindowKind, WindowModel,
};

use super::{Picture, render};

fn control(id: u64, name: &str) -> Item {
    Item::Control(Control {
        id: NodeId(id),
        stable: StableKey {
            key: format!("key-{id}"),
            ambiguous: false,
        },
        role: RoleWord::Button,
        name: name.into(),
        value: None,
        state: ControlState {
            states: vec![],
            options: None,
            actions: vec![],
            visible: true,
        },
        rebound: false,
    })
}

fn window(id: u64, kind: WindowKind, title: &str, items: Vec<Item>) -> WindowModel {
    WindowModel {
        id: NodeId(id),
        kind,
        title: title.into(),
        on_screen: true,
        body: Block {
            id: NodeId(id + 100),
            kind: BlockKind::Group,
            label: None,
            items,
            rows_below: None,
        },
    }
}

fn model(app: &crate::AppId, version: u64, windows: Vec<WindowModel>) -> AppModel {
    AppModel {
        app: app.clone(),
        version,
        windows,
        menubar: None,
        focused: None,
        truncated: None,
    }
}

#[test]
fn a_full_view_reply_prints_opened_and_closed_records_before_the_reason() {
    let app = crate::AppId {
        pid: 1,
        bundle_id: None,
        name: "Editor".into(),
        started_ms: 1,
    };
    let before = model(&app, 7, vec![window(10, WindowKind::Window, "Old", vec![])]);
    let after = model(
        &app,
        8,
        vec![
            window(10, WindowKind::Window, "Old", vec![]),
            window(20, WindowKind::Sheet, "Save", vec![control(21, "Confirm")]),
        ],
    );
    let opened = after.windows[1].clone();
    let changes = ChangeSet {
        from: 7,
        to: 8,
        records: vec![
            Change::WindowOpened { window: opened },
            Change::WindowClosed { id: NodeId(30) },
        ],
        churn: vec![],
        overflow: true,
    };
    let outcome = ActionOutcome {
        target: NodeId(12),
        delivery: Delivery::Delivered,
        settle: Settle::Quiet { ms: 1 },
        changes: changes.clone(),
        model: None,
        readback: None,
    };
    let mut session = MemorySessionState::new();
    let reply = render(
        &mut session,
        &app,
        vec![outcome],
        &EngineAction::Click {
            count: 1,
            button: PointerButton::Left,
        },
        Picture {
            before: Some(&before),
            observation: Ok(Observation {
                model: after.clone(),
                changes: Some(ChangesSince::Changes(changes.clone())),
            }),
            fallback_changes: Some(&changes),
            implicit_type: false,
        },
    );
    let text = reply.text();
    let opened_at = text.find("opened sheet \"Save\":").unwrap();
    let confirm_at = text.find("[e1 button Confirm]").unwrap();
    let closed_at = text.find("closed window").unwrap();
    let reason_at = text.find("too many changes: full view").unwrap();
    assert!(
        opened_at < confirm_at && confirm_at < closed_at && closed_at < reason_at,
        "{text}"
    );
}

#[test]
fn a_reorder_prints_outside_a_full_delta_cap() {
    let app = crate::AppId {
        pid: 1,
        bundle_id: None,
        name: "Editor".into(),
        started_ms: 1,
    };
    let files = || {
        Item::Block(Block {
            id: NodeId(60),
            kind: BlockKind::List,
            label: Some("Files".into()),
            items: vec![control(21, "One"), control(22, "Two"), control(23, "Three")],
            rows_below: None,
        })
    };
    let items = || vec![control(12, "Save"), files()];
    let before = model(
        &app,
        7,
        vec![window(10, WindowKind::Window, "Report", items())],
    );
    let after = model(
        &app,
        8,
        vec![window(10, WindowKind::Window, "Report", items())],
    );
    let mut records: Vec<_> = (0..13)
        .map(|index| Change::Text {
            id: NodeId(300 + index),
            old: format!("a{index}"),
            new: format!("b{index}"),
        })
        .collect();
    records.push(Change::Moved {
        id: NodeId(21),
        parent: NodeId(60),
        after: None,
    });
    records.push(Change::Moved {
        id: NodeId(22),
        parent: NodeId(60),
        after: Some(NodeId(21)),
    });
    let changes = ChangeSet {
        from: 7,
        to: 8,
        records,
        churn: vec![],
        overflow: false,
    };
    let outcome = ActionOutcome {
        target: NodeId(12),
        delivery: Delivery::Delivered,
        settle: Settle::Quiet { ms: 1 },
        changes: changes.clone(),
        model: None,
        readback: None,
    };
    let mut session = MemorySessionState::new();
    let reply = render(
        &mut session,
        &app,
        vec![outcome],
        &EngineAction::Click {
            count: 1,
            button: PointerButton::Left,
        },
        Picture {
            before: Some(&before),
            observation: Ok(Observation {
                model: after.clone(),
                changes: Some(ChangesSince::Changes(changes.clone())),
            }),
            fallback_changes: Some(&changes),
            implicit_type: false,
        },
    );
    let lines: Vec<_> = reply.effects.lines().collect();
    assert_eq!(lines.len(), 14, "{}", reply.effects);
    for (index, line) in lines[..12].iter().enumerate() {
        assert_eq!(*line, format!("~ \"a{index}\" -> \"b{index}\""));
    }
    assert!(
        lines[12].starts_with("~ list \"Files\" reordered: 2 of 3 items moved; now first:"),
        "{}",
        reply.effects
    );
    assert_eq!(
        lines[13], "… 1 more change (1 text): deskref snap",
        "{}",
        reply.effects
    );
}

#[test]
fn churning_background_controls_print_only_in_the_churn_line() {
    let app = crate::AppId {
        pid: 1,
        bundle_id: None,
        name: "Editor".into(),
        started_ms: 1,
    };
    let mut progress = control(30, "Progress");
    let Item::Control(control) = &mut progress else {
        unreachable!()
    };
    control.value = Some("10%".into());
    let before = model(&app, 7, vec![window(10, WindowKind::Window, "Old", vec![])]);
    let after = model(
        &app,
        8,
        vec![window(10, WindowKind::Window, "Old", vec![progress])],
    );
    let changes = ChangeSet {
        from: 7,
        to: 8,
        records: vec![Change::Value {
            id: NodeId(30),
            old: Some("0%".into()),
            new: Some("10%".into()),
        }],
        churn: vec![NodeId(30)],
        overflow: false,
    };
    let outcome = ActionOutcome {
        target: NodeId(12),
        delivery: Delivery::Delivered,
        settle: Settle::Quiet { ms: 1 },
        changes: changes.clone(),
        model: None,
        readback: None,
    };
    let mut session = MemorySessionState::new();
    let reply = render(
        &mut session,
        &app,
        vec![outcome],
        &EngineAction::Click {
            count: 1,
            button: PointerButton::Left,
        },
        Picture {
            before: Some(&before),
            observation: Ok(Observation {
                model: after.clone(),
                changes: Some(ChangesSince::Changes(changes.clone())),
            }),
            fallback_changes: Some(&changes),
            implicit_type: false,
        },
    );
    assert_eq!(
        reply.effects,
        "~ also changing on its own: 1 place (not listed)\n"
    );
}

#[test]
fn identical_removed_and_added_controls_print_as_two_records_not_a_move() {
    let app = crate::AppId {
        pid: 1,
        bundle_id: None,
        name: "Editor".into(),
        started_ms: 1,
    };
    let old = control(21, "Same");
    let new = control(22, "Same");
    let before = model(
        &app,
        7,
        vec![window(10, WindowKind::Window, "Report", vec![old.clone()])],
    );
    let after = model(
        &app,
        8,
        vec![window(10, WindowKind::Window, "Report", vec![new.clone()])],
    );
    let changes = ChangeSet {
        from: 7,
        to: 8,
        records: vec![
            Change::Removed {
                id: NodeId(21),
                item: old,
            },
            Change::Added {
                parent: NodeId(110),
                after: None,
                item: new,
            },
        ],
        churn: vec![],
        overflow: false,
    };
    let outcome = ActionOutcome {
        target: NodeId(12),
        delivery: Delivery::Delivered,
        settle: Settle::Quiet { ms: 1 },
        changes: changes.clone(),
        model: None,
        readback: None,
    };
    let mut session = MemorySessionState::new();
    session.number(&RefOwner {
        app: app.clone(),
        id: NodeId(21),
    });
    let reply = render(
        &mut session,
        &app,
        vec![outcome],
        &EngineAction::Click {
            count: 1,
            button: PointerButton::Left,
        },
        Picture {
            before: Some(&before),
            observation: Ok(Observation {
                model: after.clone(),
                changes: Some(ChangesSince::Changes(changes.clone())),
            }),
            fallback_changes: Some(&changes),
            implicit_type: false,
        },
    );
    assert!(
        reply.effects.contains("- [e1 button Same]\n"),
        "{}",
        reply.effects
    );
    assert!(
        reply.effects.contains("+ [e2 button Same]\n"),
        "{}",
        reply.effects
    );
    assert!(!reply.effects.contains("~ moved"), "{}", reply.effects);
}
