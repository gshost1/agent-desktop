use crate::engine::model::diff;
use crate::engine::model::model_test_support::{app_model, block_item, text_item, window_model};
use crate::{Block, BlockKind, Change, Item, NodeId};

fn table(rows_below: Option<u32>, items: Vec<Item>) -> Item {
    Item::Block(Block {
        id: NodeId(10),
        kind: BlockKind::Table,
        label: Some("Files".into()),
        items,
        rows_below,
    })
}

fn read_rows() -> Vec<Item> {
    vec![block_item(
        11,
        BlockKind::Row,
        None,
        vec![text_item(12, "Row 1")],
    )]
}

fn models() -> (crate::AppModel, crate::AppModel) {
    let before = app_model(
        1,
        vec![window_model(1, "Main", vec![table(None, read_rows())])],
    );
    let after = app_model(
        2,
        vec![window_model(1, "Main", vec![table(Some(1), vec![])])],
    );
    (before, after)
}

#[test]
fn rows_unread_after_a_read_reports_no_removed_rows() {
    let (before, after) = models();

    let records = diff(&before, &after);

    assert!(
        !records
            .iter()
            .any(|record| matches!(record, Change::Removed { .. })),
        "records: {records:?}"
    );
}

#[test]
fn rows_read_after_a_rows_unread_read_reports_no_added_rows() {
    let (before, after) = models();

    let records = diff(&after, &before);

    assert!(
        !records
            .iter()
            .any(|record| matches!(record, Change::Added { .. })),
        "records: {records:?}"
    );
}

#[test]
fn rows_unread_still_reports_the_container_row_count() {
    let (before, after) = models();

    let records = diff(&before, &after);

    assert!(
        records.iter().any(|record| matches!(
            record,
            Change::BlockMeta {
                id: NodeId(10),
                rows_below: Some(1),
                ..
            }
        )),
        "records: {records:?}"
    );
}
