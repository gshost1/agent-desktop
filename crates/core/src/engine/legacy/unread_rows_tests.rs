use super::preserve;
use crate::engine::model::model_test_support::{app_model, block_item, text_item, window_model};
use crate::{BlockKind, NodeId};

#[test]
fn a_rowless_read_carries_the_rows_the_previous_model_read() {
    let rows = vec![block_item(
        11,
        BlockKind::Row,
        None,
        vec![text_item(12, "Row 1")],
    )];
    let before = app_model(
        1,
        vec![window_model(
            1,
            "Main",
            vec![block_item(
                10,
                BlockKind::Table,
                Some("Files"),
                rows.clone(),
            )],
        )],
    );
    let mut after = app_model(
        2,
        vec![window_model(
            1,
            "Main",
            vec![crate::Item::Block(crate::Block {
                id: NodeId(10),
                kind: BlockKind::Table,
                label: Some("Files".into()),
                items: Vec::new(),
                rows_below: Some(1),
            })],
        )],
    );

    let preserved = preserve(&before, &mut after);

    let crate::Item::Block(table) = &after.windows[0].body.items[0] else {
        panic!("table preserved");
    };
    assert_eq!(table.items, rows);
    assert_eq!(table.rows_below, Some(1));
    assert!(preserved.contains(&NodeId(11)));
    assert!(preserved.contains(&NodeId(12)));
}

#[test]
fn carried_rows_keep_the_unread_row_count_the_read_reports() {
    let rows = vec![
        block_item(11, BlockKind::Row, None, vec![]),
        block_item(12, BlockKind::Row, None, vec![]),
    ];
    let before = app_model(
        1,
        vec![window_model(
            1,
            "Main",
            vec![block_item(10, BlockKind::Table, None, rows)],
        )],
    );
    let mut after = app_model(
        2,
        vec![window_model(
            1,
            "Main",
            vec![crate::Item::Block(crate::Block {
                id: NodeId(10),
                kind: BlockKind::Table,
                label: None,
                items: Vec::new(),
                rows_below: Some(5),
            })],
        )],
    );

    preserve(&before, &mut after);

    let crate::Item::Block(table) = &after.windows[0].body.items[0] else {
        panic!("table preserved");
    };
    assert_eq!(table.rows_below, Some(5));
}
