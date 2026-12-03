use super::{
    CLAMPED, PROVEN_MOVABLE, UNKNOWN, candidate_rank, choose_primary, decide_movability,
    scan_decision, scan_tree, select_primary,
};
use agent_desktop_core::{Direction, Rect};

fn visible(width: f64, height: f64) -> Option<Rect> {
    Some(Rect {
        x: 0.0,
        y: 0.0,
        width,
        height,
    })
}

fn vertical_bar_movability(area: &usize) -> Option<bool> {
    decide_movability(
        area,
        &Direction::Down,
        |area, attribute| {
            assert_eq!(attribute, "AXVerticalScrollBar");
            Ok(match area {
                1 => Some(11),
                3 => Some(33),
                _ => None,
            })
        },
        |bar| {
            Ok(match bar {
                11 => Some(1.0),
                33 => Some(0.25),
                _ => None,
            })
        },
        |_| Some(true),
    )
}

#[test]
fn the_largest_visible_proven_movable_area_is_primary() {
    let candidates = [
        candidate_rank(visible(10.0, 10.0), Some(false)),
        candidate_rank(visible(25.0, 20.0), Some(false)),
        candidate_rank(visible(15.0, 20.0), Some(false)),
    ];
    assert_eq!(choose_primary(&candidates), Some(1));
}

#[test]
fn unknown_movability_never_outranks_a_proven_movable_area() {
    let candidates = [
        candidate_rank(visible(100.0, 100.0), None),
        candidate_rank(visible(20.0, 20.0), Some(false)),
    ];
    assert_eq!(candidates[0].1, UNKNOWN);
    assert_eq!(candidates[1].1, PROVEN_MOVABLE);
    assert_eq!(choose_primary(&candidates), Some(1));
}

#[test]
fn clamped_and_invisible_areas_do_not_win() {
    let candidates = [
        candidate_rank(visible(100.0, 100.0), Some(true)),
        candidate_rank(None, Some(false)),
        candidate_rank(visible(20.0, 20.0), None),
    ];
    assert_eq!(candidates[0].1, CLAMPED);
    assert_eq!(choose_primary(&candidates), Some(2));
    assert_eq!(choose_primary(&candidates[..2]), None);
}

#[test]
fn the_conversion_uses_the_visible_intersection_area() {
    assert_eq!(
        candidate_rank(visible(30.0, 10.0), Some(false)),
        (300.0, PROVEN_MOVABLE)
    );
    assert_eq!(candidate_rank(None, Some(false)), (0.0, PROVEN_MOVABLE));
}

#[test]
fn a_window_wide_scan_finds_the_movable_sibling_behind_a_large_clamped_area() {
    let children = |id: &usize| {
        Ok(match id {
            0 => vec![1, 2],
            1 => vec![10, 11],
            2 => vec![3],
            10 => vec![12],
            _ => Vec::new(),
        })
    };
    let areas = scan_tree(&0_usize, 100, children, |id| {
        Ok((matches!(id, 1 | 3), true))
    })
    .unwrap();
    assert_eq!(areas, [1, 3]);
    let candidates = [
        candidate_rank(visible(100.0, 100.0), Some(true)),
        candidate_rank(visible(20.0, 20.0), Some(false)),
    ];
    assert_eq!(choose_primary(&candidates), Some(1));
    assert_eq!(areas[choose_primary(&candidates).unwrap()], 3);
}

#[test]
fn an_all_clamped_window_has_no_primary_and_never_falls_back_to_a_clamped_area() {
    let candidates = [
        candidate_rank(visible(100.0, 100.0), Some(true)),
        candidate_rank(visible(20.0, 20.0), Some(true)),
    ];

    assert_eq!(choose_primary(&candidates), None);
}

#[test]
fn a_bar_proven_movable_large_area_beats_a_clamped_small_area() {
    let children = |id: &usize| {
        Ok(match id {
            0 => vec![1, 2],
            2 => vec![3],
            1 => vec![10],
            _ => Vec::new(),
        })
    };
    let areas = scan_tree(&0_usize, 100, children, |id| {
        Ok((matches!(id, 1 | 3), true))
    })
    .unwrap();
    assert_eq!(vertical_bar_movability(&1), Some(true));
    assert_eq!(vertical_bar_movability(&3), Some(false));
    let selected = select_primary(
        areas,
        |id| match id {
            1 => visible(20.0, 20.0),
            3 => visible(100.0, 80.0),
            _ => None,
        },
        vertical_bar_movability,
    );

    assert_eq!(selected, Some(3));
}

#[test]
fn a_scan_enters_scroll_area_groups_without_walking_dense_items() {
    let child_reads = std::cell::RefCell::new(Vec::new());
    let children = |id: &usize| {
        child_reads.borrow_mut().push(*id);
        Ok(match id {
            0 => vec![1],
            1 => vec![10, 11],
            10 => vec![100, 101],
            11 => vec![3],
            _ => Vec::new(),
        })
    };
    let role = |id: &usize| match id {
        1 | 3 => Some("AXScrollArea"),
        10 => Some("AXCollection"),
        11 => Some("AXGroup"),
        _ => Some("AXWindow"),
    };
    let areas = scan_tree(&0_usize, 100, children, |id| Ok(scan_decision(role(id)))).unwrap();

    assert_eq!(areas, [1, 3]);
    assert_eq!(
        child_reads.borrow().iter().copied().collect::<Vec<_>>(),
        [0, 1, 11, 3]
    );
}

#[test]
fn every_dense_collection_role_is_pruned() {
    for role in [
        "AXBrowser",
        "AXCollection",
        "AXGrid",
        "AXList",
        "AXOutline",
        "AXOutlineRow",
        "AXRow",
        "AXTable",
        "AXTableRow",
        "AXWebArea",
    ] {
        assert_eq!(scan_decision(Some(role)), (false, false));
    }
}

#[test]
fn a_clamped_outer_area_does_not_hide_a_movable_nested_area() {
    let children = |id: &usize| {
        Ok(match id {
            0 => vec![1],
            1 => vec![11],
            11 => vec![3],
            _ => Vec::new(),
        })
    };
    let role = |id: &usize| match id {
        1 | 3 => Some("AXScrollArea"),
        11 => Some("AXGroup"),
        _ => Some("AXWindow"),
    };
    let areas = scan_tree(&0_usize, 100, children, |id| Ok(scan_decision(role(id)))).unwrap();
    let selected = select_primary(
        areas,
        |id| match id {
            1 => visible(100.0, 100.0),
            3 => visible(80.0, 60.0),
            _ => None,
        },
        |id| match id {
            1 => Some(true),
            3 => Some(false),
            _ => None,
        },
    );

    assert_eq!(selected, Some(3));
}
