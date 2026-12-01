use crate::engine::legacy::{
    fake_adapter::FakeAdapter, legacy_engine::LegacyEngine, legacy_home::LegacyHome,
};
use crate::wait::deadline::{VirtualClock, sleep};
use crate::{
    AdapterError, Anchor, ChangesSince, Deadline, Engine, EngineAction, EngineLocator, ErrorCode,
    PointerButton, RefusalCode, Target, Truncation, WindowKind,
};
use serde_json::json;
use std::time::Duration;

const BUSY_MESSAGE: &str = "Accessibility surface read was incomplete for AXWindows";

fn busy() -> AdapterError {
    AdapterError::new(ErrorCode::AppUnresponsive, BUSY_MESSAGE)
        .with_details(json!({ "retryable": true, "ax_error": -25204 }))
}

fn keep_window_busy(adapter: &FakeAdapter) {
    adapter.seams.lock().unwrap().effects.reads.snapshot_errors = vec![busy(); 6].into();
}

fn assert_truncated(truncated: Option<Truncation>) {
    assert_eq!(
        truncated,
        Some(Truncation {
            nodes_read: 0,
            reason: format!("app_unresponsive: {BUSY_MESSAGE}"),
        })
    );
}

#[test]
fn busy_window_uses_inventory_metadata_and_an_empty_body_when_unseen() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(600).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    {
        let mut windows = engine.adapter.windows.lock().unwrap();
        windows[0].state.is_focused = false;
        windows[1].state.is_focused = true;
        windows[1].state.visible = Some(false);
        windows[1].title = "Busy sheet".into();
    }
    keep_window_busy(&engine.adapter);

    let model = engine.model(&app, None, &deadline).unwrap();
    assert_truncated(model.truncated);
    assert_eq!(model.windows.len(), 2);
    assert_eq!(model.windows[0].body.rows_below, None);
    let sheet = &model.windows[1];
    assert_eq!(sheet.title, "Busy sheet");
    assert_eq!(sheet.kind, WindowKind::Sheet);
    assert!(!sheet.on_screen);
    assert_eq!(sheet.id, sheet.body.id);
    assert!(sheet.body.items.is_empty());
    assert_eq!(sheet.body.rows_below, Some(7));
    assert_eq!(*engine.adapter.reads.lock().unwrap(), ["w-2", "w-2", "w-2"]);
    assert_eq!(deadline.remaining_ms(), 150);
}

#[test]
fn busy_window_clears_every_previous_body_and_preserves_inventory_ids() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(600).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    let initial = engine.model(&app, None, &deadline).unwrap();
    let before = engine
        .model(&app, Some(initial.windows[1].id), &deadline)
        .unwrap();
    assert!(
        before
            .windows
            .iter()
            .all(|window| !window.body.items.is_empty())
    );
    {
        let mut windows = engine.adapter.windows.lock().unwrap();
        windows[0].title = "Renamed".into();
        windows[0].state.minimized = Some(true);
    }
    keep_window_busy(&engine.adapter);

    let model = engine
        .model(&app, Some(before.windows[0].id), &deadline)
        .unwrap();
    assert_truncated(model.truncated);
    assert!(
        model
            .windows
            .iter()
            .all(|window| window.body.items.is_empty())
    );
    assert_eq!(model.windows[0].id, before.windows[0].id);
    assert_eq!(model.windows[1].id, before.windows[1].id);
    assert_eq!(model.windows[0].title, "Renamed");
    assert!(!model.windows[0].on_screen);
    assert_eq!(model.windows[1].body.rows_below, Some(7));

    engine
        .adapter
        .seams
        .lock()
        .unwrap()
        .effects
        .reads
        .snapshot_errors
        .clear();
    let recovered = engine
        .model(
            &app,
            Some(before.windows[0].id),
            &Deadline::standard().unwrap(),
        )
        .unwrap();
    assert!(recovered.truncated.is_none());
    assert!(!recovered.windows[0].body.items.is_empty());
}

#[test]
fn busy_observation_preserves_history_bindings_and_unread_window_contents() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .get_mut("w-2")
        .unwrap()
        .children[0]
        .children[1]
        .identity
        .description = Some("Extra window description".into());
    let deadline = Deadline::after(600).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    let first = engine.model(&app, None, &deadline).unwrap();
    let before = engine
        .model(&app, Some(first.windows[1].id), &deadline)
        .unwrap();
    let saved_bindings = || {
        engine
            .with_state(&app, Deadline::standard().unwrap(), |_, state, _| {
                assert!(!state.descriptions.is_empty());
                Ok(json!([state.refs, state.descriptions]))
            })
            .unwrap()
    };
    let bindings = saved_bindings();
    keep_window_busy(&engine.adapter);
    let cut = engine
        .observe(&app, None, Some(before.version), &deadline)
        .unwrap();
    assert_eq!(cut.model.version, before.version);
    assert_truncated(cut.model.truncated);
    assert!(
        cut.model
            .windows
            .iter()
            .all(|window| window.body.items.is_empty())
    );
    let Some(ChangesSince::Changes(cut_changes)) = cut.changes else {
        panic!("expected overflow");
    };
    assert!(cut_changes.overflow);
    assert_eq!(
        (cut_changes.from, cut_changes.to),
        (before.version, before.version)
    );
    assert!(cut_changes.records.is_empty() && cut_changes.churn.is_empty());
    assert_eq!(saved_bindings(), bindings);

    engine
        .adapter
        .seams
        .lock()
        .unwrap()
        .effects
        .reads
        .snapshot_errors
        .clear();
    let recovered = engine
        .observe(
            &app,
            None,
            Some(before.version),
            &Deadline::standard().unwrap(),
        )
        .unwrap();
    assert_eq!(recovered.model, before);
    let Some(ChangesSince::Changes(changes)) = recovered.changes else {
        panic!("expected a diff against the last readable model");
    };
    assert!(!changes.overflow);
    assert!(changes.records.is_empty() && changes.churn.is_empty());
}

