use crate::engine::model::model_test_support::{
    app_model, block_item, control_item, text_item, window_model,
};
use crate::engine::model::{apply, diff};
use crate::{BlockKind, Change, Item, NodeId, RoleWord, Truncation, WindowKind};

#[test]
fn identical_models_produce_empty_diff() {
    let model = app_model(
        1,
        vec![window_model(
            1,
            "Main",
            vec![
                control_item(2, RoleWord::Button, "Save"),
                text_item(3, "Ready"),
            ],
        )],
    );
    assert!(diff(&model, &model).is_empty());
}

#[test]
fn window_lifecycle_meta_title_truncated_and_menu_window_order() {
    let old = app_model(
        1,
        vec![
            window_model(1, "Untitled", vec![]),
            window_model(2, "Old", vec![]),
        ],
    );

    let mut menu_window = window_model(
        3,
        "Context",
        vec![control_item(30, RoleWord::Menuitem, "Copy")],
    );
    menu_window.kind = WindowKind::Menu;

    let mut edited = window_model(1, "Saved.txt", vec![]);
    edited.kind = WindowKind::Dialog;
    edited.on_screen = false;

    let mut new = app_model(2, vec![menu_window, edited]);
    new.truncated = Some(Truncation {
        nodes_read: 5,
        reason: "budget".to_string(),
    });

    let records = diff(&old, &new);
    assert!(
        matches!(&records[0], Change::WindowOpened { window } if window.id == NodeId(3) && window.kind == WindowKind::Menu)
    );
    assert!(matches!(&records[1], Change::WindowClosed { id } if *id == NodeId(2)));
    assert!(matches!(
        &records[2],
        Change::WindowMeta {
            id: NodeId(1),
            kind: WindowKind::Dialog,
            on_screen: false
        }
    ));
    assert!(matches!(
        &records[3],
        Change::Title {
            window: NodeId(1),
            old,
            new
        } if old == "Untitled" && new == "Saved.txt"
    ));
    assert!(matches!(
        &records[4],
        Change::Truncated { truncated: Some(_) }
    ));
    assert!(
        !records
            .iter()
            .any(|r| matches!(r, Change::MenuOpened { .. } | Change::MenuClosed { .. }))
    );
    assert_eq!(apply(&old, &records, 2).expect("apply"), new);
}

#[test]
fn minimal_moves_keep_longest_increasing_subsequence_fixed() {
    let old = app_model(
        1,
        vec![window_model(
            1,
            "List",
            vec![
                control_item(10, RoleWord::Button, "A"),
                control_item(11, RoleWord::Button, "B"),
                control_item(12, RoleWord::Button, "C"),
                control_item(13, RoleWord::Button, "D"),
            ],
        )],
    );
    let new = app_model(
        2,
        vec![window_model(
            1,
            "List",
            vec![
                control_item(13, RoleWord::Button, "D"),
                control_item(10, RoleWord::Button, "A"),
                control_item(11, RoleWord::Button, "B"),
                control_item(12, RoleWord::Button, "C"),
            ],
        )],
    );
    let records = diff(&old, &new);
    assert_eq!(
        records,
        vec![Change::Moved {
            id: NodeId(13),
            parent: NodeId(1),
            after: None,
        }]
    );
    assert_eq!(apply(&old, &records, 2).expect("apply"), new);
}

#[test]
fn control_value_states_and_replaced_rules() {
    let mut old_btn = control_item(10, RoleWord::Textbox, "Name");
    if let Item::Control(ref mut c) = old_btn {
        c.value = Some("a".to_string());
        c.state.states = vec!["enabled".to_string(), "focused".to_string()];
    }
    let mut new_btn = control_item(10, RoleWord::Textbox, "Name");
    if let Item::Control(ref mut c) = new_btn {
        c.value = Some("ab".to_string());
        c.state.states = vec!["enabled".to_string(), "required".to_string()];
    }

    let old = app_model(1, vec![window_model(1, "Form", vec![old_btn.clone()])]);
    let new = app_model(2, vec![window_model(1, "Form", vec![new_btn])]);
    let records = diff(&old, &new);
    assert_eq!(
        records,
        vec![
            Change::Value {
                id: NodeId(10),
                old: Some("a".to_string()),
                new: Some("ab".to_string()),
            },
            Change::States {
                id: NodeId(10),
                added: vec!["required".to_string()],
                removed: vec!["focused".to_string()],
            },
        ]
    );
    assert_eq!(apply(&old, &records, 2).expect("apply"), new);

    let mut renamed = old_btn;
    if let Item::Control(ref mut c) = renamed {
        c.name = "Full Name".to_string();
        c.value = Some("changed".to_string());
    }
    let renamed_model = app_model(3, vec![window_model(1, "Form", vec![renamed])]);
    let replaced = diff(&old, &renamed_model);
    assert_eq!(replaced.len(), 1);
    assert!(matches!(
        &replaced[0],
        Change::Replaced { id: NodeId(10), .. }
    ));
    assert_eq!(apply(&old, &replaced, 3).expect("apply"), renamed_model);
}

#[test]
fn variant_change_and_elision_flip_round_trip_cleanly() {
    let old = app_model(
        1,
        vec![window_model(
            1,
            "Main",
            vec![
                control_item(10, RoleWord::Button, "Switch"),
                block_item(
                    20,
                    BlockKind::Group,
                    None,
                    vec![
                        control_item(21, RoleWord::Button, "Keep"),
                        text_item(22, "Drop"),
                    ],
                ),
            ],
        )],
    );
    let new = app_model(
        2,
        vec![window_model(
            1,
            "Main",
            vec![
                block_item(
                    10,
                    BlockKind::Toolbar,
                    Some("Tools"),
                    vec![text_item(30, "New")],
                ),
                control_item(21, RoleWord::Button, "Keep"),
            ],
        )],
    );
    let records = diff(&old, &new);
    assert!(records.iter().any(|r| matches!(r, Change::Added { .. })));
    assert!(
        records
            .iter()
            .any(|r| matches!(r, Change::Moved { id: NodeId(21), .. }))
    );
    assert!(
        records
            .iter()
            .any(|r| matches!(r, Change::Removed { id: NodeId(20), .. }))
    );
    assert!(
        records
            .iter()
            .any(|r| matches!(r, Change::Removed { id: NodeId(10), .. }))
    );
    assert_eq!(apply(&old, &records, 2).expect("apply"), new);
}

