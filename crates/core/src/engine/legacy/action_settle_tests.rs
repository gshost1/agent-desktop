use super::*;
use crate::adapter::minimal_accessibility_node as node;
use crate::engine::legacy::{
    fake_adapter::{FakeAdapter, tree},
    legacy_home::LegacyHome,
};
use crate::wait::deadline::VirtualClock;
use crate::{
    ActionOutcome, ActionResult, AdapterError, Engine, EngineAction, EngineLocator, PointerButton,
    Target, WINDOW_INVENTORY_TIMEOUT_KIND,
};
use serde_json::json;

#[test]
fn row_free_window_skips_final_read_on_clean_quiet() {
    let clock = VirtualClock::freeze();
    let (outcome, inventory_reads) = settle_verified_click(|adapter| {
        adapter.seams.lock().unwrap().effects.reads.inventory_reads = 0;
    });
    assert_eq!(outcome.settle, Settle::Quiet { ms: 200 });
    assert_eq!(clock.elapsed(), Duration::from_millis(200));
    assert!(!outcome.changes.overflow);
    assert_eq!(inventory_reads, 3);
}

#[test]
fn a_mid_settle_timeout_reports_overflow_even_when_the_app_goes_quiet() {
    let _clock = VirtualClock::freeze();
    let (outcome, inventory_reads) = settle_verified_click(|adapter| {
        let mut seams = adapter.seams.lock().unwrap();
        seams.effects.reads.inventory_reads = 0;
        seams.effects.on_read = Some(|adapter| {
            let mut seams = adapter.seams.lock().unwrap();
            if seams.effects.reads.inventory_reads == 1 {
                seams
                    .effects
                    .reads
                    .inventory_errors
                    .push_back((AdapterError::timeout("app busy"), false));
                seams.effects.on_read = None;
            }
        });
    });

    assert_eq!(outcome.settle, Settle::Quiet { ms: 200 });
    assert_eq!(inventory_reads, 3);
    assert!(outcome.changes.records.is_empty());
    assert!(outcome.changes.overflow);
}

#[test]
fn settle_reports_capped_when_internal_reserve_ends_wait_with_caller_time_left() {
    for (budget, expected) in [
        (6_500, Settle::Capped { ms: 5_000 }),
        (6_400, Settle::Capped { ms: 4_900 }),
        (4_900, Settle::Deadline { ms: 3_675 }),
    ] {
        let _home = LegacyHome::new();
        let _clock = VirtualClock::freeze();
        let engine = LegacyEngine::new(FakeAdapter::new());
        let deadline = Deadline::after(budget).unwrap();
        let app = engine.apps(&deadline).unwrap().remove(0);
        *engine.adapter.next_action.lock().unwrap() =
            Some(Ok(ActionResult::delivered_unverified("click")));
        engine.adapter.seams.lock().unwrap().effects.on_action = Some(|fake| {
            fake.seams.lock().unwrap().effects.fail_reads = true;
        });
        let outcome = engine
            .act(
                &app,
                &Target::Locate {
                    locator: EngineLocator::Match {
                        name: Some("Run".into()),
                        role: None,
                        text: None,
                        within: None,
                        nth: None,
                        after: None,
                    },
                },
                &EngineAction::Click {
                    count: 1,
                    button: PointerButton::Left,
                },
                &deadline,
            )
            .unwrap();
        assert_eq!(outcome.settle, expected);
    }
}

fn settle_verified_click(after_dispatch: fn(&FakeAdapter)) -> (ActionOutcome, usize) {
    let _home = LegacyHome::new();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(30_000).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    *engine.adapter.next_action.lock().unwrap() = Some(Ok(ActionResult::delivered_unverified(
        "click",
    )
    .with_verified_delivery()));
    engine.adapter.seams.lock().unwrap().effects.on_action = Some(after_dispatch);
    let outcome = engine
        .act(
            &app,
            &Target::Locate {
                locator: EngineLocator::Match {
                    name: Some("Run".into()),
                    role: None,
                    text: None,
                    within: None,
                    nth: None,
                    after: None,
                },
            },
            &EngineAction::Click {
                count: 1,
                button: PointerButton::Left,
            },
            &deadline,
        )
        .unwrap();

    let inventory_reads = engine
        .adapter
        .seams
        .lock()
        .unwrap()
        .effects
        .reads
        .inventory_reads;
    (outcome, inventory_reads)
}

#[test]
fn settling_reserves_a_quarter_of_the_original_budget_after_dispatch() {
    let _clock = VirtualClock::freeze();
    let deadline = Deadline::after(4_000).unwrap();
    sleep(Duration::from_millis(800));

    let settle = settle_deadline(deadline, final_read_reserve(deadline));
    assert_eq!(settle.remaining_ms(), 2_200);
    sleep(settle.remaining());
    assert_eq!(deadline.remaining_ms(), 1_000);
}

#[test]
fn the_final_read_reserve_shortens_the_wait_before_the_hard_cap() {
    let _clock = VirtualClock::freeze();
    let deadline = Deadline::after(7_000).unwrap();
    sleep(Duration::from_millis(1_000));

    let settle = settle_deadline(deadline, final_read_reserve(deadline));
    assert_eq!(settle.remaining_ms(), 4_500);
    sleep(settle.remaining());
    assert_eq!(deadline.remaining_ms(), 1_500);
}

