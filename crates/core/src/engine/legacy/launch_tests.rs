use crate::engine::legacy::{
    fake_adapter::{FakeAdapter, app as app_info},
    legacy_engine::LegacyEngine,
    legacy_home::LegacyHome,
};
use crate::system::launch_result::LaunchResult;
use crate::wait::deadline::{VirtualClock, sleep};
use crate::{
    AdapterError, Deadline, DeliverySemantics, Engine, RefusalCode, SURFACE_RESOLUTION_TIMEOUT_KIND,
};
use crate::{ProcessId, refs::refs_test_support::TempDir, storage::state_file::StateFile};
use std::time::Duration;

fn started_launch() -> LaunchResult {
    let info = app_info();
    LaunchResult {
        app: info.name,
        pid: info.pid,
        process_instance: info.process_instance,
        window: None,
        renderer: None,
        cdp: None,
        notes: Default::default(),
    }
}

fn timed_out_launch() -> AdapterError {
    AdapterError::timeout("Window inventory elapsed after launch")
        .with_disposition(DeliverySemantics::DeliveredUnverified)
}

fn focus_verification_timeout() -> AdapterError {
    AdapterError::timeout("Application did not become frontmost")
        .with_details(serde_json::json!({ "kind": "focus_verification" }))
        .with_disposition(DeliverySemantics::DeliveredUnverified)
}

fn surface_timeout() -> AdapterError {
    AdapterError::timeout("Accessibility surface resolution exceeded its absolute deadline")
        .with_details(serde_json::json!({ "kind": SURFACE_RESOLUTION_TIMEOUT_KIND }))
}

#[test]
fn launch_asks_the_adapter_to_activate_the_app() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let adapter = FakeAdapter::new();
    adapter.seams.lock().unwrap().effects.system.launch.result = Some(Ok(started_launch()));
    let engine = LegacyEngine::new(adapter);

    engine
        .launch(&app_info().name, &Deadline::standard().unwrap())
        .unwrap();

    let presentations = &engine
        .adapter
        .seams
        .lock()
        .unwrap()
        .effects
        .system
        .launch
        .attempts
        .presentations;
    assert_eq!(presentations.len(), 1);
    assert!(presentations[0].activate);
}

#[test]
fn cold_launch_reserves_time_and_waits_for_a_readable_window() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let adapter = FakeAdapter::new();
    {
        let mut seams = adapter.seams.lock().unwrap();
        seams.effects.system.launch.result = Some(Ok(started_launch()));
        seams.effects.on_read = Some(|_| {
            assert!(Deadline::standard().unwrap().remaining_ms() <= 1_000);
        });
        seams.effects.system.window_lists.push_back(Vec::new());
        seams
            .effects
            .reads
            .snapshot_errors
            .push_back(AdapterError::timeout("First window was not yet readable"));
    }
    let engine = LegacyEngine::new(adapter);
    let app = engine
        .launch(&app_info().name, &Deadline::after(5_000).unwrap())
        .unwrap();
    assert_eq!(app.pid, i32::try_from(app_info().pid).unwrap());
    assert_eq!(*engine.adapter.reads.lock().unwrap(), ["w-1", "w-1"]);
    let seams = engine.adapter.seams.lock().unwrap();
    assert_eq!(
        seams.effects.system.launch.attempts.budgets,
        [(4_250, 4_250)]
    );
}

#[test]
fn launch_recovers_a_started_process_after_window_inventory_times_out() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let adapter = FakeAdapter::new();
    adapter.seams.lock().unwrap().effects.system.launch.result = Some(Err(timed_out_launch()));
    let engine = LegacyEngine::new(adapter);
    let app = engine
        .launch(&app_info().name, &Deadline::after(12_000).unwrap())
        .unwrap();
    assert_eq!(
        app.started_ms,
        engine.adapter.started_ms.lock().unwrap().unwrap()
    );
    assert_eq!(*engine.adapter.reads.lock().unwrap(), ["w-1"]);
    let seams = engine.adapter.seams.lock().unwrap();
    assert_eq!(
        seams.effects.system.launch.attempts.budgets,
        [(11_250, 11_250)]
    );
}