#[test]
fn focus_change_is_emitted_last() {
    let mut old = app_model(
        1,
        vec![window_model(
            1,
            "Main",
            vec![
                control_item(10, RoleWord::Button, "A"),
                control_item(11, RoleWord::Button, "B"),
            ],
        )],
    );
    old.focused = Some(NodeId(10));

    let mut new = old.clone();
    new.version = 2;
    new.windows[0].title = "Updated".to_string();
    new.focused = Some(NodeId(11));

    let records = diff(&old, &new);
    assert_eq!(
        records.last(),
        Some(&Change::Focus {
            from: Some(NodeId(10)),
            to: Some(NodeId(11)),
        })
    );
    assert_eq!(apply(&old, &records, 2).expect("apply"), new);
}

#[test]
fn rebound_flag_flip_emits_replaced_and_applies_cleanly() {
    let mut old_btn = control_item(10, RoleWord::Button, "Save");
    if let Item::Control(ref mut c) = old_btn {
        c.rebound = true;
    }
    let new_btn = control_item(10, RoleWord::Button, "Save");
    let old = app_model(1, vec![window_model(1, "Main", vec![old_btn])]);
    let new = app_model(2, vec![window_model(1, "Main", vec![new_btn])]);
    let records = diff(&old, &new);
    assert!(matches!(records.as_slice(), [Change::Replaced { id, .. }] if *id == NodeId(10)));
    assert_eq!(apply(&old, &records, 2).expect("apply"), new);
}

#[test]
fn menubar_id_change_emits_menu_closed_then_menu_opened_and_applies() {
    let mut old = app_model(1, vec![window_model(1, "Main", vec![])]);
    old.menubar = Some(crate::Block {
        id: NodeId(50),
        kind: BlockKind::Menu,
        label: None,
        items: vec![control_item(51, RoleWord::Menuitem, "File")],
        rows_below: None,
    });

    let mut new = app_model(2, vec![window_model(1, "Main", vec![])]);
    new.menubar = Some(crate::Block {
        id: NodeId(60),
        kind: BlockKind::Menu,
        label: None,
        items: vec![control_item(61, RoleWord::Menuitem, "File")],
        rows_below: None,
    });

    let records = diff(&old, &new);
    assert_eq!(records.len(), 2);
    assert!(matches!(&records[0], Change::MenuClosed { id } if *id == NodeId(50)));
    assert!(matches!(&records[1], Change::MenuOpened { menu } if menu.id == NodeId(60)));
    assert_eq!(apply(&old, &records, 2).expect("apply"), new);
}

#[test]
fn rows_below_only_change_emits_block_meta_and_applies() {
    let old = app_model(
        1,
        vec![window_model(
            1,
            "Main",
            vec![Item::Block(crate::Block {
                id: NodeId(10),
                kind: BlockKind::List,
                label: Some("Items".to_string()),
                items: vec![text_item(11, "Row 1")],
                rows_below: Some(40),
            })],
        )],
    );
    let new = app_model(
        2,
        vec![window_model(
            1,
            "Main",
            vec![Item::Block(crate::Block {
                id: NodeId(10),
                kind: BlockKind::List,
                label: Some("Items".to_string()),
                items: vec![text_item(11, "Row 1")],
                rows_below: Some(15),
            })],
        )],
    );

    let records = diff(&old, &new);
    assert_eq!(
        records,
        vec![Change::BlockMeta {
            id: NodeId(10),
            kind: BlockKind::List,
            label: Some("Items".to_string()),
            rows_below: Some(15),
        }]
    );
    assert_eq!(apply(&old, &records, 2).expect("apply"), new);
}

fn transition_table(rows_below: Option<u32>, items: Vec<Item>) -> Item {
    let mut table = block_item(10, BlockKind::Table, Some("Files"), items);
    if let Item::Block(ref mut block) = table {
        block.rows_below = rows_below;
    }
    table
}
#[test]
fn diff_and_apply_exact_across_rows_below_transitions() {
    let rows = vec![
        block_item(11, BlockKind::Row, None, vec![text_item(12, "Row 1")]),
        block_item(13, BlockKind::Row, None, vec![text_item(14, "Row 2")]),
    ];
    let unread = app_model(
        1,
        vec![window_model(
            1,
            "Main",
            vec![transition_table(Some(2), vec![])],
        )],
    );
    let read = app_model(
        2,
        vec![window_model(1, "Main", vec![transition_table(None, rows)])],
    );

    for (before, after, added) in [(&unread, &read, true), (&read, &unread, false)] {
        let records = diff(before, after);
        assert!(
            records
                .iter()
                .any(|record| matches!(record, Change::BlockMeta { id: NodeId(10), .. })),
            "records: {records:?}"
        );
        assert_eq!(
            records
                .iter()
                .any(|record| matches!(record, Change::Added { .. })),
            added,
            "records: {records:?}"
        );
        assert_eq!(
            records
                .iter()
                .any(|record| matches!(record, Change::Removed { .. })),
            !added,
            "records: {records:?}"
        );
        assert_eq!(apply(before, &records, after.version).unwrap(), *after);
    }
}
