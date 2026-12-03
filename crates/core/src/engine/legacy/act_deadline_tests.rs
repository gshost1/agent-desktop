use super::LegacyEngine;
use crate::adapter::minimal_accessibility_node;
use crate::engine::legacy::fake_adapter::FakeAdapter;
use crate::engine::legacy::legacy_home::LegacyHome;
use crate::wait::deadline::{VirtualClock, sleep};
use crate::{
    ActionResult, AdapterError, Deadline, DeliverySemantics, Engine, EngineAction, EngineLocator,
    PointerButton, RefusalCode, RendererKind, Target,
};
use std::time::Duration;

fn fixture() -> (LegacyEngine<FakeAdapter>, crate::AppId) {
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::standard().unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    (engine, app)
}

fn click_run() -> (Target, EngineAction) {
    (
        Target::Locate {
            locator: EngineLocator::Match {
                name: Some("Run".into()),
                role: None,
                text: None,
                within: None,
                nth: None,
                after: None,
            },
        },
        EngineAction::Click {
            count: 1,
            button: PointerButton::Left,
        },
    )
}

fn assert_no_menubar_read(adapter: &FakeAdapter) {
    assert_eq!(adapter.seams.lock().unwrap().effects.reads.menubar.count, 0);
}

#[test]
fn a_pre_action_read_keeps_the_return_reserve_and_still_delivers() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app) = fixture();
    let deadline = Deadline::after(15_000).unwrap();
    engine.adapter.seams.lock().unwrap().effects.on_read = Some(|adapter| {
        if adapter.reads.lock().unwrap().len() != 1 {
            return;
        }
        let budget = {
            let mut seams = adapter.seams.lock().unwrap();
            seams.effects.on_read = None;
            *seams.effects.reads.window_budgets.last().unwrap()
        };
        assert!(budget <= 14_750);
        sleep(Duration::from_millis(budget));
    });
    let (target, action) = click_run();

    let outcome = engine.act(&app, &target, &action, &deadline).unwrap();

    assert_eq!(engine.adapter.actions.lock().unwrap().len(), 1);
    assert_eq!(outcome.delivery, crate::Delivery::Delivered);
}

#[test]
fn a_non_menu_action_pre_read_does_not_read_the_menubar() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app) = fixture();
    let deadline = Deadline::standard().unwrap();
    let mut menubar = minimal_accessibility_node("menubar", "Menu bar");
    menubar
        .children
        .push(minimal_accessibility_node("menuitem", "File"));
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("menubar".into(), menubar);
    engine.adapter.seams.lock().unwrap().effects.on_action = Some(assert_no_menubar_read);
    let (target, action) = click_run();

    engine.act(&app, &target, &action, &deadline).unwrap();

    let seams = engine.adapter.seams.lock().unwrap();
    assert_eq!(seams.effects.reads.menubar.count, 1);
}

#[test]
fn a_busy_non_menu_action_pre_read_still_skips_the_menubar() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app) = fixture();
    let deadline = Deadline::standard().unwrap();
    let mut menubar = minimal_accessibility_node("menubar", "Menu bar");
    menubar
        .children
        .push(minimal_accessibility_node("menuitem", "File"));
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("menubar".into(), menubar);
    engine
        .adapter
        .windows
        .lock()
        .unwrap()
        .retain(|window| window.id == "w-1");
    engine
        .with_state(&app, deadline, |_, state, file| {
            state.observation_busy = true;
            state.save(file)
        })
        .unwrap();
    engine.adapter.seams.lock().unwrap().effects.on_action = Some(assert_no_menubar_read);
    let (target, action) = click_run();

    engine.act(&app, &target, &action, &deadline).unwrap();

    let seams = engine.adapter.seams.lock().unwrap();
    assert_eq!(seams.effects.reads.menubar.count, 1);
}

#[test]
fn a_non_menu_action_pre_read_still_activates_renderer_accessibility() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app) = fixture();
    let deadline = Deadline::standard().unwrap();
    engine.adapter.seams.lock().unwrap().effects.renderer.kind = Some(RendererKind::Chromium);
    let (target, action) = click_run();

    engine.act(&app, &target, &action, &deadline).unwrap();

    let seams = engine.adapter.seams.lock().unwrap();
    assert_eq!(seams.effects.reads.menubar.count, 0);
    assert_eq!(seams.effects.renderer.activations.len(), 1);
    assert_eq!(
        seams.effects.renderer.activations[0].pid.get(),
        app.pid as u32
    );
}

#[test]
fn ref_id_click_with_retained_token_skips_pre_action_tree_walk() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app) = fixture();
    let deadline = Deadline::after(15_000).unwrap();
    let id = engine
        .locate(
            &app,
            &EngineLocator::Match {
                name: Some("Run".into()),
                role: None,
                text: None,
                within: None,
                nth: None,
                after: None,
            },
            &deadline,
        )
        .unwrap()[0];
    engine.adapter.reads.lock().unwrap().clear();

    let outcome = engine
        .act(&app, &Target::Id { id }, &click_run().1, &deadline)
        .unwrap();

    assert_eq!(outcome.delivery, crate::Delivery::Delivered);
    assert_eq!(engine.adapter.actions.lock().unwrap().len(), 1);
    assert_eq!(
        engine.adapter.seams.lock().unwrap().effects.reads_at_action,
        Some(0)
    );
}

