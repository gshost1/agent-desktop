use crate::engine::legacy::{
    fake_adapter::{FakeAdapter, tree},
    legacy_engine::LegacyEngine,
};
use crate::refs::refs_test_support::HomeGuard;
use crate::wait::deadline::VirtualClock;
use crate::{AppId, Deadline, Engine, NodeId, RefusalCode, Target, WaitCondition};

fn fixture() -> (LegacyEngine<FakeAdapter>, AppId, Deadline) {
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(450).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    (engine, app, deadline)
}

#[test]
fn unknown_id_is_refused_for_gone_focus_and_state_before_observation() {
    let _home = HomeGuard::new();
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
    let _home = HomeGuard::new();
    let _clock = VirtualClock::freeze();
    let (engine, app, deadline) = fixture();
    let id = engine.search(&app, "Other", None, &deadline).unwrap()[0]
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

#[test]
fn text_wait_reads_an_unfocused_on_screen_window_again() {
    let _home = HomeGuard::new();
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
