use crate::engine::legacy::legacy_home::LegacyHome;
use crate::engine::legacy::{
    fake_adapter::{FakeAdapter, tree},
    legacy_engine::LegacyEngine,
};
use crate::wait::deadline::VirtualClock;
use crate::{Deadline, Engine, WaitCondition};
use std::time::Duration;

fn fixture() -> (LegacyEngine<FakeAdapter>, crate::AppId) {
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::standard().unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    (engine, app)
}

#[test]
fn a_timed_out_wait_leaves_the_final_read_reserve() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app) = fixture();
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
