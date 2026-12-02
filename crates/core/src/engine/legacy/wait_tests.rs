use crate::adapter::minimal_accessibility_node as node;
use crate::engine::legacy::legacy_home::LegacyHome;
use crate::engine::legacy::{
    fake_adapter::{FakeAdapter, tree, window},
    legacy_engine::LegacyEngine,
};
use crate::wait::deadline::VirtualClock;
use crate::{
    AdapterError, AppId, Deadline, Engine, EngineLocator, NodeId, RefusalCode, Target,
    WINDOW_INVENTORY_TIMEOUT_KIND, WaitCondition,
};
use std::time::Duration;

fn named(name: &str) -> EngineLocator {
    EngineLocator::Match {
        name: Some(name.into()),
        role: None,
        text: None,
        within: None,
        nth: None,
        after: None,
    }
}

fn fixture() -> (LegacyEngine<FakeAdapter>, AppId, Deadline) {
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(450).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    (engine, app, deadline)
}

#[test]
fn unknown_id_is_refused_for_gone_focus_and_state_before_observation() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app, deadline) = fixture();
    let unknown = Target::Id { id: NodeId(1) };
    for condition in [
        WaitCondition::Gone {
            target: unknown.clone(),
        },
        WaitCondition::Focus {
            target: unknown.clone(),
        },
        WaitCondition::State {
            target: unknown,
            state: "enabled".into(),
        },
    ] {
        let error = engine.wait(&app, &condition, &deadline).unwrap_err();
        assert_eq!(error.code, RefusalCode::StaleRef);
    }
    assert!(engine.adapter.reads.lock().unwrap().is_empty());
}

#[test]
fn a_known_id_that_disappears_still_satisfies_gone() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app, deadline) = fixture();
    let id = engine.search(&app, "Other", None, &deadline).unwrap().hits[0]
        .id
        .unwrap();
    engine
        .adapter
        .windows
        .lock()
        .unwrap()
        .retain(|window| window.id != "w-2");
    let outcome = engine
        .wait(
            &app,
            &WaitCondition::Gone {
                target: Target::Id { id },
            },
            &deadline,
        )
        .unwrap();
    assert!(outcome.met);
}

fn truncated_without_run() -> crate::AccessibilityNode {
    let mut root = tree("Ready", "axtok1:run");
    let group = &mut root.children[0];
    group.children.remove(1);
    group.children_count = Some(3);
    group.subtree_truncated = true;
    root
}

#[test]
fn a_gone_wait_never_trusts_a_target_missing_from_a_truncated_read() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app, deadline) = fixture();
    let id = engine.locate(&app, &named("Run"), &deadline).unwrap()[0];
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("w-1".into(), truncated_without_run());

    let outcome = engine
        .wait(
            &app,
            &WaitCondition::Gone {
                target: Target::Id { id },
            },
            &deadline,
        )
        .unwrap();

    assert!(!outcome.met);
    assert!(outcome.changes.overflow);
}

fn truncated_with_run() -> crate::AccessibilityNode {
    let mut root = tree("Ready", "axtok1:run");
    let group = &mut root.children[0];
    group.children[1].presentation.states = vec!["enabled".into()];
    group.children_count = Some(3);
    group.subtree_truncated = true;
    root
}

#[test]
fn a_state_wait_never_trusts_a_unique_locator_match_inside_a_truncated_read() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app, deadline) = fixture();
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("w-1".into(), truncated_with_run());

    let outcome = engine
        .wait(
            &app,
            &WaitCondition::State {
                target: Target::Locate {
                    locator: named("Run"),
                },
                state: "enabled".into(),
            },
            &deadline,
        )
        .unwrap();

    assert!(!outcome.met);
    assert!(outcome.changes.overflow);
}

#[test]
fn a_gone_wait_succeeds_after_history_and_the_node_table_evict_the_id() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app, deadline) = fixture();
    let id = engine.search(&app, "Ready", None, &deadline).unwrap().hits[0]
        .id
        .unwrap();
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .get_mut("w-1")
        .unwrap()
        .children
        .clear();
    let mut version = 0;
    for index in 0..12 {
        engine.adapter.windows.lock().unwrap()[0].title = format!("Main {index}");
        version = engine.model(&app, None, &deadline).unwrap().version;
    }
    engine
        .with_state(&app, deadline, |_, state, _| {
            assert!(!state.history.held_ids().contains(&id));
            assert!(!state.table.knows(id));
            Ok(())
        })
        .unwrap();
    engine.adapter.reads.lock().unwrap().clear();
    let gone = |id| {
        engine.wait(
            &app,
            &WaitCondition::Gone {
                target: Target::Id { id },
            },
            &deadline,
        )
    };
    let outcome = gone(id).unwrap();
    assert!(outcome.met);
    assert_eq!(outcome.version, version);
    assert_eq!(
        gone(NodeId(id.0 + 10_000)).unwrap_err().code,
        RefusalCode::StaleRef
    );
    assert!(engine.adapter.reads.lock().unwrap().is_empty());
}