#[test]
fn acting_on_an_older_control_requires_a_fresh_read_of_its_unfocused_window() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(600).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    let extra = engine.windows(&app, &deadline).unwrap()[1].id;
    let before = engine.model(&app, Some(extra), &deadline).unwrap();
    let hits = super::super::query::search(&before, "Run", None);
    let id = hits[0].id.unwrap();
    keep_window_busy(&engine.adapter);
    assert_truncated(engine.model(&app, None, &deadline).unwrap().truncated);

    engine.adapter.reads.lock().unwrap().clear();
    let target = Target::Id { id };
    let action = EngineAction::Click {
        count: 1,
        button: PointerButton::Left,
    };
    let error = engine
        .act(&app, &target, &action, &Deadline::after(200).unwrap())
        .unwrap_err();
    assert_eq!(error.code, RefusalCode::AppUnresponsive);
    assert_eq!(*engine.adapter.reads.lock().unwrap(), ["w-2", "w-2"]);
    assert!(engine.adapter.actions.lock().unwrap().is_empty());

    engine
        .adapter
        .seams
        .lock()
        .unwrap()
        .effects
        .reads
        .snapshot_errors
        .clear();
    let outcome = engine
        .act(&app, &target, &action, &Deadline::standard().unwrap())
        .unwrap();
    assert_eq!(outcome.target, id);
    assert_eq!(engine.adapter.actions.lock().unwrap().len(), 1);
}

#[test]
fn locating_after_fallback_observes_the_unfocused_window_again() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(600).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    let extra = engine.windows(&app, &deadline).unwrap()[1].id;
    let before = engine.model(&app, Some(extra), &deadline).unwrap();
    let hits = super::super::query::search(&before, "Run", None);
    let id = hits[0].id.unwrap();
    keep_window_busy(&engine.adapter);
    assert_truncated(engine.model(&app, None, &deadline).unwrap().truncated);

    let locator = EngineLocator::Match {
        name: Some("Current name".into()),
        role: None,
        text: None,
        within: None,
        nth: None,
        after: None,
    };
    let error = engine
        .locate(&app, &locator, &Deadline::after(200).unwrap())
        .unwrap_err();
    assert_eq!(error.code, RefusalCode::AppUnresponsive);

    engine
        .adapter
        .seams
        .lock()
        .unwrap()
        .effects
        .reads
        .snapshot_errors
        .clear();
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .get_mut("w-2")
        .unwrap()
        .children[0]
        .children[1]
        .identity
        .name = Some("Current name".into());
    assert_eq!(
        engine
            .locate(&app, &locator, &Deadline::standard().unwrap())
            .unwrap(),
        [id]
    );
}

#[test]
fn locate_uses_a_fresh_read_of_an_off_screen_window_named_by_an_older_anchor() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(600).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    let extra = engine.windows(&app, &deadline).unwrap()[1].id;
    let before = engine.model(&app, Some(extra), &deadline).unwrap();
    let id = super::super::query::search(&before, "Run", None)[0]
        .id
        .unwrap();
    engine.adapter.windows.lock().unwrap()[1].state.visible = Some(false);
    keep_window_busy(&engine.adapter);
    assert_truncated(engine.model(&app, None, &deadline).unwrap().truncated);
    engine
        .adapter
        .seams
        .lock()
        .unwrap()
        .effects
        .reads
        .snapshot_errors
        .clear();
    engine.adapter.reads.lock().unwrap().clear();

    let scoped = EngineLocator::Match {
        name: Some("Run".into()),
        role: None,
        text: None,
        within: Some(Anchor::Id { id: extra }),
        nth: None,
        after: None,
    };
    assert_eq!(
        engine
            .locate(&app, &scoped, &Deadline::standard().unwrap())
            .unwrap(),
        [id]
    );
    assert_eq!(*engine.adapter.reads.lock().unwrap(), ["w-2"]);
}

#[test]
fn busy_window_preserves_its_reason_if_a_later_attempt_hits_the_capture_deadline() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(600).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    let mut seams = engine.adapter.seams.lock().unwrap();
    seams.effects.reads.snapshot_errors =
        [busy(), AdapterError::timeout("capture deadline")].into();
    seams.effects.on_read = Some(|adapter| {
        if adapter.reads.lock().unwrap().len() == 2 {
            sleep(Duration::from_millis(300));
        }
    });
    drop(seams);

    let model = engine.model(&app, None, &deadline).unwrap();
    assert_truncated(model.truncated);
}

#[test]
fn busy_window_with_a_process_that_exited_remains_an_error() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(600).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    keep_window_busy(&engine.adapter);
    engine.adapter.seams.lock().unwrap().effects.on_read = Some(|adapter| {
        *adapter.started_ms.lock().unwrap() = None;
    });

    let error = engine.model(&app, None, &deadline).unwrap_err();
    assert_eq!(error.code, RefusalCode::AppNotFound);
}

#[test]
fn busy_window_that_spent_the_operation_deadline_remains_an_error() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(600).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    keep_window_busy(&engine.adapter);
    engine.adapter.seams.lock().unwrap().effects.on_read = Some(|_| {
        sleep(Duration::from_millis(600));
    });

    let error = engine.model(&app, None, &deadline).unwrap_err();
    assert_eq!(error.code, RefusalCode::AppUnresponsive);
    assert_eq!(error.message, BUSY_MESSAGE);
    assert!(deadline.is_expired());
}