#[test]
fn launch_recovers_a_running_app_when_attaching_cannot_read_its_windows() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let adapter = FakeAdapter::new();
    adapter.windows.lock().unwrap().clear();
    adapter.seams.lock().unwrap().effects.system.launch.result = Some(Err(AdapterError::timeout(
        "Window inventory elapsed during attach",
    )
    .with_details(serde_json::json!({ "kind": crate::WINDOW_INVENTORY_TIMEOUT_KIND }))
    .unsent()));
    let engine = LegacyEngine::new(adapter);
    let deadline = Deadline::after(5_000).unwrap();

    let app = engine.launch(&app_info().name, &deadline).unwrap();

    assert_eq!(app.pid, i32::try_from(app_info().pid).unwrap());
    assert!(!deadline.is_expired());
    assert_eq!(
        engine
            .adapter
            .seams
            .lock()
            .unwrap()
            .effects
            .system
            .launch
            .attempts
            .budgets
            .len(),
        1
    );
}

#[test]
fn launch_recovers_identity_after_the_adapter_uses_all_its_budget() {
    let _home = LegacyHome::new();
    let clock = VirtualClock::freeze();
    let adapter = FakeAdapter::new();
    {
        let mut seams = adapter.seams.lock().unwrap();
        seams.effects.system.launch.result = Some(Err(timed_out_launch()));
        seams.effects.system.launch.consumes_budget = true;
    }
    let engine = LegacyEngine::new(adapter);
    engine.adapter.windows.lock().unwrap().clear();
    let deadline = Deadline::after(5_000).unwrap();
    let app = engine.launch(&app_info().name, &deadline).unwrap();
    assert_eq!(app.pid, i32::try_from(app_info().pid).unwrap());
    assert_eq!(clock.elapsed(), Duration::from_millis(4_250));
    assert_eq!(deadline.remaining_ms(), 750);
    assert!(!deadline.is_expired());
    assert!(engine.adapter.reads.lock().unwrap().is_empty());
}

#[test]
fn launch_returns_the_identified_app_when_its_window_surface_times_out() {
    let _home = LegacyHome::new();
    let clock = VirtualClock::freeze();
    let adapter = FakeAdapter::new();
    {
        let mut seams = adapter.seams.lock().unwrap();
        seams.effects.system.launch.result = Some(Err(surface_timeout().unsent()));
        seams.effects.reads.snapshot_errors = vec![surface_timeout(); 3].into();
        seams.effects.on_read = Some(|_| sleep(Deadline::standard().unwrap().remaining()));
    }
    let engine = LegacyEngine::new(adapter);
    let deadline = Deadline::after(5_000).unwrap();

    let app = engine.launch(&app_info().name, &deadline).unwrap();

    assert_eq!(app.pid, i32::try_from(app_info().pid).unwrap());
    assert_eq!(
        Some(app.started_ms),
        *engine.adapter.started_ms.lock().unwrap()
    );
    assert_eq!(*engine.adapter.reads.lock().unwrap(), ["w-1", "w-1", "w-1"]);
    assert_eq!(clock.elapsed(), Duration::from_secs(3));
    assert!(!deadline.is_expired());
}

#[test]
fn windowless_launch_succeeds_after_at_most_three_seconds() {
    for (budget_ms, window_wait) in [
        (5_000, Duration::from_secs(3)),
        (1_250, Duration::from_micros(937_500)),
    ] {
        let _home = LegacyHome::new();
        let clock = VirtualClock::freeze();
        let adapter = FakeAdapter::new();
        adapter.windows.lock().unwrap().clear();
        adapter.seams.lock().unwrap().effects.system.launch.result = Some(Ok(started_launch()));
        let engine = LegacyEngine::new(adapter);
        let deadline = Deadline::after(budget_ms).unwrap();
        let app = engine.launch(&app_info().name, &deadline).unwrap();
        assert_eq!(clock.elapsed(), window_wait);
        assert!(!deadline.is_expired());
        assert!(
            engine
                .windows(&app, &Deadline::standard().unwrap())
                .unwrap()
                .is_empty()
        );
        assert!(engine.adapter.reads.lock().unwrap().is_empty());
    }
}

