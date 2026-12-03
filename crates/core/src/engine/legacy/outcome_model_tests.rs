use crate::adapter::minimal_accessibility_node as node;
use crate::commands::verbs::{context::VerbContext, target_spec::TargetSpec, verb::Verb};
use crate::engine::legacy::{
    fake_adapter::{FakeAdapter, tree},
    legacy_engine::LegacyEngine,
    legacy_home::LegacyHome,
};
use crate::wait::deadline::VirtualClock;
use crate::{
    ActionResult, AppId, Deadline, Engine, EngineAction, EngineLocator, MemorySessionState,
    PointerButton, RoleWord, SessionState, Target, WaitCondition,
};

fn fixture() -> (LegacyEngine<FakeAdapter>, AppId, Deadline) {
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(15_000).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    (engine, app, deadline)
}

fn run_target() -> Target {
    Target::Locate {
        locator: EngineLocator::Match {
            name: Some("Run".into()),
            role: Some("button".into()),
            text: None,
            within: None,
            nth: None,
            after: None,
        },
    }
}

fn click() -> EngineAction {
    EngineAction::Click {
        count: 1,
        button: PointerButton::Left,
    }
}

fn verify_click(engine: &LegacyEngine<FakeAdapter>) {
    *engine.adapter.next_action.lock().unwrap() = Some(Ok(ActionResult::delivered_unverified(
        "click",
    )
    .with_verified_delivery()));
}

fn assert_carried_model(
    engine: &LegacyEngine<FakeAdapter>,
    app: &AppId,
    deadline: Deadline,
    model: Option<&crate::AppModel>,
    version: u64,
) {
    let model = model.expect("the outcome carries its final model");
    assert_eq!(model.version, version);
    engine
        .with_state(app, deadline, |_, state, _| {
            assert_eq!(state.history.latest(), Some(model));
            Ok(())
        })
        .unwrap();
}

#[test]
fn an_action_outcome_carries_the_exact_final_model_and_version() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app, deadline) = fixture();
    verify_click(&engine);

    let outcome = engine
        .act(&app, &run_target(), &click(), &deadline)
        .unwrap();

    assert_carried_model(
        &engine,
        &app,
        deadline,
        outcome.model.as_ref(),
        outcome.changes.to,
    );
}

#[test]
fn a_wait_outcome_carries_the_exact_final_model_and_version() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app, deadline) = fixture();
    engine.model(&app, None, &deadline).unwrap();
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("w-2".into(), tree("Saved", "axtok1:other"));

    let outcome = engine
        .wait(
            &app,
            &WaitCondition::Text {
                text: "Saved".into(),
            },
            &deadline,
        )
        .unwrap();

    assert!(outcome.met);
    assert_carried_model(
        &engine,
        &app,
        deadline,
        outcome.model.as_ref(),
        outcome.version,
    );
    assert_eq!(outcome.changes.to, outcome.version);
}

#[test]
fn an_action_that_adds_a_top_level_menu_prints_it_in_the_reply() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app, deadline) = fixture();
    let mut menubar = node("menubar", "Menu bar");
    menubar.children.push(node("menuitem", "File"));
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("menubar".into(), menubar);
    let before = engine.model(&app, None, &deadline).unwrap();
    verify_click(&engine);
    engine.adapter.seams.lock().unwrap().effects.on_action = Some(|fake| {
        let mut trees = fake.trees.lock().unwrap();
        trees
            .get_mut("menubar")
            .unwrap()
            .children
            .push(node("menuitem", "Extra"));
    });
    let mut session = MemorySessionState::new();
    session.set_current_app(&app);
    session.record_view(&before);
    let mut ctx = VerbContext {
        engine: &engine,
        session: &mut session,
        deadline: &deadline,
        app: None,
    };

    let reply = Verb::Click {
        target: TargetSpec::Name {
            name: "Run".into(),
            role: Some(RoleWord::Button),
            qualifier: None,
        },
        double: false,
        right: false,
    }
    .execute(&mut ctx)
    .unwrap();

    let text = reply.text().unwrap().into_owned();
    assert!(text.contains("Extra"), "{text}");
    assert!(
        engine
            .adapter
            .seams
            .lock()
            .unwrap()
            .effects
            .reads
            .menubar
            .count
            >= 2
    );
}

fn change_then_quit_post_action_read(fake: &FakeAdapter) {
    let action_reads = fake
        .seams
        .lock()
        .unwrap()
        .effects
        .reads_at_action
        .unwrap_or(0);
    let post_action_reads = fake
        .reads
        .lock()
        .unwrap()
        .len()
        .saturating_sub(action_reads);
    match post_action_reads {
        3 => {
            fake.trees.lock().unwrap().get_mut("w-1").unwrap().children[0].children[0]
                .identity
                .name = Some("Changed".into());
        }
        4 => *fake.started_ms.lock().unwrap() = None,
        _ => {}
    }
}

#[test]
fn a_terminal_post_action_read_failure_drops_the_carried_model() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app, deadline) = fixture();
    verify_click(&engine);
    engine.adapter.seams.lock().unwrap().effects.on_action = Some(|fake| {
        fake.seams.lock().unwrap().effects.on_read = Some(change_then_quit_post_action_read);
    });

    let outcome = engine
        .act(&app, &run_target(), &click(), &deadline)
        .unwrap();

    assert!(outcome.model.is_none());
    let action_reads = engine
        .adapter
        .seams
        .lock()
        .unwrap()
        .effects
        .reads_at_action
        .unwrap_or(0);
    assert!(engine.adapter.reads.lock().unwrap().len() > action_reads + 1);
}

fn slow_first_post_action_read(fake: &FakeAdapter) {
    let action_reads = fake
        .seams
        .lock()
        .unwrap()
        .effects
        .reads_at_action
        .unwrap_or(0);
    let post_action_reads = fake
        .reads
        .lock()
        .unwrap()
        .len()
        .saturating_sub(action_reads);
    if post_action_reads == 1 {
        crate::wait::deadline::sleep(std::time::Duration::from_millis(150));
        fake.seams.lock().unwrap().effects.on_read = None;
    }
}

fn menubar_has(model: &crate::AppModel, name: &str) -> bool {
    model.menubar.as_ref().is_some_and(|menubar| {
        menubar
            .items
            .iter()
            .any(|item| matches!(item, crate::Item::Control(control) if control.name == name))
    })
}

#[test]
fn a_settle_completed_inside_a_poll_refreshes_the_carried_menubar() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app, deadline) = fixture();
    let mut menubar = node("menubar", "Menu bar");
    menubar.children.push(node("menuitem", "File"));
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("menubar".into(), menubar);
    engine.model(&app, None, &deadline).unwrap();
    verify_click(&engine);
    engine.adapter.seams.lock().unwrap().effects.on_action = Some(|fake| {
        fake.trees
            .lock()
            .unwrap()
            .get_mut("menubar")
            .unwrap()
            .children
            .push(node("menuitem", "Extra"));
        fake.seams.lock().unwrap().effects.on_read = Some(slow_first_post_action_read);
    });

    let outcome = engine
        .act(&app, &run_target(), &click(), &deadline)
        .unwrap();

    let model = outcome.model.expect("the outcome carries its final model");
    assert!(menubar_has(&model, "Extra"));
}
