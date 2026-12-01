use crate::adapter::minimal_accessibility_node as node;
use crate::engine::legacy::{
    fake_adapter::FakeAdapter, legacy_engine::LegacyEngine, legacy_home::LegacyHome,
};
use crate::wait::deadline::VirtualClock;
use crate::{
    AdapterError, Deadline, Engine, EngineAction, EngineLocator, ErrorCode, PointerButton,
    RefusalCode, SURFACE_RESOLUTION_TIMEOUT_KIND, Target, WINDOW_INVENTORY_TIMEOUT_KIND,
};
use serde_json::json;

#[test]
fn windows_retries_an_adapter_attempt_that_spent_its_own_budget() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(2_000).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    {
        let mut seams = engine.adapter.seams.lock().unwrap();
        let reads = &mut seams.effects.reads;
        reads.inventory_errors.push_back((
            AdapterError::timeout("Global inventory unstable")
                .with_details(json!({ "kind": "global_window_inventory_unstable" })),
            true,
        ));
    }

    assert_eq!(engine.windows(&app, &deadline).unwrap().len(), 2);
    assert_eq!(
        engine
            .adapter
            .seams
            .lock()
            .unwrap()
            .effects
            .reads
            .inventory_reads,
        2
    );
    assert_eq!(deadline.remaining_ms(), 850);
}

#[test]
fn windows_retries_a_tagged_inventory_timeout_regardless_of_its_message() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(2_000).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    engine
        .adapter
        .seams
        .lock()
        .unwrap()
        .effects
        .reads
        .inventory_errors
        .push_back((
            AdapterError::timeout("Window inventory elapsed")
                .with_details(json!({ "kind": WINDOW_INVENTORY_TIMEOUT_KIND })),
            true,
        ));

    assert_eq!(engine.windows(&app, &deadline).unwrap().len(), 2);
    assert!(deadline.remaining_ms() > 0);
}

#[test]
fn windows_retries_a_surface_timeout_only_when_the_caller_has_budget_left() {
    for (budget, expected_reads) in [(500, 1), (2_000, 2)] {
        let _home = LegacyHome::new();
        let _clock = VirtualClock::freeze();
        let engine = LegacyEngine::new(FakeAdapter::new());
        let deadline = Deadline::after(budget).unwrap();
        let app = engine.apps(&deadline).unwrap().remove(0);
        engine
            .adapter
            .seams
            .lock()
            .unwrap()
            .effects
            .reads
            .inventory_errors
            .push_back((
                AdapterError::timeout("The attempt used its AX read budget")
                    .with_details(json!({ "kind": SURFACE_RESOLUTION_TIMEOUT_KIND })),
                true,
            ));

        let windows = engine.windows(&app, &deadline);

        if expected_reads == 1 {
            assert_eq!(windows.unwrap_err().code, RefusalCode::Timeout);
            assert!(deadline.is_expired());
        } else {
            assert_eq!(windows.unwrap().len(), 2);
            assert_eq!(deadline.remaining_ms(), 850);
        }
        assert_eq!(
            engine
                .adapter
                .seams
                .lock()
                .unwrap()
                .effects
                .reads
                .inventory_reads,
            expected_reads
        );
    }
}

#[test]
fn windows_returns_the_last_retryable_error_at_the_deadline() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(200).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    engine
        .adapter
        .seams
        .lock()
        .unwrap()
        .effects
        .reads
        .inventory_errors = [
        AdapterError::timeout("first read"),
        AdapterError::new(ErrorCode::AppUnresponsive, "last read"),
    ]
    .map(|error| (error.with_details(json!({ "retryable": true })), false))
    .into();

    let error = engine.windows(&app, &deadline).unwrap_err();
    assert_eq!(error.code, RefusalCode::AppUnresponsive);
    assert_eq!(error.message, "last read");
    assert_eq!(
        engine
            .adapter
            .seams
            .lock()
            .unwrap()
            .effects
            .reads
            .inventory_reads,
        2
    );
    assert!(deadline.is_expired());
}

