use crate::{
    AppId, AppModel, Block, BlockKind, Change, ChangeSet, ChangesSince, Control, ControlState,
    Item, MemorySessionState, NodeId, Observation, RoleWord, SessionState, StableKey, WindowKind,
    WindowModel,
};

use super::{PipelineInput, TailMode, render_tail};

fn app() -> AppId {
    AppId {
        pid: 1,
        name: "Editor".into(),
        bundle_id: None,
        started_ms: 1,
    }
}

fn control(id: u64, name: &str) -> Item {
    Item::Control(Control {
        id: NodeId(id),
        stable: StableKey {
            key: format!("key-{id}"),
            ambiguous: false,
        },
        name: name.into(),
        role: RoleWord::Button,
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

fn block(id: u64, label: &str, items: Vec<Item>) -> Block {
    Block {
        id: NodeId(id),
        kind: BlockKind::Menu,
        label: Some(label.into()),
        items,
        rows_below: None,
    }
}

fn model(app: &AppId, version: u64, menubar: Option<Block>) -> AppModel {
    AppModel {
        app: app.clone(),
        version,
        windows: vec![WindowModel {
            id: NodeId(10),
            kind: WindowKind::Window,
            title: "Window".into(),
            on_screen: true,
            body: Block {
                id: NodeId(11),
                kind: BlockKind::Group,
                label: None,
                items: vec![control(20, "Save")],
                rows_below: None,
            },
        }],
        menubar,
        focused: None,
        truncated: None,
    }
}

fn observed(model: AppModel, changes: ChangeSet) -> Result<Observation, crate::EngineError> {
    Ok(Observation {
        model,
        changes: Some(ChangesSince::Changes(changes)),
    })
}

fn render(
    session: &mut MemorySessionState,
    app: &AppId,
    observation: Result<Observation, crate::EngineError>,
    target: Option<NodeId>,
) -> String {
    render_tail(
        session,
        PipelineInput {
            app,
            mode: TailMode::Delta {
                empty_line: Some("no visible page change\n"),
                allow_first_look: true,
            },
            observation,
            live_before: None,
            fallback_changes: None,
            authoritative_changes: None,
            target,
            delivered: true,
            options: Default::default(),
            notes: &[],
        },
    )
    .effects
}

#[test]
fn churn_counts_only_distinct_folded_places() {
    let app = app();
    let before = model(&app, 7, None);
    let after = model(&app, 8, None);
    let changes = ChangeSet {
        from: 7,
        to: 8,
        records: vec![
            Change::Value {
                id: NodeId(20),
                old: None,
                new: Some("target".into()),
            },
            Change::States {
                id: NodeId(20),
                added: vec!["checked".into()],
                removed: vec![],
            },
            Change::Value {
                id: NodeId(30),
                old: None,
                new: Some("one".into()),
            },
            Change::States {
                id: NodeId(30),
                added: vec!["focused".into()],
                removed: vec![],
            },
            Change::MenuOpened {
                menu: block(40, "Edit", vec![]),
            },
        ],
        churn: vec![NodeId(10), NodeId(20), NodeId(30), NodeId(40)],
        overflow: false,
    };
    let mut session = MemorySessionState::new();
    session.record_view(&before);
    let text = render(
        &mut session,
        &app,
        observed(after.clone(), changes),
        Some(NodeId(20)),
    );
    assert!(
        text.contains("~ also changing on its own: 1 place (not listed)"),
        "{text}"
    );

    let changes = ChangeSet {
        from: 7,
        to: 8,
        records: vec![Change::Value {
            id: NodeId(20),
            old: None,
            new: Some("target".into()),
        }],
        churn: vec![NodeId(10), NodeId(20)],
        overflow: false,
    };
    let mut session = MemorySessionState::new();
    session.record_view(&before);
    let text = render(
        &mut session,
        &app,
        observed(after, changes),
        Some(NodeId(20)),
    );
    assert_eq!(text, "no visible page change\n");
}

#[test]
fn lifecycle_order_preserves_changeset_menu_swap() {
    let app = app();
    let before = model(&app, 7, Some(block(60, "File", vec![])));
    let after = model(&app, 8, Some(block(61, "Edit", vec![])));
    let records = vec![
        Change::MenuClosed { id: NodeId(60) },
        Change::MenuOpened {
            menu: block(61, "Edit", vec![]),
        },
    ];
    for overflow in [false, true] {
        let changes = ChangeSet {
            from: 7,
            to: 8,
            records: records.clone(),
            churn: vec![],
            overflow,
        };
        let mut session = MemorySessionState::new();
        session.record_view(&before);
        let text = render(&mut session, &app, observed(after.clone(), changes), None);
        let closed = text
            .find("closed menu \"File\"")
            .unwrap_or_else(|| text.find("closed menu").unwrap());
        let opened = text.find("opened menu \"Edit\":").unwrap();
        assert!(closed < opened, "overflow={overflow}: {text}");
    }
}
