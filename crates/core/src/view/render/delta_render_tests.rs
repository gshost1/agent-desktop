use crate::{
    AppId, AppModel, Block, BlockKind, Change, ChangeSet, Control, ControlState, Item,
    MemorySessionState, NodeId, RoleWord, StableKey, TextItem, Truncation, WindowKind, WindowModel,
};

use super::super::{delta::Delta, delta_model::DeltaModel, numbers::Numbers};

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

fn text(id: u64, text: &str) -> Item {
    Item::Text(TextItem {
        id: NodeId(id),
        text: text.into(),
    })
}

fn block(id: u64, kind: BlockKind, label: &str, items: Vec<Item>) -> Block {
    Block {
        id: NodeId(id),
        kind,
        label: Some(label.into()),
        items,
        rows_below: None,
    }
}

fn model(app: &AppId, version: u64, items: Vec<Item>) -> AppModel {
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
                items,
                rows_below: None,
            },
        }],
        menubar: None,
        focused: None,
        truncated: None,
    }
}

fn render(before: Option<&AppModel>, after: Option<&AppModel>, changes: &ChangeSet) -> String {
    let app = app();
    let session = MemorySessionState::new();
    let mut delta = Delta {
        numbers: Numbers::new(&session, &app),
        before: DeltaModel(before),
        after: DeltaModel(after),
        target: None,
        identities: Vec::new(),
    };
    delta.render(changes)
}

fn cap_records() -> Vec<Change> {
    (0..13)
        .map(|index| Change::Text {
            id: NodeId(300 + index),
            old: format!("a{index}"),
            new: format!("b{index}"),
        })
        .collect()
}

fn changes(records: Vec<Change>, churn: Vec<NodeId>) -> ChangeSet {
    ChangeSet {
        from: 7,
        to: 8,
        records,
        churn,
        overflow: false,
    }
}

#[test]
fn never_counted_delta_lines_print_with_a_full_cap() {
    let app = app();
    for case in [
        "opened menu",
        "closed menu",
        "reorder",
        "hidden changes",
        "churn",
        "truncation",
    ] {
        let mut before = model(&app, 7, vec![control(20, "Save")]);
        let mut after = model(&app, 8, vec![control(20, "Save")]);
        let mut records = cap_records();
        let mut churn = Vec::new();
        let expected = match case {
            "opened menu" => {
                records.push(Change::MenuOpened {
                    menu: block(70, BlockKind::Menu, "File", vec![control(71, "Open")]),
                });
                "opened menu \"File\":"
            }
            "closed menu" => {
                before.menubar = Some(block(70, BlockKind::Menu, "File", vec![]));
                records.push(Change::MenuClosed { id: NodeId(70) });
                "closed menu \"File\""
            }
            "reorder" => {
                let files = block(
                    60,
                    BlockKind::List,
                    "Files",
                    vec![control(21, "One"), control(22, "Two"), control(23, "Three")],
                );
                after.windows[0].body.items.push(Item::Block(files));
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
                "~ list \"Files\" reordered: 2 of 3 items moved; now first:"
            }
            "hidden changes" => {
                let rows = (0..13)
                    .map(|index| text(500 + index, &format!("row {index}")))
                    .collect();
                let files = block(60, BlockKind::List, "Files", rows);
                after.windows[0].body.items.push(Item::Block(files));
                records.push(Change::Text {
                    id: NodeId(512),
                    old: "row 12".into(),
                    new: "row twelve".into(),
                });
                "… 1 change in parts not shown: deskref snap --rows 13-"
            }
            "churn" => {
                records.push(Change::Value {
                    id: NodeId(30),
                    old: Some("0%".into()),
                    new: Some("10%".into()),
                });
                churn.push(NodeId(30));
                "~ also changing on its own: 1 place (not listed)"
            }
            "truncation" => {
                records.push(Change::Truncated {
                    truncated: Some(Truncation {
                        nodes_read: 2400,
                        reason: "budget".into(),
                    }),
                });
                "not read: part of the app past the engine budget (2,400 nodes read)"
            }
            _ => unreachable!(),
        };
        let text = render(Some(&before), Some(&after), &changes(records, churn));
        for index in 0..12 {
            assert!(
                text.contains(&format!("~ \"a{index}\" -> \"b{index}\"")),
                "{case} lost capped line {index}: {text}"
            );
        }
        assert!(
            !text.contains("~ \"a12\" -> \"b12\""),
            "{case} printed the first change past the cap: {text}"
        );
        assert!(
            text.contains(expected),
            "{case} missing outside-cap line: {text}"
        );
        assert!(
            text.contains("… 1 more change (1 text): deskref snap"),
            "{case} changed the omitted counts: {text}"
        );
    }
}

#[test]
fn block_meta_kind_and_unloaded_rows_changes_print_lines() {
    let app = app();
    for (before_kind, before_rows, new_kind, new_rows, word, visible) in [
        (BlockKind::Group, None, BlockKind::List, None, "list", true),
        (
            BlockKind::List,
            Some(4),
            BlockKind::List,
            Some(9),
            "list",
            true,
        ),
        (
            BlockKind::Table,
            Some(4),
            BlockKind::Table,
            Some(4),
            "table",
            false,
        ),
    ] {
        let mut before = model(&app, 7, vec![]);
        let mut before_block = block(60, before_kind, "Files", vec![]);
        before_block.rows_below = before_rows;
        before.windows[0].body.items.push(Item::Block(before_block));
        let after = model(&app, 8, vec![]);
        let record = Change::BlockMeta {
            id: NodeId(60),
            kind: new_kind,
            label: Some("Files".into()),
            rows_below: new_rows,
        };
        let text = render(Some(&before), Some(&after), &changes(vec![record], vec![]));
        if visible {
            assert!(text.starts_with(&format!("~ {word} \"Files\"")), "{text}");
        } else {
            assert_eq!(text, "no visible page change\n");
        }
    }
}
