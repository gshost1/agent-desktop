use crate::engine::model::check_order;
use crate::engine::model::model_test_support::{
    app_model, block_item, control_item, text_item, window_model,
};
use crate::{AppModel, BlockKind, Change, NodeId, RoleWord};

fn old_model_with_block() -> AppModel {
    app_model(
        1,
        vec![window_model(
            1,
            "Main",
            vec![
                block_item(3, BlockKind::Group, None, vec![text_item(4, "child")]),
                text_item(5, "other"),
            ],
        )],
    )
}

#[test]
fn placement_after_removed_anchor_after_blocks_removed_is_rejected() {
    let old = old_model_with_block();
    let records = vec![
        Change::Removed {
            id: NodeId(3),
            item: block_item(3, BlockKind::Group, None, vec![text_item(4, "child")]),
        },
        Change::Added {
            parent: NodeId(1),
            after: Some(NodeId(4)),
            item: text_item(6, "new"),
        },
    ];
    let err = check_order(&old, &records).expect_err("placement after removed anchor must fail");
    assert_eq!(err.index, 1);
}

#[test]
fn placement_after_surviving_moved_anchor_is_accepted_in_either_position() {
    let old = old_model_with_block();
    let move_anchor = Change::Moved {
        id: NodeId(4),
        parent: NodeId(1),
        after: None,
    };
    let remove_block = Change::Removed {
        id: NodeId(3),
        item: block_item(3, BlockKind::Group, None, vec![]),
    };
    let move_after = Change::Moved {
        id: NodeId(5),
        parent: NodeId(1),
        after: Some(NodeId(4)),
    };

    assert!(
        check_order(
            &old,
            &[
                move_anchor.clone(),
                remove_block.clone(),
                move_after.clone()
            ]
        )
        .is_ok()
    );
    assert!(check_order(&old, &[move_anchor, move_after, remove_block]).is_ok());
}

#[test]
fn moved_out_of_removed_block_after_its_pruned_removed_is_rejected() {
    let old = old_model_with_block();
    let records = vec![
        Change::Removed {
            id: NodeId(3),
            item: block_item(3, BlockKind::Group, None, vec![]),
        },
        Change::Moved {
            id: NodeId(4),
            parent: NodeId(1),
            after: None,
        },
    ];
    let err = check_order(&old, &records).expect_err("moved after enclosing Removed must fail");
    assert_eq!(err.index, 1);
}

#[test]
fn child_placed_before_parents_added_is_rejected() {
    let old = old_model_with_block();
    let records = vec![
        Change::Added {
            parent: NodeId(10),
            after: None,
            item: text_item(11, "child"),
        },
        Change::Added {
            parent: NodeId(1),
            after: None,
            item: block_item(10, BlockKind::Group, Some("Parent"), vec![]),
        },
    ];
    let err = check_order(&old, &records).expect_err("child before parent Added must fail");
    assert_eq!(err.index, 0);
}

#[test]
fn replaced_plus_text_for_one_id_is_rejected() {
    let old = old_model_with_block();
    let records = vec![
        Change::Replaced {
            id: NodeId(5),
            item: control_item(5, RoleWord::Button, "OK"),
        },
        Change::Text {
            id: NodeId(5),
            old: "a".to_string(),
            new: "b".to_string(),
        },
    ];
    let err = check_order(&old, &records).expect_err("Replaced plus Text must fail");
    assert_eq!(err.index, 1);
}

#[test]
fn menu_opened_before_menu_closed_is_rejected_and_closed_before_opened_is_accepted() {
    let old = old_model_with_block();
    let menu = crate::Block {
        id: NodeId(60),
        kind: BlockKind::Menu,
        label: None,
        items: vec![],
        rows_below: None,
    };
    let wrong = vec![
        Change::MenuOpened { menu: menu.clone() },
        Change::MenuClosed { id: NodeId(50) },
    ];
    let err = check_order(&old, &wrong).expect_err("MenuOpened before MenuClosed must fail");
    assert_eq!(err.index, 1);

    let right = vec![
        Change::MenuClosed { id: NodeId(50) },
        Change::MenuOpened { menu },
    ];
    assert!(check_order(&old, &right).is_ok());
}

