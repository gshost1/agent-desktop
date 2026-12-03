use super::{CLAMPED, PROVEN_MOVABLE, UNKNOWN, candidate_rank, choose_primary};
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
