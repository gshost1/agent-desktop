use crate::{
    ActionOutcome, AppModel, Block, BlockKind, Change, ChangeSet, Control, ControlState, Delivery,
    EngineAction, Item, MemorySessionState, NodeId, PointerButton, RoleWord, Settle, StableKey,
    WindowKind, WindowModel,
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
            after: Some(&after),
            changes: &changes,
            full: Some("too many changes: full view"),
            quit: false,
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
