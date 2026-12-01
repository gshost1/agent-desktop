use super::*;
use crate::engine::legacy::{
    degraded_inventory::CG_STALL_REASON,
    fake_adapter::{FakeAdapter, window},
    legacy_home::LegacyHome,
};
use crate::wait::deadline::VirtualClock;
use crate::{AdapterError, RefusalCode, WINDOW_INVENTORY_TIMEOUT_KIND, WaitCondition};
use serde_json::json;
use std::time::Duration;

fn cg_timeout() -> AdapterError {
    AdapterError::timeout("CoreGraphics window inventory timed out")
        .with_details(json!({ "kind": WINDOW_INVENTORY_TIMEOUT_KIND }))
}

fn stall_inventory(adapter: &FakeAdapter) {
    let mut seams = adapter.seams.lock().unwrap();
    let reads = &mut seams.effects.reads;
    reads.inventory_errors = vec![(cg_timeout(), true); 3].into();
    reads.accessibility_windows = vec![window("w-1", "Main", true)];
    reads.accessibility_read_time = Duration::from_millis(20);
}

fn assert_saved_partial(engine: &LegacyEngine<FakeAdapter>, app: &AppId, deadline: Deadline) {
    engine
        .with_state(app, deadline, |_, state, _| {
            let model = state.history.latest().unwrap();
            let truncated = model.truncated.as_ref().unwrap();
            assert_eq!(truncated.reason, CG_STALL_REASON);
            assert!(truncated.nodes_read > 0);
            Ok(())
        })
        .unwrap();
}

#[test]
fn read_uses_live_ax_text_and_saves_a_truncated_model() {
    let _home = LegacyHome::new();
    let clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(5_000).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    stall_inventory(&engine.adapter);
    let before = clock.elapsed();
    assert!(
        engine
            .read(&app, None, &deadline)
            .unwrap()
            .contains("Ready")
    );
    assert_eq!(clock.elapsed() - before, Duration::from_millis(1_020));
    assert_saved_partial(&engine, &app, deadline);
    engine
        .adapter
        .seams
        .lock()
        .unwrap()
        .effects
        .reads
        .inventory_errors
        .clear();
    let before = clock.elapsed();
    assert!(
        engine
            .read(&app, None, &deadline)
            .unwrap()
            .contains("Ready")
    );
    assert_eq!(clock.elapsed() - before, Duration::ZERO);
}

#[test]
fn read_recovers_from_a_cg_stall_during_the_first_snapshot() {
    let _home = LegacyHome::new();
    let clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(5_000).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    {
        let mut seams = engine.adapter.seams.lock().unwrap();
        let reads = &mut seams.effects.reads;
        reads.snapshot_errors.push_back(cg_timeout());
        reads.accessibility_windows = vec![window("w-1", "Main", true)];
        reads.accessibility_read_time = Duration::from_millis(20);
    }
    assert!(
        engine
            .read(&app, None, &deadline)
            .unwrap()
            .contains("Ready")
    );
    assert_eq!(clock.elapsed(), Duration::from_millis(20));
    assert_saved_partial(&engine, &app, deadline);
}

#[test]
fn search_reads_live_ax_text_and_ignores_windows_absent_from_ax() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(5_000).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    assert!(
        !engine
            .search(&app, "Other", None, &deadline)
            .unwrap()
            .is_empty()
    );
    stall_inventory(&engine.adapter);
    assert!(
        !engine
            .search(&app, "Ready", None, &deadline)
            .unwrap()
            .is_empty()
    );
    assert!(
        engine
            .search(&app, "Other", None, &deadline)
            .unwrap()
            .is_empty()
    );
    assert_saved_partial(&engine, &app, deadline);
}

