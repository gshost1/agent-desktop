use super::*;
use crate::engine::legacy::{
    degraded_inventory::CG_STALL_REASON, engine_impl::cg_read_tests::stall_inventory,
    fake_adapter::FakeAdapter, legacy_home::LegacyHome,
};
use crate::wait::deadline::VirtualClock;
use crate::{AdapterError, ErrorCode, WINDOW_INVENTORY_TIMEOUT_KIND, WindowInfo, WindowKind};
use std::time::Duration;

fn assert_cg_timeout(error: EngineError) {
    assert_eq!(error.code, RefusalCode::Timeout);
    let details = error.details.unwrap();
    assert_eq!(details["kind"], WINDOW_INVENTORY_TIMEOUT_KIND);
    assert_eq!(details["retryable"], true);
}

#[test]
fn a_busy_ax_snapshot_after_cg_stalls_retains_known_windows() {
    let _home = LegacyHome::new();
    let clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(5_000).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    let before = engine.model(&app, None, &deadline).unwrap();
    stall_inventory(&engine.adapter);
    let busy = AdapterError::new(ErrorCode::AppUnresponsive, "AX window is busy")
        .with_details(serde_json::json!({"retryable": true}));
    engine
        .adapter
        .seams
        .lock()
        .unwrap()
        .effects
        .reads
        .snapshot_errors = vec![busy; 40].into();
    let observed = engine
        .observe(&app, None, Some(before.version), &deadline)
        .unwrap();
    assert_eq!(observed.model.windows, before.windows);
    assert_eq!(observed.model.truncated.unwrap().reason, CG_STALL_REASON);
    assert!(matches!(observed.changes, Some(ChangesSince::Changes(changes)) if changes.overflow));
    assert!(clock.elapsed() < Duration::from_secs(4));
}

#[test]
fn locate_without_a_match_in_stalled_inventory_returns_retryable_timeout() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(5_000).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    let locator = EngineLocator::Match {
        name: None,
        text: Some("Other".into()),
        role: None,
        within: None,
        nth: None,
        after: None,
    };
    let absent = engine.locate(&app, &locator, &deadline).unwrap_err();
    assert_eq!(absent.code, RefusalCode::LocateNotFound);
    stall_inventory(&engine.adapter);
    assert_cg_timeout(engine.locate(&app, &locator, &deadline).unwrap_err());
}

#[test]
fn wait_polls_again_after_a_failed_ax_read_during_a_cg_stall() {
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
        .ax
        .errors
        .push_back(AdapterError::timeout("first AX poll timed out"));
    let outcome = engine
        .wait(
            &app,
            &WaitCondition::Text {
                text: "Ready".into(),
            },
            &deadline,
        )
        .unwrap();
    assert!(outcome.met);
    assert_eq!(clock.elapsed(), Duration::from_millis(2_140));
}

#[test]
fn ax_list_failure_preserves_app_not_found_after_process_exit() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(5_000).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    stall_inventory(&engine.adapter);
    {
        let mut seams = engine.adapter.seams.lock().unwrap();
        let ax = &mut seams.effects.reads.ax;
        ax.process_exits = true;
        ax.errors
            .push_back(AdapterError::timeout("AXWindows did not answer"));
    }
    let error = engine.read(&app, None, &deadline).unwrap_err();
    assert_eq!(error.code, RefusalCode::AppNotFound);
}

#[test]
fn a_process_that_exits_after_a_successful_ax_list_is_not_found() {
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
        .ax
        .process_exits = true;
    let error = engine.read(&app, None, &deadline).unwrap_err();
    assert_eq!(error.code, RefusalCode::AppNotFound);
    assert!(engine.adapter.reads.lock().unwrap().is_empty());
}

#[test]
fn ax_snapshot_app_not_found_is_preserved_when_the_process_exited() {
    assert_ax_snapshot_app_not_found(true);
}

#[test]
fn ax_snapshot_app_not_found_is_retryable_when_the_process_is_alive() {
    assert_ax_snapshot_app_not_found(false);
}