#[test]
fn launch_checks_readiness_without_running_state_pruning() {
    let _home = LegacyHome::new();
    let clock = VirtualClock::freeze();
    let root = TempDir::new();
    let folder = StateFile::at(root.path().join("engine/legacy/90-10/state.json"));
    folder.write(b"{}").unwrap();
    let adapter = FakeAdapter::new();
    {
        let mut seams = adapter.seams.lock().unwrap();
        seams.effects.system.launch.result = Some(Ok(started_launch()));
        seams.effects.reads.other_processes.insert(
            ProcessId::new(90),
            Err(AdapterError::timeout("Slow process probe")),
        );
    }
    let engine = LegacyEngine::new(adapter).with_state_root(root.path().into());
    let deadline = Deadline::after(100).unwrap();
    let app = engine.launch(&app_info().name, &deadline).unwrap();
    assert_eq!(clock.elapsed(), Duration::ZERO);
    assert_eq!(*engine.adapter.reads.lock().unwrap(), ["w-1"]);

    engine
        .adapter
        .seams
        .lock()
        .unwrap()
        .effects
        .reads
        .other_processes
        .clear();
    engine.windows(&app, &deadline).unwrap();
    assert!(!folder.path().is_file());
}

#[test]
fn launch_still_fails_when_no_process_started() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    for timeout in [timed_out_launch(), surface_timeout().unsent()] {
        let adapter = FakeAdapter::new();
        *adapter.started_ms.lock().unwrap() = None;
        adapter.seams.lock().unwrap().effects.system.launch.result = Some(Err(timeout));
        let engine = LegacyEngine::new(adapter);
        let error = engine
            .launch(&app_info().name, &Deadline::standard().unwrap())
            .unwrap_err();
        assert_eq!(error.code, RefusalCode::Timeout);
        assert!(engine.adapter.reads.lock().unwrap().is_empty());
    }
}

#[test]
fn a_focus_verification_timeout_is_not_recovered_as_a_window_timeout() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let adapter = FakeAdapter::new();
    adapter.seams.lock().unwrap().effects.system.launch.result =
        Some(Err(focus_verification_timeout()));
    let engine = LegacyEngine::new(adapter);

    let error = engine
        .launch(&app_info().name, &Deadline::standard().unwrap())
        .unwrap_err();

    assert_eq!(error.code, RefusalCode::Timeout);
    assert_eq!(
        error
            .details
            .as_ref()
            .map(|details| details["kind"].as_str()),
        Some(Some("focus_verification"))
    );
    assert!(
        engine
            .adapter
            .seams
            .lock()
            .unwrap()
            .effects
            .system
            .launch
            .attempts
            .focus
            .processes
            .is_empty()
    );
    assert!(engine.adapter.reads.lock().unwrap().is_empty());
}

#[test]
fn a_recovered_launch_verifies_activation_before_reporting_success() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let adapter = FakeAdapter::new();
    adapter.seams.lock().unwrap().effects.system.launch.result = Some(Err(timed_out_launch()));
    let engine = LegacyEngine::new(adapter);

    engine
        .launch(&app_info().name, &Deadline::after(5_000).unwrap())
        .unwrap();

    let seams = engine.adapter.seams.lock().unwrap();
    let focused = &seams.effects.system.launch.attempts.focus.processes;
    assert_eq!(focused.len(), 1);
    assert_eq!(focused[0].pid, app_info().pid);
    assert_eq!(focused[0].instance, "fixture-instance");
}

#[test]
fn a_recovered_launch_returns_focus_verification_failure_instead_of_success() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let adapter = FakeAdapter::new();
    {
        let system = &mut adapter.seams.lock().unwrap().effects.system;
        system.launch.result = Some(Err(timed_out_launch()));
        system
            .launch
            .attempts
            .focus
            .results
            .push_back(Err(focus_verification_timeout()));
    }
    let engine = LegacyEngine::new(adapter);

    let error = engine
        .launch(&app_info().name, &Deadline::after(5_000).unwrap())
        .unwrap_err();

    assert_eq!(error.code, RefusalCode::Timeout);
    assert_eq!(
        error
            .details
            .as_ref()
            .map(|details| details["kind"].as_str()),
        Some(Some("focus_verification"))
    );
    assert_eq!(
        engine
            .adapter
            .seams
            .lock()
            .unwrap()
            .effects
            .system
            .launch
            .attempts
            .focus
            .processes
            .len(),
        1
    );
}
