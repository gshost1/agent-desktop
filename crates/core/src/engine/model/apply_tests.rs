use crate::engine::model::model_test_support::{
    app_model, block_item, control_item, text_item, window_model,
};
use crate::engine::model::{ApplyError, apply, check_net};
use crate::{BlockKind, Change, NodeId, RoleWord};

#[test]
fn apply_updates_text_block_meta_and_stamps_version() {
    let old = app_model(
        1,
        vec![window_model(
            1,
            "Main",
            vec![block_item(
                2,
                BlockKind::Group,
                None,
                vec![text_item(3, "before")],
            )],
        )],
    );
    let records = vec![
        Change::BlockMeta {
            id: NodeId(2),
            kind: BlockKind::Toolbar,
            label: Some("Bar".to_string()),
            rows_below: None,
        },
        Change::Text {
            id: NodeId(3),
            old: "before".to_string(),
            new: "after".to_string(),
        },
    ];
    let updated = apply(&old, &records, 9).expect("apply succeeds");
    assert_eq!(updated.version, 9);
    assert_eq!(
        updated.windows[0].body.items[0],
        block_item(
            2,
            BlockKind::Toolbar,
            Some("Bar"),
            vec![text_item(3, "after")]
        )
    );
}

#[test]
fn apply_rejects_unknown_ids_with_record_index() {
    let model = app_model(1, vec![window_model(1, "Main", vec![text_item(2, "hi")])]);

    let err: ApplyError = apply(&model, &[Change::WindowClosed { id: NodeId(99) }], 2)
        .expect_err("unknown window must fail");
    assert_eq!(err.index, 0);
    assert!(!err.to_string().is_empty());

    let err = apply(
        &model,
        &[
            Change::Text {
                id: NodeId(2),
                old: "hi".to_string(),
                new: "bye".to_string(),
            },
            Change::Moved {
                id: NodeId(77),
                parent: NodeId(1),
                after: None,
            },
        ],
        2,
    )
    .expect_err("unknown moved id must fail");
    assert_eq!(err.index, 1);

    let err = apply(
        &model,
        &[Change::Added {
            parent: NodeId(1),
            after: Some(NodeId(88)),
            item: text_item(3, "x"),
        }],
        2,
    )
    .expect_err("unknown sibling after must fail");
    assert_eq!(err.index, 0);

    let err = apply(
        &model,
        &[Change::Focus {
            from: None,
            to: Some(NodeId(404)),
        }],
        2,
    )
    .expect_err("unknown focus target must fail");
    assert_eq!(err.index, 0);
}

#[test]
fn apply_rejects_mismatched_old_values_and_removed_items() {
    let model = app_model(
        1,
        vec![window_model(
            1,
            "Actual",
            vec![
                text_item(2, "hello"),
                control_item(3, RoleWord::Button, "Go"),
            ],
        )],
    );

    let err = apply(
        &model,
        &[Change::Title {
            window: NodeId(1),
            old: "Wrong".to_string(),
            new: "Next".to_string(),
        }],
        2,
    )
    .expect_err("title mismatch");
    assert_eq!(err.index, 0);

    let err = apply(
        &model,
        &[Change::Text {
            id: NodeId(2),
            old: "wrong".to_string(),
            new: "next".to_string(),
        }],
        2,
    )
    .expect_err("text mismatch");
    assert_eq!(err.index, 0);

    let err = apply(
        &model,
        &[Change::Removed {
            id: NodeId(2),
            item: text_item(2, "stale"),
        }],
        2,
    )
    .expect_err("removed payload mismatch");
    assert_eq!(err.index, 0);
}

#[test]
fn check_net_rejects_duplicate_and_conflicting_records() {
    let duplicate_value = vec![
        Change::Value {
            id: NodeId(5),
            old: None,
            new: Some("a".to_string()),
        },
        Change::Value {
            id: NodeId(5),
            old: Some("a".to_string()),
            new: Some("b".to_string()),
        },
    ];
    let err = check_net(&duplicate_value).expect_err("duplicate value");
    assert_eq!(err.index, 1);

    let replaced_and_states = vec![
        Change::Replaced {
            id: NodeId(5),
            item: control_item(5, RoleWord::Button, "OK"),
        },
        Change::States {
            id: NodeId(5),
            added: vec!["disabled".to_string()],
            removed: Vec::new(),
        },
    ];
    let err = check_net(&replaced_and_states).expect_err("replaced plus states");
    assert_eq!(err.index, 1);
}