fn assert_ax_snapshot_app_not_found(process_exits: bool) {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(5_000).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    stall_inventory(&engine.adapter);
    {
        let mut seams = engine.adapter.seams.lock().unwrap();
        seams
            .effects
            .reads
            .snapshot_errors
            .push_back(AdapterError::new(
                ErrorCode::AppNotFound,
                "snapshot lost its owner",
            ));
        if process_exits {
            seams.effects.on_read = Some(|adapter| *adapter.started_ms.lock().unwrap() = None);
        }
    }
    let error = engine.read(&app, None, &deadline).unwrap_err();
    if process_exits {
        assert_eq!(error.code, RefusalCode::AppNotFound);
    } else {
        assert_cg_timeout(error);
    }
}

#[test]
fn ax_window_with_a_different_pid_is_refused() {
    assert_invalid_ax_window(|window| window.pid = (window.pid.get() + 1).into());
}

#[test]
fn ax_window_with_a_different_process_instance_is_refused() {
    assert_invalid_ax_window(|window| window.process_instance = Some("another instance".into()));
}

#[test]
fn ax_snapshot_roles_preserve_dialog_and_sheet_kinds() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(5_000).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    {
        let mut trees = engine.adapter.trees.lock().unwrap();
        trees.get_mut("w-1").unwrap().role = "dialog".into();
        trees.get_mut("w-2").unwrap().role = "sheet".into();
    }
    stall_inventory(&engine.adapter);
    let windows = engine.adapter.windows.lock().unwrap().clone();
    engine
        .adapter
        .seams
        .lock()
        .unwrap()
        .effects
        .reads
        .ax
        .windows = windows;
    assert!(
        !engine
            .search(&app, "Ready", None, &deadline)
            .unwrap()
            .hits
            .is_empty()
    );
    engine
        .with_state(&app, deadline, |_, state, _| {
            let model = state.history.latest().unwrap();
            let kinds: Vec<_> = model.windows.iter().map(|window| window.kind).collect();
            assert_eq!(kinds, [WindowKind::Dialog, WindowKind::Sheet]);
            Ok(())
        })
        .unwrap();
}

#[test]
fn native_ax_popover_keeps_its_engine_kind_with_a_window_snapshot_role() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(5_000).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .get_mut("w-1")
        .unwrap()
        .role = "window".into();
    stall_inventory(&engine.adapter);
    engine
        .adapter
        .seams
        .lock()
        .unwrap()
        .effects
        .reads
        .ax
        .surface_kinds
        .insert("w-1".into(), "popover".into());
    let observed = engine.observe(&app, None, None, &deadline).unwrap();
    assert_eq!(observed.model.windows[0].kind, WindowKind::Popover);
}

#[test]
fn unknown_ax_kind_keeps_the_previous_alert_kind_on_a_fresh_snapshot() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(5_000).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .get_mut("w-1")
        .unwrap()
        .role = "dialog".into();
    stall_inventory(&engine.adapter);
    engine
        .adapter
        .seams
        .lock()
        .unwrap()
        .effects
        .reads
        .ax
        .surface_kinds
        .insert("w-1".into(), "alert".into());
    let before = engine.observe(&app, None, None, &deadline).unwrap();
    assert_eq!(before.model.windows[0].kind, WindowKind::Alert);

    {
        let mut seams = engine.adapter.seams.lock().unwrap();
        seams.effects.reads.ax.surface_kinds.clear();
        seams.effects.reads.ax.windows[0].title = "New title from AX".into();
    }
    let after = engine.observe(&app, None, None, &deadline).unwrap();
    let window = &after.model.windows[0];
    assert_eq!(window.id, before.model.windows[0].id);
    assert_eq!(window.title, "New title from AX");
    assert_eq!(window.kind, WindowKind::Alert);
}

fn assert_invalid_ax_window(change: impl FnOnce(&mut WindowInfo)) {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(5_000).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    stall_inventory(&engine.adapter);
    change(
        &mut engine
            .adapter
            .seams
            .lock()
            .unwrap()
            .effects
            .reads
            .ax
            .windows[0],
    );
    assert_cg_timeout(engine.read(&app, None, &deadline).unwrap_err());
}
