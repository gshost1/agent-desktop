use crate::{
    AppId, AppModel, Block, BlockKind, Change, ChangeSet, ChangesSince, Control, ControlState,
    Item, MemorySessionState, NodeId, Observation, RefNumber, RoleWord, SessionState, StableKey,
    WindowKind, WindowModel,
};

use super::{ActionContext, ChangeContext, PipelineInput, TailMode, render_tail};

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
    render_with_authoritative(session, app, observation, target, None)
}

fn render_with_authoritative(
    session: &mut MemorySessionState,
    app: &AppId,
    observation: Result<Observation, crate::EngineError>,
    target: Option<NodeId>,
    authoritative: Option<&ChangeSet>,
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
            changes: ChangeContext {
                live_before: None,
                fallback_changes: None,
                authoritative_changes: authoritative,
            },
            action: ActionContext {
                target,
                delivered: true,
            },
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
fn a_removed_control_is_numbered_at_first_print_and_keeps_its_stale_identity() {
    let app = app();
    let before = model(&app, 7, None);
    let mut after = model(&app, 8, None);
    after.windows[0].body.items.clear();
    let removed = before.windows[0].body.items[0].clone();
    let changes = ChangeSet {
        from: 7,
        to: 8,
        records: vec![Change::Removed {
            id: NodeId(20),
            item: removed,
        }],
        churn: vec![],
        overflow: false,
    };
    let mut session = MemorySessionState::new();
    session.record_view(&before);
    let text = render(&mut session, &app, observed(after, changes), None);
    assert_eq!(text, "- [e1 button Save]\n");
    let owner = session.owner(RefNumber(1)).unwrap();
    assert_eq!(owner.id, NodeId(20));
    assert_eq!(
        session.ref_identity(RefNumber(1)).as_deref(),
        Some("[e1 button Save]")
    );
}

#[test]
fn background_churn_prints_outside_a_full_delta_cap() {
    let app = app();
    let before = model(&app, 7, None);
    let after = model(&app, 8, None);
    let mut records: Vec<_> = (0..12)
        .map(|index| Change::Text {
            id: NodeId(300 + index),
            old: format!("a{index}"),
            new: format!("b{index}"),
        })
        .collect();
    records.push(Change::Value {
        id: NodeId(30),
        old: Some("0%".into()),
        new: Some("10%".into()),
    });
    let changes = ChangeSet {
        from: 7,
        to: 8,
        records,
        churn: vec![NodeId(30)],
        overflow: false,
    };
    let mut session = MemorySessionState::new();
    session.record_view(&before);
    let text = render(&mut session, &app, observed(after, changes), None);
    let lines: Vec<_> = text.lines().collect();
    assert_eq!(lines.len(), 13, "{text}");
    assert_eq!(
        lines[12], "~ also changing on its own: 1 place (not listed)",
        "{text}"
    );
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

#[test]
fn an_authoritative_delta_without_its_outcome_model_falls_back_to_a_full_view() {
    let app = app();
    let after = model(&app, 9, None);
    let changes = ChangeSet {
        from: 7,
        to: 8,
        records: vec![
            Change::MenuOpened {
                menu: block(40, "Edit", vec![]),
            },
            Change::Value {
                id: NodeId(20),
                old: None,
                new: Some("changed".into()),
            },
        ],
        churn: vec![],
        overflow: false,
    };
    let empty = ChangeSet {
        from: 7,
        to: 9,
        records: vec![],
        churn: vec![],
        overflow: false,
    };
    let mut session = MemorySessionState::new();
    let text = render_with_authoritative(
        &mut session,
        &app,
        observed(after, empty),
        None,
        Some(&changes),
    );
    let opened = text.find("opened menu \"Edit\":").unwrap();
    let reason = text.find("page changed: full view").unwrap();
    assert!(opened < reason, "{text}");
    assert!(text.contains("[e1 button Save]"), "{text}");
    assert!(!text.contains("no visible page change"), "{text}");
}

#[test]
fn a_replacement_was_token_does_not_overwrite_the_stale_identity() {
    let app = app();
    let mut before = model(&app, 7, None);
    before.windows[0].body.items[0] = control(20, "Follow");
    let mut after = model(&app, 8, None);
    after.windows[0].body.items[0] = control(20, "Following");
    let changes = ChangeSet {
        from: 7,
        to: 8,
        records: vec![Change::Replaced {
            id: NodeId(20),
            item: control(20, "Following"),
        }],
        churn: vec![],
        overflow: false,
    };
    let mut session = MemorySessionState::new();
    session.record_view(&before);
    let text = render(&mut session, &app, observed(after, changes), None);
    assert!(
        text.contains("~ [e1 button Following] was [e1 button Follow]"),
        "{text}"
    );
    assert_eq!(
        session.ref_identity(RefNumber(1)).as_deref(),
        Some("[e1 button Following]")
    );
}

fn struct_field_count(source: &str, name: &str) -> usize {
    let start = source.find(&format!("struct {name}")).unwrap();
    let body = &source[start..];
    let end = body
        .find(
            "
}
",
        )
        .unwrap();
    body[..end]
        .lines()
        .filter(|line| line.starts_with("    pub"))
        .count()
}

#[test]
fn split_render_input_structs_respect_the_field_budget() {
    let pipeline = include_str!("pipeline.rs");
    assert_eq!(struct_field_count(pipeline, "PipelineInput"), 7);
    assert_eq!(struct_field_count(pipeline, "ChangeContext"), 3);
    assert_eq!(struct_field_count(pipeline, "ActionContext"), 2);
    let fake_system = include_str!("../../engine/legacy/fake_system.rs");
    assert_eq!(struct_field_count(fake_system, "FakeSystemEffects"), 3);
    assert_eq!(struct_field_count(fake_system, "FakeKeyEffects"), 4);
    assert_eq!(struct_field_count(fake_system, "FakeLaunchEffects"), 3);
}
