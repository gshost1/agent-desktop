use crate::engine::model::check_order;
use crate::engine::model::model_test_support::{block_item, control_item, text_item};
use crate::{BlockKind, Change, NodeId, RoleWord};

#[test]
fn placement_after_removed_anchor_after_blocks_removed_is_rejected() {
    let records = vec![
        Change::Removed {
            id: NodeId(3),
            item: block_item(3, BlockKind::Group, None, vec![text_item(4, "anchor")]),
        },
        Change::Added {
            parent: NodeId(1),
            after: Some(NodeId(4)),
            item: text_item(5, "new"),
        },
    ];
    let err = check_order(&records).expect_err("placement after removed anchor must fail");
    assert_eq!(err.index, 1);
}

#[test]
fn placement_after_surviving_moved_anchor_is_accepted_in_either_position() {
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
        check_order(&[
            move_anchor.clone(),
            remove_block.clone(),
            move_after.clone()
        ])
        .is_ok()
    );
    assert!(check_order(&[move_anchor, move_after, remove_block]).is_ok());
}

#[test]
fn moved_out_of_removed_block_after_its_removed_is_rejected() {
    let records = vec![
        Change::Removed {
            id: NodeId(3),
            item: block_item(3, BlockKind::Group, None, vec![text_item(4, "child")]),
        },
        Change::Moved {
            id: NodeId(4),
            parent: NodeId(1),
            after: None,
        },
    ];
    let err = check_order(&records).expect_err("moved after enclosing Removed must fail");
    assert_eq!(err.index, 1);
}

#[test]
fn child_placed_before_parents_added_is_rejected() {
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
    let err = check_order(&records).expect_err("child before parent Added must fail");
    assert_eq!(err.index, 0);
}

#[test]
fn replaced_plus_text_for_one_id_is_rejected() {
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
    let err = check_order(&records).expect_err("Replaced plus Text must fail");
    assert_eq!(err.index, 1);
}