#[test]
fn text_wait_reads_an_unfocused_on_screen_window_again() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app, deadline) = fixture();
    engine.model(&app, None, &deadline).unwrap();
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("w-2".into(), tree("Second window text", "axtok1:other"));
    let found = engine
        .wait(
            &app,
            &WaitCondition::Text {
                text: "Second window text".into(),
            },
            &deadline,
        )
        .unwrap();
    assert!(found.met);
    assert_eq!(found.elapsed_ms, 0);
    assert_eq!(*engine.adapter.reads.lock().unwrap(), ["w-1", "w-1", "w-2"]);
}

#[test]
fn a_text_wait_observes_a_newly_opened_menu() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app, deadline) = fixture();
    engine.model(&app, None, &deadline).unwrap();
    let mut menubar = node("menubar", "Menu bar");
    menubar.children.push(node("menuitem", "File"));
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("menubar".into(), menubar);

    let found = engine
        .wait(
            &app,
            &WaitCondition::Text {
                text: "File".into(),
            },
            &deadline,
        )
        .unwrap();

    assert!(found.met);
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
        1
    );
}

#[test]
fn a_met_wait_reports_the_net_change_since_it_started() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app, deadline) = fixture();
    let before = engine.model(&app, None, &deadline).unwrap();
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("w-2".into(), tree("Second window text", "axtok1:other"));
    let found = engine
        .wait(
            &app,
            &WaitCondition::Text {
                text: "Second window text".into(),
            },
            &deadline,
        )
        .unwrap();
    assert!(found.met);
    assert_eq!(found.changes.from, before.version);
    assert_eq!(found.changes.to, found.version);
    assert!(found.version > before.version);
    assert!(!found.changes.records.is_empty());
    let after = engine.model(&app, None, &deadline).unwrap();
    assert_eq!(
        crate::engine::model::apply(&before, &found.changes.records, found.version).unwrap(),
        after
    );
}

#[test]
fn a_wait_met_without_any_change_reports_an_empty_change_set() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app, deadline) = fixture();
    let condition = WaitCondition::Text {
        text: "Other".into(),
    };
    let first = engine.wait(&app, &condition, &deadline).unwrap();
    let again = engine.wait(&app, &condition, &deadline).unwrap();
    assert!(first.met && again.met);
    assert_eq!(again.changes.from, first.version);
    assert_eq!(again.changes.to, again.version);
    assert!(again.changes.records.is_empty());
}

#[test]
fn a_wait_over_a_cg_truncated_read_reports_overflowing_changes() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app, deadline) = fixture();
    {
        let mut seams = engine.adapter.seams.lock().unwrap();
        let reads = &mut seams.effects.reads;
        reads.inventory_errors = vec![
            (
                AdapterError::timeout("CoreGraphics window inventory stalled").with_details(
                    serde_json::json!({ "kind": WINDOW_INVENTORY_TIMEOUT_KIND, "retryable": true }),
                ),
                false,
            );
            8
        ]
        .into();
        reads.ax.windows = vec![window("w-1", "Main", true)];
    }
    let outcome = engine
        .wait(
            &app,
            &WaitCondition::Text {
                text: "never present".into(),
            },
            &deadline,
        )
        .unwrap();
    assert!(!outcome.met);
    assert!(outcome.changes.overflow);
}

#[test]
fn a_timed_out_wait_leaves_the_final_read_reserve() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app, _) = fixture();
    let deadline = Deadline::after(1_000).unwrap();

    let outcome = engine
        .wait(
            &app,
            &WaitCondition::Text {
                text: "never present".into(),
            },
            &deadline,
        )
        .unwrap();

    assert!(!outcome.met);
    assert!(
        deadline.remaining() >= Duration::from_millis(240),
        "remaining {:?}",
        deadline.remaining()
    );
    assert!(outcome.elapsed_ms <= 760, "elapsed {}", outcome.elapsed_ms);
}

#[test]
fn a_timed_out_wait_reply_prints_the_delta_before_the_command_deadline() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(1_000).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    let before = engine.model(&app, None, &deadline).unwrap();
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("w-1".into(), tree("Changed", "axtok1:run"));
    let mut state = crate::MemorySessionState::new();
    crate::SessionState::set_current_app(&mut state, &app);
    crate::SessionState::record_view(&mut state, &before);
    let mut ctx = crate::commands::verbs::context::VerbContext {
        engine: &engine,
        session: &mut state,
        deadline: &deadline,
        app: None,
    };

    let error = crate::commands::verbs::verb::Verb::Wait(
        crate::commands::verbs::wait_spec::WaitSpec::Text("never present".into()),
    )
    .execute(&mut ctx)
    .unwrap_err();

    assert_eq!(error.code, "wait_timeout");
    let text = error.text();
    assert!(text.contains("Ready") && text.contains("Changed"), "{text}");
    assert!(
        deadline.remaining() >= Duration::from_millis(200),
        "remaining {:?}",
        deadline.remaining()
    );
}
