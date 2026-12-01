use super::*;

fn bar(value: f64, at_end: bool) -> ScrollSignals {
    ScrollSignals {
        bar: Some(Some(value.to_bits())),
        at_end: Some(at_end),
        ..ScrollSignals::default()
    }
}

#[test]
fn a_page_action_that_animates_late_is_reported_as_moved() {
    let mut reads = vec![bar(0.0, false), bar(0.5, false)].into_iter();
    let (moved, at_end) = position_after(bar(0.0, false), || reads.next().unwrap(), || true);
    assert_eq!((moved, at_end), (Some(true), Some(false)));
}

#[test]
fn an_area_that_never_moves_is_read_a_bounded_number_of_times() {
    let mut count = 0;
    let (moved, _) = position_after(
        bar(0.0, false),
        || {
            count += 1;
            bar(0.0, false)
        },
        || true,
    );
    assert_eq!(moved, Some(false));
    assert_eq!(count, 1 + LATE_MOVEMENT_READS);
}

#[test]
fn an_area_at_its_end_is_not_read_again() {
    let mut count = 0;
    let (moved, at_end) = position_after(
        bar(1.0, true),
        || {
            count += 1;
            bar(1.0, true)
        },
        || true,
    );
    assert_eq!((moved, at_end, count), (Some(false), Some(true), 1));
}
