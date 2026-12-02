use crate::engine::legacy::{
    fake_adapter::FakeAdapter, legacy_engine::LegacyEngine, legacy_home::LegacyHome,
    read_window_refresh,
};
use crate::wait::deadline::{VirtualClock, sleep};
use crate::{
    AdapterError, Deadline, Engine, ErrorCode, RefusalCode, SURFACE_RESOLUTION_TIMEOUT_KIND,
    WaitCondition,
};
use serde_json::json;
use std::time::Duration;

fn inaccessible_window() -> AdapterError {
    AdapterError::new(ErrorCode::ActionNotSupported, "Window has no AX element")
        .with_details(json!({ "kind": "window_without_accessibility_element" }))
}

#[test]
fn search_and_text_wait_skip_windows_without_ax_and_clear_their_old_bodies() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::standard().unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    let before = engine.model(&app, None, &deadline).unwrap();
    assert!(!before.windows[0].body.items.is_empty());
    let fail_next = || {
        engine
            .adapter
            .seams
            .lock()
            .unwrap()
            .effects
            .reads
            .snapshot_errors
            .push_back(inaccessible_window());
    };

    fail_next();
    let hits = engine.search(&app, "Other", None, &deadline).unwrap().hits;
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].text, "Other");
    let model = engine
        .with_state(&app, deadline, |_, state, _| {
            Ok(state.history.latest().unwrap().clone())
        })
        .unwrap();
    assert!(model.windows[0].body.items.is_empty());

    fail_next();
    assert!(
        engine
            .wait(
                &app,
                &WaitCondition::Text {
                    text: "Other".into()
                },
                &deadline
            )
            .unwrap()
            .met
    );
    fail_next();
    let scoped = engine
        .read(&app, Some(before.windows[0].id), &deadline)
        .unwrap_err();
    assert_eq!(scoped.code, RefusalCode::ActionNotSupported);

    fail_next();
    fail_next();
    let none_readable = engine
        .with_state(&app, deadline, |live, state, _| {
            read_window_refresh::refresh_on_screen(&engine.adapter, live, state, deadline)
        })
        .unwrap_err();
    assert_eq!(none_readable.code, RefusalCode::ActionNotSupported);
}

#[test]
fn a_slow_healthy_first_snapshot_can_use_more_than_three_seconds() {
    let _home = LegacyHome::new();
    let clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(5_000).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    engine.adapter.seams.lock().unwrap().effects.on_read = Some(|_| {
        let capture = Deadline::standard().unwrap();
        assert_eq!(capture.remaining_ms(), 4_750);
        sleep(Duration::from_millis(3_500));
        assert!(!capture.is_expired());
    });

    let model = engine.model(&app, None, &deadline).unwrap();

    assert!(model.truncated.is_none());
    assert!(!model.windows[0].body.items.is_empty());
    assert_eq!(clock.elapsed(), Duration::from_millis(3_500));
}

#[test]
fn an_always_busy_surface_falls_back_within_three_seconds_or_half_the_budget() {
    for (budget_ms, cap_ms) in [(15_000, 3_000), (5_000, 2_000)] {
        let _home = LegacyHome::new();
        let clock = VirtualClock::freeze();
        let engine = LegacyEngine::new(FakeAdapter::new());
        let deadline = Deadline::after(budget_ms).unwrap();
        let app = engine.apps(&deadline).unwrap().remove(0);
        {
            let mut seams = engine.adapter.seams.lock().unwrap();
            seams.effects.on_read = Some(|adapter| {
                let capture = Deadline::standard().unwrap();
                if adapter.reads.lock().unwrap().len() == 1 {
                    assert!(capture.remaining_ms() > 3_000);
                    sleep(Duration::from_secs(1));
                } else {
                    assert!(capture.remaining_ms() <= 3_000);
                }
            });
            seams.effects.reads.snapshot_errors =
                vec![
                    AdapterError::new(ErrorCode::AppUnresponsive, "AX surface still busy")
                        .with_details(json!({ "retryable": true }));
                    110
                ]
                .into();
        }

        let model = engine.model(&app, None, &deadline).unwrap();
        let truncation = model.truncated.unwrap();
        assert_eq!(truncation.reason, "app_unresponsive: AX surface still busy");
        assert_eq!(truncation.nodes_read, 0);
        assert!(
            model
                .windows
                .iter()
                .all(|window| window.body.items.is_empty())
        );
        assert_eq!(clock.elapsed(), Duration::from_millis(1_000 + cap_ms));
    }
}

#[test]
fn a_surface_timeout_returns_a_truncated_model_with_the_timeout_reason() {
    let _home = LegacyHome::new();
    let clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(5_000).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    let message = "Accessibility surface resolution exceeded its absolute deadline";
    {
        let mut seams = engine.adapter.seams.lock().unwrap();
        seams.effects.reads.snapshot_errors = vec![
            AdapterError::timeout(message).with_details(
                json!({ "kind": SURFACE_RESOLUTION_TIMEOUT_KIND })
            );
            2
        ]
        .into();
        seams.effects.on_read = Some(|adapter| {
            if adapter.reads.lock().unwrap().len() == 2 {
                sleep(Deadline::standard().unwrap().remaining());
            }
        });
    }

    let model = engine.model(&app, None, &deadline).unwrap();

    let truncation = model.truncated.unwrap();
    assert_eq!(
        truncation.reason,
        format!("{SURFACE_RESOLUTION_TIMEOUT_KIND}: {message}")
    );
    assert_eq!(truncation.nodes_read, 0);
    assert!(
        model
            .windows
            .iter()
            .all(|window| window.body.items.is_empty())
    );
    assert_eq!(*engine.adapter.reads.lock().unwrap(), ["w-1", "w-1"]);
    assert_eq!(clock.elapsed(), Duration::from_millis(2_500));
    assert!(!deadline.is_expired());
}