#[test]
fn windows_returns_a_nonretryable_error_without_sleep_or_another_read() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(200).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    engine
        .adapter
        .seams
        .lock()
        .unwrap()
        .effects
        .reads
        .inventory_errors
        .push_back((
            AdapterError::new(ErrorCode::PermDenied, "access denied"),
            false,
        ));

    let error = engine.windows(&app, &deadline).unwrap_err();
    assert_eq!(error.code, RefusalCode::PermDenied);
    assert_eq!(
        engine
            .adapter
            .seams
            .lock()
            .unwrap()
            .effects
            .reads
            .inventory_reads,
        1
    );
    assert_eq!(deadline.remaining_ms(), 200);
}

#[test]
fn model_retries_the_window_and_menubar_snapshots() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(1_000).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    let mut menu = node("menubar", "Menu bar");
    menu.children.push(node("menuitem", "File"));
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("menubar".into(), menu);
    {
        let mut seams = engine.adapter.seams.lock().unwrap();
        let reads = &mut seams.effects.reads;
        reads.snapshot_errors.push_back(
            AdapterError::new(ErrorCode::AppUnresponsive, "busy window")
                .with_details(json!({ "kind": "surface_array_incomplete" })),
        );
        reads.menubar.errors.push_back(
            AdapterError::new(ErrorCode::AppUnresponsive, "busy menu")
                .with_details(json!({ "retryable": true })),
        );
    }

    let model = engine.model(&app, None, &deadline).unwrap();
    assert!(!model.windows[0].body.items.is_empty());
    assert!(model.menubar.is_some());
    assert!(model.truncated.is_none());
    assert_eq!(*engine.adapter.reads.lock().unwrap(), ["w-1", "w-1"]);
    assert_eq!(
        engine
            .adapter
            .seams
            .lock()
            .unwrap()
            .effects
            .reads
            .menubar
            .count,
        2
    );
    assert_eq!(deadline.remaining_ms(), 700);
}

#[test]
fn post_action_surface_timeout_retries_the_snapshot_without_another_menu_press() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::standard().unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    engine.adapter.seams.lock().unwrap().effects.on_action = Some(|adapter| {
        adapter
            .seams
            .lock()
            .unwrap()
            .effects
            .reads
            .snapshot_errors
            .push_back(
                AdapterError::timeout("AX read elapsed after press")
                    .with_details(json!({ "kind": SURFACE_RESOLUTION_TIMEOUT_KIND })),
            );
    });
    let target = Target::Locate {
        locator: EngineLocator::MenuPath {
            segments: vec!["File".into()],
        },
    };
    let action = EngineAction::Click {
        count: 1,
        button: PointerButton::Left,
    };

    let outcome = engine.act(&app, &target, &action, &deadline).unwrap();
    assert!(!outcome.changes.overflow);
    assert_eq!(engine.adapter.seams.lock().unwrap().menus.len(), 1);
    assert!(engine.adapter.reads.lock().unwrap().len() > 2);
}

#[test]
fn engine_timing_is_silent_unless_enabled() {
    let test = concat!(
        module_path!(),
        "::post_action_surface_timeout_retries_the_snapshot_without_another_menu_press"
    )
    .trim_start_matches("agent_desktop_core::");
    let mut command = std::process::Command::new(std::env::current_exe().unwrap());
    command.args(["--exact", test, "--nocapture"]);

    let silent = command
        .env_remove("DESKREF_ENGINE_TIMING")
        .output()
        .unwrap();
    assert!(silent.status.success());
    assert!(String::from_utf8_lossy(&silent.stdout).contains("1 passed"));
    assert!(silent.stderr.is_empty(), "{:?}", silent.stderr);

    let enabled = command.env("DESKREF_ENGINE_TIMING", "1").output().unwrap();
    assert!(enabled.status.success());
    let timing = String::from_utf8(enabled.stderr).unwrap();
    for phase in ["inventory", "snapshot", "snapshot_retry", "settle"] {
        assert!(
            timing.lines().any(|line| {
                line.starts_with(&format!("deskref_engine_timing phase={phase} "))
                    && line.contains("elapsed_ms=")
                    && line.contains("remaining_ms=")
            }),
            "{timing}"
        );
    }
}
