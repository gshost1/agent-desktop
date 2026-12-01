use super::*;
use crate::wait::deadline::VirtualClock;

#[test]
fn settling_reserves_a_quarter_of_the_original_budget_after_dispatch() {
    let _clock = VirtualClock::freeze();
    let deadline = Deadline::after(4_000).unwrap();
    sleep(Duration::from_millis(800));

    let settle = settle_deadline(deadline);
    assert_eq!(settle.remaining_ms(), 2_200);
    sleep(settle.remaining());
    assert_eq!(deadline.remaining_ms(), 1_000);
}

#[test]
fn final_read_reserve_is_at_most_1500_ms() {
    let _clock = VirtualClock::freeze();
    let deadline = Deadline::after(7_000).unwrap();
    sleep(Duration::from_millis(1_000));

    let settle = settle_deadline(deadline);
    sleep(settle.remaining());
    assert_eq!(deadline.remaining_ms(), 1_500);
}