#[test]
fn records_inside_a_block_moved_out_before_the_removal_are_not_tied_to_it() {
    let old = app_model(
        1,
        vec![window_model(
            1,
            "Main",
            vec![block_item(
                3,
                BlockKind::Group,
                None,
                vec![block_item(
                    6,
                    BlockKind::List,
                    None,
                    vec![text_item(7, "first"), text_item(8, "second")],
                )],
            )],
        )],
    );
    let records = vec![
        Change::Moved {
            id: NodeId(6),
            parent: NodeId(1),
            after: None,
        },
        Change::Removed {
            id: NodeId(3),
            item: block_item(3, BlockKind::Group, None, vec![]),
        },
        Change::Added {
            parent: NodeId(6),
            after: Some(NodeId(7)),
            item: text_item(9, "inserted"),
        },
        Change::Moved {
            id: NodeId(7),
            parent: NodeId(6),
            after: Some(NodeId(8)),
        },
    ];
    assert!(check_order(&old, &records).is_ok());
}

#[test]
fn nested_removal_is_rejected_in_either_order() {
    let old = old_model_with_block();
    let outer = Change::Removed {
        id: NodeId(3),
        item: block_item(3, BlockKind::Group, None, vec![text_item(4, "child")]),
    };
    let inner = Change::Removed {
        id: NodeId(4),
        item: text_item(4, "child"),
    };

    let err_inner_first = check_order(&old, &[inner.clone(), outer.clone()])
        .expect_err("nested removal with inner first must fail");
    assert_eq!(err_inner_first.index, 1);

    let err_inner_last =
        check_order(&old, &[outer, inner]).expect_err("nested removal with inner last must fail");
    assert_eq!(err_inner_last.index, 1);
}

#[test]
fn sibling_block_removals_are_accepted() {
    let old = app_model(
        1,
        vec![window_model(
            1,
            "Main",
            vec![
                block_item(3, BlockKind::Group, None, vec![text_item(4, "a")]),
                block_item(5, BlockKind::Group, None, vec![text_item(6, "b")]),
            ],
        )],
    );
    let records = vec![
        Change::Removed {
            id: NodeId(3),
            item: block_item(3, BlockKind::Group, None, vec![text_item(4, "a")]),
        },
        Change::Removed {
            id: NodeId(5),
            item: block_item(5, BlockKind::Group, None, vec![text_item(6, "b")]),
        },
    ];
    assert!(check_order(&old, &records).is_ok());
}

#[test]
fn duplicate_title_for_same_window_is_rejected_and_distinct_windows_accepted() {
    let old = app_model(
        1,
        vec![
            window_model(1, "First", vec![]),
            window_model(2, "Second", vec![]),
        ],
    );
    let duplicate = vec![
        Change::Title {
            window: NodeId(1),
            old: "First".to_string(),
            new: "Mid".to_string(),
        },
        Change::Title {
            window: NodeId(1),
            old: "Mid".to_string(),
            new: "Final".to_string(),
        },
    ];
    let err = check_order(&old, &duplicate).expect_err("duplicate Title for one window must fail");
    assert_eq!(err.index, 1);

    let distinct = vec![
        Change::Title {
            window: NodeId(1),
            old: "First".to_string(),
            new: "One".to_string(),
        },
        Change::Title {
            window: NodeId(2),
            old: "Second".to_string(),
            new: "Two".to_string(),
        },
    ];
    assert!(check_order(&old, &distinct).is_ok());
}

fn old_model_with_nested_list() -> AppModel {
    app_model(
        1,
        vec![window_model(
            1,
            "Main",
            vec![block_item(
                3,
                BlockKind::Group,
                None,
                vec![block_item(
                    6,
                    BlockKind::List,
                    None,
                    vec![text_item(7, "first"), text_item(8, "second")],
                )],
            )],
        )],
    )
}

#[test]
fn removing_a_child_of_a_subtree_moved_out_of_a_removed_block_is_not_nested() {
    let old = old_model_with_nested_list();
    let move_list_out = Change::Moved {
        id: NodeId(6),
        parent: NodeId(1),
        after: None,
    };
    let remove_block = Change::Removed {
        id: NodeId(3),
        item: block_item(3, BlockKind::Group, None, vec![]),
    };
    let remove_child = Change::Removed {
        id: NodeId(7),
        item: text_item(7, "first"),
    };
    assert!(
        check_order(
            &old,
            &[
                move_list_out.clone(),
                remove_block.clone(),
                remove_child.clone()
            ]
        )
        .is_ok()
    );
    assert!(check_order(&old, &[remove_child, move_list_out, remove_block]).is_ok());
}

#[test]
fn removing_a_child_of_a_removed_block_without_a_move_out_is_still_nested() {
    let old = old_model_with_nested_list();
    let records = [
        Change::Removed {
            id: NodeId(3),
            item: block_item(3, BlockKind::Group, None, vec![]),
        },
        Change::Removed {
            id: NodeId(7),
            item: text_item(7, "first"),
        },
    ];
    assert!(check_order(&old, &records).is_err());
}
