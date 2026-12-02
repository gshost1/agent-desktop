use super::choose_primary;

#[test]
fn the_largest_visible_movable_area_is_primary() {
    assert_eq!(
        choose_primary(&[(100.0, true), (500.0, true), (300.0, true)]),
        Some(1)
    );
}

#[test]
fn clamped_and_zero_area_areas_do_not_win() {
    assert_eq!(
        choose_primary(&[(900.0, false), (800.0, true), (700.0, true)]),
        Some(1)
    );
    assert_eq!(choose_primary(&[(900.0, false), (800.0, false)]), None);
}