#[test]
fn the_final_read_reserve_applies_when_the_deadline_is_the_cap() {
    let _clock = VirtualClock::freeze();
    let deadline = Deadline::after(5_000).unwrap();

    let settle = settle_deadline(deadline, final_read_reserve(deadline));
    assert_eq!(settle.remaining_ms(), 3_750);
}

#[test]
fn a_deadline_below_200_ms_still_reserves_a_quarter() {
    let _clock = VirtualClock::freeze();
    let deadline = Deadline::after(150).unwrap();
    let reserve = final_read_reserve(deadline);
    let settle = settle_deadline(deadline, reserve);
    sleep(settle.remaining());
    assert_eq!(reserve, Duration::from_micros(37_500));
    assert_eq!(deadline.remaining(), reserve);
}

fn click_run(engine: &LegacyEngine<FakeAdapter>, app: &crate::AppId, deadline: Deadline) {
    engine
        .act(
            app,
            &Target::Locate {
                locator: EngineLocator::Match {
                    name: Some("Run".into()),
                    role: None,
                    text: None,
                    within: None,
                    nth: None,
                    after: None,
                },
            },
            &EngineAction::Click {
                count: 1,
                button: PointerButton::Left,
            },
            &deadline,
        )
        .unwrap();
}

#[test]
fn settle_reads_leave_rows_unread_when_the_target_is_outside_a_list() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(5_000).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    engine.adapter.seams.lock().unwrap().effects.on_action = Some(|fake| {
        fake.seams
            .lock()
            .unwrap()
            .effects
            .renderer
            .rows_unread
            .clear();
    });

    click_run(&engine, &app, deadline);

    let rows = &engine
        .adapter
        .seams
        .lock()
        .unwrap()
        .effects
        .renderer
        .rows_unread;
    assert!(!rows.is_empty());
    assert!(rows.iter().all(|unread| *unread), "rows: {rows:?}");
}

#[test]
fn settle_reads_rows_when_the_target_is_inside_a_list() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(5_000).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    let mut root = tree("Ready", "axtok1:run");
    let button = root.children[0].children.pop().unwrap();
    let mut list = node("list", "Items");
    list.children = vec![button];
    root.children[0].children = vec![list];
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("w-1".into(), root);
    engine.adapter.seams.lock().unwrap().effects.on_action = Some(|fake| {
        fake.seams
            .lock()
            .unwrap()
            .effects
            .renderer
            .rows_unread
            .clear();
    });

    click_run(&engine, &app, deadline);

    let rows = &engine
        .adapter
        .seams
        .lock()
        .unwrap()
        .effects
        .renderer
        .rows_unread;
    assert!(!rows.is_empty());
    assert!(rows.iter().all(|unread| !*unread), "rows: {rows:?}");
}

#[test]
fn settle_reads_rows_when_the_target_is_inside_a_browser() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(5_000).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    let mut root = tree("Ready", "axtok1:run");
    let button = root.children[0].children.pop().unwrap();
    let mut browser = node("browser", "Files");
    browser.children = vec![button];
    root.children[0].children = vec![browser];
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("w-1".into(), root);
    engine.adapter.seams.lock().unwrap().effects.on_action = Some(|fake| {
        fake.seams
            .lock()
            .unwrap()
            .effects
            .renderer
            .rows_unread
            .clear();
    });

    click_run(&engine, &app, deadline);

    let rows = &engine
        .adapter
        .seams
        .lock()
        .unwrap()
        .effects
        .renderer
        .rows_unread;
    assert!(!rows.is_empty());
    assert!(rows.iter().all(|unread| !*unread), "rows: {rows:?}");
}

#[test]
fn a_final_probe_without_a_cg_stall_uses_three_quarters_of_the_final_reserve() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(2_000).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    engine.adapter.seams.lock().unwrap().effects.on_action = Some(|fake| {
        fake.seams.lock().unwrap().effects.fail_reads = true;
    });

    click_run(&engine, &app, deadline);

    let budgets = &engine
        .adapter
        .seams
        .lock()
        .unwrap()
        .effects
        .reads
        .window_budgets;
    assert_eq!(*budgets.last().unwrap(), 282);
}

#[test]
fn a_final_probe_with_a_cg_stall_uses_half_of_the_remaining_deadline() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(5_000).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    engine.adapter.seams.lock().unwrap().effects.on_action = Some(|fake| {
        fake.seams
            .lock()
            .unwrap()
            .effects
            .reads
            .snapshot_errors
            .push_back(
                AdapterError::timeout("CoreGraphics window inventory stalled")
                    .with_details(json!({ "kind": WINDOW_INVENTORY_TIMEOUT_KIND })),
            );
    });

    click_run(&engine, &app, deadline);

    let budgets = &engine
        .adapter
        .seams
        .lock()
        .unwrap()
        .effects
        .reads
        .window_budgets;
    assert_eq!(*budgets.last().unwrap(), 750);
}
