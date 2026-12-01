use crate::{AppModel, Block, BlockKind, Item, MemorySessionState, NodeId};

use super::{
    Options, render,
    tests::{model, text},
};

fn output(model: &AppModel, options: Options) -> String {
    render(model, &mut MemorySessionState::new(), &[], options).0
}

fn block(id: u64, kind: BlockKind, items: Vec<Item>, rows_below: Option<u32>) -> Item {
    Item::Block(Block {
        id: NodeId(id),
        kind,
        label: None,
        items,
        rows_below,
    })
}

fn rows(first: u32, last: Option<u32>) -> Options {
    Options {
        rows: Some((first, last)),
        ..Options::default()
    }
}

#[test]
fn an_outline_inside_a_list_row_prints_whole_under_the_outer_rows_window() {
    let nested = block(
        12,
        BlockKind::Outline,
        vec![text(3, "x1"), text(4, "x2"), text(5, "x3")],
        None,
    );
    let row = block(11, BlockKind::Row, vec![text(2, "A"), nested], None);
    let list = block(10, BlockKind::List, vec![row, text(6, "B")], None);
    let view = output(&model(vec![list]), rows(1, Some(1)));
    assert!(
        view.contains(
            "- A\n  - x1\n  - x2\n  - x3\n… 1 more item (2 in all): deskref snap --rows 2-"
        ),
        "{view}"
    );
    assert!(!view.contains("  … "), "{view}");
}

#[test]
fn a_list_in_an_outline_prints_after_the_row_before_it_and_in_its_window() {
    let mut items: Vec<Item> = (1..=13).map(|i| text(100 + i, &format!("r{i}"))).collect();
    items.push(block(20, BlockKind::List, vec![text(21, "x")], None));
    let model = model(vec![block(10, BlockKind::Outline, items, None)]);
    let first = output(&model, Options::default());
    assert!(!first.contains("- x"), "{first}");
    assert!(
        first.contains("- r12\n… 1 more item (13 in all): deskref snap --rows 13-"),
        "{first}"
    );
    let last = output(&model, rows(13, None));
    assert!(last.contains("- r13\n  1 item:\n  - x\n"), "{last}");
}

#[test]
fn an_unloaded_marker_prints_only_after_its_groups_last_loaded_row() {
    let children = (1..=15).map(|i| text(20 + i, &i.to_string())).collect();
    let nested = block(11, BlockKind::Outline, children, Some(40));
    let model = model(vec![block(
        10,
        BlockKind::Outline,
        vec![text(2, "A"), nested],
        None,
    )]);
    let first = output(&model, Options::default());
    assert!(!first.contains("40 more items below"), "{first}");
    let start = output(&model, rows(1, Some(1)));
    assert!(!start.contains("more items below"), "{start}");
    let last = output(&model, rows(13, None));
    assert!(last.contains("  - 15\n  … 40 more items below"), "{last}");
}

#[test]
fn a_long_collection_nested_in_a_row_keeps_its_cap_and_points_at_snap_all() {
    let children = (1..=15).map(|i| text(20 + i, &format!("x{i}"))).collect();
    let nested = block(12, BlockKind::Outline, children, None);
    let row = block(11, BlockKind::Row, vec![text(2, "A"), nested], None);
    let list = block(10, BlockKind::List, vec![row, text(6, "B")], None);
    let view = output(&model(vec![list]), rows(1, Some(1)));
    assert!(
        view.contains("  - x12\n  … 3 more items (15 in all): deskref snap --all\n"),
        "{view}"
    );
    assert!(!view.contains("--rows 13-"), "{view}");
}

#[test]
fn a_list_in_a_nested_group_follows_its_own_previous_row_once() {
    let mut children: Vec<Item> = (1..=13).map(|i| text(100 + i, &format!("c{i}"))).collect();
    children.push(block(30, BlockKind::List, vec![text(31, "x")], None));
    let nested = block(11, BlockKind::Outline, children, None);
    let model = model(vec![block(
        10,
        BlockKind::Outline,
        vec![text(2, "P"), nested],
        None,
    )]);
    let first = output(&model, Options::default());
    assert!(!first.contains("- x"), "{first}");
    let last = output(&model, rows(13, None));
    assert!(last.contains("  - c13\n    1 item:\n    - x\n"), "{last}");
    assert_eq!(last.matches("- x").count(), 1, "{last}");
}

#[test]
fn an_empty_unloaded_group_follows_the_last_row_before_it() {
    let children = (1..=13).map(|i| text(100 + i, &format!("c{i}"))).collect();
    let loaded = block(11, BlockKind::Outline, children, None);
    let empty = block(12, BlockKind::Outline, Vec::new(), Some(5));
    let model = model(vec![block(
        10,
        BlockKind::Outline,
        vec![text(2, "P"), loaded, empty],
        None,
    )]);
    let first = output(&model, Options::default());
    assert!(!first.contains("5 more items below"), "{first}");
    let last = output(&model, rows(13, None));
    assert_eq!(last.matches("5 more items below").count(), 1, "{last}");
}

#[test]
fn a_list_after_a_nested_group_in_the_same_row_follows_that_groups_rows() {
    let mut items: Vec<Item> = (1..=12).map(|i| text(100 + i, &format!("P{i}"))).collect();
    let group = block(
        20,
        BlockKind::Outline,
        vec![text(21, "g1"), text(22, "g2"), text(23, "g3")],
        None,
    );
    let list = block(30, BlockKind::List, vec![text(31, "x")], None);
    items.push(block(40, BlockKind::Row, vec![group, list], None));
    let model = model(vec![block(10, BlockKind::Outline, items, None)]);
    let first = output(&model, Options::default());
    assert!(!first.contains("- x"), "{first}");
    let last = output(&model, rows(13, None));
    assert!(last.contains("  - g3\n  1 item:\n  - x\n"), "{last}");
}
