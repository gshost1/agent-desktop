use super::{
    CLAMPED, PROVEN_MOVABLE, UNKNOWN, candidate_rank, choose_primary, scan_tree, select_primary,
};
use agent_desktop_core::Rect;

fn visible(width: f64, height: f64) -> Option<Rect> {
    Some(Rect {
        x: 0.0,
        y: 0.0,
        width,
        height,
    })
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
    let areas = scan_tree(&0_usize, 100, children, |id| Ok(matches!(id, 1 | 3))).unwrap();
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
    let areas = scan_tree(&0_usize, 100, children, |id| Ok(matches!(id, 1 | 3))).unwrap();
    let selected = select_primary(
        areas,
        |id| match id {
            1 => visible(20.0, 20.0),
            3 => visible(100.0, 80.0),
            _ => None,
        },
        |id| match id {
            1 => Some(true),
            3 => super::super::scroll_page::area_at_end(
                Some(Some(0.25)),
                &agent_desktop_core::Direction::Down,
                || None,
            ),
            _ => None,
        },
    );

    assert_eq!(selected, Some(3));
}

#[test]
fn a_scan_does_not_walk_the_items_inside_a_scroll_area() {
    let child_reads = std::cell::Cell::new(0);
    let children = |id: &usize| {
        if *id == 1 {
            child_reads.set(child_reads.get() + 1);
        }
        Ok(match id {
            0 => vec![1, 2],
            1 => vec![10, 11, 12],
            2 => vec![3],
            _ => Vec::new(),
        })
    };
    let areas = scan_tree(&0_usize, 100, children, |id| Ok(matches!(id, 1 | 3))).unwrap();

    assert_eq!(areas, [1, 3]);
    assert_eq!(child_reads.get(), 0);
}