#[test]
fn a_complete_pre_read_inside_the_capped_budget_delivers() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app) = fixture();
    let deadline = Deadline::after(15_000).unwrap();
    engine.adapter.seams.lock().unwrap().effects.on_read = Some(|adapter| {
        if adapter.reads.lock().unwrap().len() != 1 {
            return;
        }
        let budget = {
            let mut seams = adapter.seams.lock().unwrap();
            seams.effects.on_read = None;
            *seams.effects.reads.window_budgets.last().unwrap()
        };
        assert_eq!(budget, 5_750, "locate read budget");
        sleep(Duration::from_millis(budget));
    });
    let (target, action) = click_run();

    let outcome = engine.act(&app, &target, &action, &deadline).unwrap();

    assert_eq!(outcome.delivery, crate::Delivery::Delivered);
    assert_eq!(engine.adapter.actions.lock().unwrap().len(), 1);
}

#[test]
fn a_locate_that_exhausts_the_deadline_before_send_is_deadline_before_send() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app) = fixture();
    let deadline = Deadline::after(15_000).unwrap();
    engine.adapter.seams.lock().unwrap().effects.on_read = Some(|adapter| {
        if adapter.reads.lock().unwrap().len() != 1 {
            return;
        }
        adapter.seams.lock().unwrap().effects.on_read = None;
        sleep(Duration::from_millis(15_000));
    });
    let (target, action) = click_run();

    let error = engine.act(&app, &target, &action, &deadline).unwrap_err();

    assert_eq!(error.code, RefusalCode::DeadlineBeforeSend);
    assert!(engine.adapter.actions.lock().unwrap().is_empty());
}

#[test]
fn timeout_classification_uses_the_input_sent_boundary() {
    let pre_send: crate::EngineError = AdapterError::timeout("deadline").into();
    let post_send: crate::EngineError = AdapterError::timeout("deadline").into();

    assert_eq!(
        super::deadline_before_send(pre_send, false).code,
        RefusalCode::DeadlineBeforeSend
    );
    assert_eq!(
        super::deadline_before_send(post_send, true).code,
        RefusalCode::Timeout
    );
}

#[test]
fn a_timeout_after_input_dispatch_stays_uncertain() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app) = fixture();
    let deadline = Deadline::standard().unwrap();
    *engine.adapter.next_action.lock().unwrap() =
        Some(Err(AdapterError::timeout("input outcome unknown")
            .with_disposition(DeliverySemantics::uncertain())));
    let (target, action) = click_run();

    let outcome = engine.act(&app, &target, &action, &deadline).unwrap();

    assert!(matches!(
        outcome.delivery,
        crate::Delivery::Uncertain {
            code: RefusalCode::Timeout,
            ..
        }
    ));
}

#[test]
fn slow_settle_polls_cap_each_poll_read() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app) = fixture();
    let deadline = Deadline::after(15_000).unwrap();
    let id = engine
        .locate(
            &app,
            &EngineLocator::Match {
                name: Some("Run".into()),
                role: None,
                text: None,
                within: None,
                nth: None,
                after: None,
            },
            &deadline,
        )
        .unwrap()[0];
    engine.adapter.reads.lock().unwrap().clear();
    engine
        .adapter
        .seams
        .lock()
        .unwrap()
        .effects
        .reads
        .window_budgets
        .clear();
    engine.adapter.seams.lock().unwrap().effects.on_read = Some(|adapter| {
        let budget = *adapter
            .seams
            .lock()
            .unwrap()
            .effects
            .reads
            .window_budgets
            .last()
            .unwrap();
        sleep(Duration::from_millis(budget));
    });

    let outcome = engine
        .act(&app, &Target::Id { id }, &click_run().1, &deadline)
        .unwrap();

    assert_eq!(outcome.delivery, crate::Delivery::Delivered);
    let budgets = &engine
        .adapter
        .seams
        .lock()
        .unwrap()
        .effects
        .reads
        .window_budgets;
    assert!(!budgets.is_empty());
    assert!(
        budgets.iter().all(|budget| *budget <= 1_250),
        "settle read budgets: {budgets:?}"
    );
}

#[test]
fn a_plain_timeout_in_post_dispatch_verification_stays_uncertain() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app) = fixture();
    let deadline = Deadline::standard().unwrap();
    {
        let mut trees = engine.adapter.trees.lock().unwrap();
        let field = &mut trees.get_mut("w-1").unwrap().children[0].children[1];
        field.role = "textfield".into();
        field.identity.value = Some(String::new());
        field.presentation.available_actions = vec![crate::actions::capability::SET_VALUE.into()];
    }
    *engine.adapter.next_action.lock().unwrap() =
        Some(Ok(ActionResult::delivered_unverified("set value")));
    engine
        .adapter
        .seams
        .lock()
        .unwrap()
        .effects
        .post_dispatch_live_error = Some(AdapterError::timeout(
        "post-dispatch verification timed out",
    ));

    let outcome = engine
        .act(
            &app,
            &click_run().0,
            &EngineAction::Fill {
                text: "hello".into(),
            },
            &deadline,
        )
        .unwrap();

    assert_eq!(engine.adapter.actions.lock().unwrap().len(), 1);
    assert!(matches!(
        outcome.delivery,
        crate::Delivery::Uncertain {
            code: RefusalCode::Timeout,
            ..
        }
    ));
}
