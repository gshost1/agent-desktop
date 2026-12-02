use super::*;

fn check(quiet: u64, cap: u64, timeline: &[(u64, &[u64], bool, Option<Settle>)]) {
    let mut machine = SettleMachine::new(Duration::from_millis(quiet), Duration::from_millis(cap));
    for (ms, ids, verified, expected) in timeline {
        let changed = ids.iter().copied().map(NodeId).collect();
        let actual = machine.observe(Duration::from_millis(*ms), changed, *verified);
        assert_eq!(&actual, expected, "after {ms} ms");
    }
}

#[test]
fn silent_verified_action_settles_at_150_ms() {
    check(
        500,
        5000,
        &[
            (0, &[], true, None),
            (149, &[], true, None),
            (150, &[], true, Some(Settle::Quiet { ms: 150 })),
        ],
    );
}

#[test]
fn a_shorter_configured_quiet_window_also_applies_when_verified() {
    check(
        80,
        5000,
        &[
            (0, &[], true, None),
            (20, &[1], true, None),
            (99, &[], true, None),
            (100, &[], true, Some(Settle::Quiet { ms: 100 })),
        ],
    );
}

#[test]
fn silent_unverified_action_waits_for_a_possible_first_change() {
    check(
        500,
        5000,
        &[
            (0, &[], false, None),
            (500, &[], false, None),
            (2999, &[], false, None),
            (3000, &[], false, Some(Settle::Quiet { ms: 3000 })),
        ],
    );
}

#[test]
fn a_late_first_change_starts_the_configured_quiet_window() {
    check(
        600,
        5000,
        &[
            (0, &[], false, None),
            (2700, &[], false, None),
            (2800, &[1], false, None),
            (3399, &[], false, None),
            (3400, &[], false, Some(Settle::Quiet { ms: 3400 })),
        ],
    );
}

#[test]
fn stillness_after_verification_starts_again_when_the_model_changes() {
    check(
        500,
        5000,
        &[
            (0, &[], true, None),
            (100, &[1], true, None),
            (249, &[], true, None),
            (250, &[], true, Some(Settle::Quiet { ms: 250 })),
        ],
    );
}

#[test]
fn the_second_change_from_a_node_is_ignored_even_after_a_quiet_poll() {
    check(
        500,
        5000,
        &[
            (0, &[], false, None),
            (100, &[1], false, None),
            (200, &[], false, None),
            (300, &[1], false, None),
            (400, &[], false, None),
            (500, &[1], false, None),
            (600, &[], false, Some(Settle::Quiet { ms: 600 })),
        ],
    );
}

#[test]
fn never_quiet_caps_at_the_sooner_of_five_seconds_and_deadline() {
    for (deadline, cap, bound) in [
        (3800u64, 3800, Settle::Deadline { ms: 3800 }),
        (6000, 5000, Settle::Capped { ms: 5000 }),
    ] {
        let mut machine =
            SettleMachine::new(Duration::from_millis(500), Duration::from_millis(deadline));
        for ms in (0..cap).step_by(100) {
            assert_eq!(
                machine.observe(
                    Duration::from_millis(ms),
                    HashSet::from([NodeId(ms / 100)]),
                    false
                ),
                None
            );
        }
        assert_eq!(
            machine.observe(Duration::from_millis(cap), HashSet::new(), false),
            Some(bound)
        );
    }
}

#[test]
fn a_late_change_to_the_action_target_restarts_the_quiet_window() {
    let mut machine = SettleMachine::new(Duration::from_millis(500), Duration::from_millis(5_000))
        .with_target(NodeId(7));
    let echo: HashSet<NodeId> = [NodeId(7)].into_iter().collect();
    assert_eq!(machine.observe(Duration::ZERO, HashSet::new(), true), None);
    assert_eq!(
        machine.observe(Duration::from_millis(100), echo.clone(), true),
        None
    );
    assert_eq!(
        machine.observe(Duration::from_millis(200), HashSet::new(), true),
        None
    );
    assert_eq!(
        machine.observe(Duration::from_millis(240), echo, true),
        None
    );
    assert_eq!(
        machine.observe(Duration::from_millis(260), HashSet::new(), true),
        None
    );
    assert_eq!(
        machine.observe(Duration::from_millis(400), HashSet::new(), true),
        Some(Settle::Quiet { ms: 400 })
    );
}