#[test]
fn failed_ax_inventory_returns_retryable_timeout_within_the_deadline() {
    let _home = LegacyHome::new();
    let clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(5_000).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    stall_inventory(&engine.adapter);
    engine
        .adapter
        .seams
        .lock()
        .unwrap()
        .effects
        .reads
        .accessibility_error = Some(AdapterError::timeout("AXWindows timed out"));
    let error = engine.read(&app, None, &deadline).unwrap_err();
    assert_eq!(error.code, RefusalCode::Timeout);
    assert_eq!(error.details.unwrap()["retryable"], true);
    assert_eq!(clock.elapsed(), Duration::from_millis(1_020));
    let error = engine
        .wait(
            &app,
            &WaitCondition::Text {
                text: "Ready".into(),
            },
            &deadline,
        )
        .unwrap_err();
    assert_eq!(error.code, RefusalCode::Timeout);
    assert_eq!(error.details.unwrap()["retryable"], true);
}

#[test]
fn locate_and_text_wait_use_the_live_ax_snapshot() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(5_000).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    stall_inventory(&engine.adapter);
    let locator = EngineLocator::Match {
        name: Some("Run".into()),
        role: None,
        text: None,
        within: None,
        nth: None,
        after: None,
    };
    assert_eq!(engine.locate(&app, &locator, &deadline).unwrap().len(), 1);
    assert!(
        engine
            .wait(
                &app,
                &WaitCondition::Text {
                    text: "Ready".into()
                },
                &deadline
            )
            .unwrap()
            .met
    );
}

#[test]
fn a_changed_process_instance_during_the_ax_snapshot_returns_retryable_timeout() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(5_000).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    stall_inventory(&engine.adapter);
    engine.adapter.seams.lock().unwrap().effects.on_read = Some(|adapter| {
        *adapter.started_ms.lock().unwrap() = Some(1_700_000_010_000);
    });
    let error = engine.read(&app, None, &deadline).unwrap_err();
    assert_eq!(error.code, RefusalCode::Timeout);
    assert_eq!(error.details.unwrap()["retryable"], true);
}

#[test]
fn ax_inventory_with_duplicate_window_numbers_returns_retryable_timeout() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(5_000).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    stall_inventory(&engine.adapter);
    engine
        .adapter
        .seams
        .lock()
        .unwrap()
        .effects
        .reads
        .accessibility_windows
        .push(window("w-1", "Duplicate", false));
    let error = engine.read(&app, None, &deadline).unwrap_err();
    assert_eq!(error.code, RefusalCode::Timeout);
    assert_eq!(error.details.unwrap()["retryable"], true);
}

#[test]
fn ax_inventory_failure_keeps_known_windows_in_observation() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(5_000).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    let before = engine.model(&app, None, &deadline).unwrap();
    stall_inventory(&engine.adapter);
    engine
        .adapter
        .seams
        .lock()
        .unwrap()
        .effects
        .reads
        .accessibility_error = Some(AdapterError::timeout("AXWindows timed out"));
    let partial = engine.model(&app, None, &deadline).unwrap();
    assert_eq!(partial.windows, before.windows);
    let truncated = partial.truncated.unwrap();
    assert_eq!(truncated.reason, CG_STALL_REASON);
    assert_eq!(truncated.nodes_read, 0);
}

#[test]
fn ax_windows_reuse_their_cg_bound_ids_and_keep_unseen_windows_in_history() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(5_000).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    let before = engine.model(&app, None, &deadline).unwrap();
    let main = before
        .windows
        .iter()
        .find(|window| window.title == "Main")
        .unwrap()
        .id;
    stall_inventory(&engine.adapter);
    let observed = engine
        .observe(&app, Some(main), Some(before.version), &deadline)
        .unwrap();
    assert_eq!(
        observed
            .model
            .windows
            .iter()
            .map(|window| window.id)
            .collect::<Vec<_>>(),
        before
            .windows
            .iter()
            .map(|window| window.id)
            .collect::<Vec<_>>()
    );
    assert!(
        matches!(observed.changes, Some(ChangesSince::Changes(changes)) if changes.overflow && changes.records.is_empty())
    );
    assert_saved_partial(&engine, &app, deadline);
}
