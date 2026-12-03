use super::*;
use crate::adapter::minimal_accessibility_node as node;
use crate::engine::legacy::{
    fake_adapter::{FakeAdapter, tree, window},
    legacy_home::LegacyHome,
};
use crate::wait::deadline::VirtualClock;
use crate::{
    ActionOutcome, ActionResult, Change, Engine, EngineAction, EngineLocator, Item, PointerButton,
    Target,
};

fn row(name: &str) -> crate::AccessibilityNode {
    let mut row = node("row", name);
    let mut button = node("button", name);
    button.identity.retained_object = Some(format!("axtok1:{name}"));
    button.presentation.available_actions = vec![crate::actions::capability::CLICK.into()];
    row.children = vec![button];
    row
}

fn table_window(row_name: &str) -> crate::AccessibilityNode {
    let mut root = tree("Ready", "axtok1:run");
    let mut table = node("table", "Files");
    table.children = vec![row(row_name)];
    root.children[0].children.push(table);
    root
}

fn table_mut(
    trees: &mut std::collections::HashMap<String, crate::AccessibilityNode>,
) -> &mut crate::AccessibilityNode {
    trees.get_mut("w-1").unwrap().children[0]
        .children
        .iter_mut()
        .find(|child| child.role == "table")
        .unwrap()
}

fn truncate_table(fake: &FakeAdapter) {
    let mut trees = fake.trees.lock().unwrap();
    let table = table_mut(&mut trees);
    table.children.clear();
    table.children_count = Some(1);
    table.subtree_truncated = true;
}

fn change_row_button_until_reads_fail(fake: &FakeAdapter) {
    let action_reads = fake
        .seams
        .lock()
        .unwrap()
        .effects
        .reads_at_action
        .unwrap_or(0);
    let read_index = fake
        .reads
        .lock()
        .unwrap()
        .len()
        .saturating_sub(action_reads);
    if read_index >= 50 {
        fake.seams.lock().unwrap().effects.fail_reads = true;
        return;
    }
    let mut trees = fake.trees.lock().unwrap();
    table_mut(&mut trees).children[0].children[0].identity.value = Some(read_index.to_string());
}

fn fixture() -> (LegacyEngine<FakeAdapter>, crate::AppId, Deadline) {
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(15_000).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("w-1".into(), table_window("Row 1"));
    (engine, app, deadline)
}

fn click_run(
    engine: &LegacyEngine<FakeAdapter>,
    app: &crate::AppId,
    deadline: Deadline,
    role: Option<&str>,
) -> ActionOutcome {
    engine
        .act(
            app,
            &Target::Locate {
                locator: EngineLocator::Match {
                    name: Some("Row 1".into()),
                    role: role.map(str::to_owned),
                    text: None,
                    within: None,
                    nth: None,
                    after: None,
                },
            },
            &EngineAction::Click {
                count: 1,
                button: PointerButton::Left,
            },
            &deadline,
        )
        .unwrap()
}

fn verify_click(engine: &LegacyEngine<FakeAdapter>) {
    *engine.adapter.next_action.lock().unwrap() = Some(Ok(ActionResult::delivered_unverified(
        "click",
    )
    .with_verified_delivery()));
}

fn slow_first_post_action_read_then_open_window(adapter: &FakeAdapter) {
    let action_reads = adapter
        .seams
        .lock()
        .unwrap()
        .effects
        .reads_at_action
        .unwrap_or(0);
    let post_action_reads = adapter
        .reads
        .lock()
        .unwrap()
        .len()
        .saturating_sub(action_reads);
    if post_action_reads == 1 {
        sleep(Duration::from_millis(150));
        adapter
            .windows
            .lock()
            .unwrap()
            .push(window("w-3", "Late", false));
        adapter
            .trees
            .lock()
            .unwrap()
            .insert("w-3".into(), tree("Late body", "axtok1:late"));
        adapter.seams.lock().unwrap().effects.on_read = None;
    }
}

#[test]
fn a_window_opened_before_the_menubar_refresh_gets_a_full_final_read() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(30_000).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    let mut menubar = crate::adapter::minimal_accessibility_node("menubar", "Menu bar");
    menubar
        .children
        .push(crate::adapter::minimal_accessibility_node(
            "menuitem", "File",
        ));
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("menubar".into(), menubar);
    *engine.adapter.next_action.lock().unwrap() = Some(Ok(ActionResult::delivered_unverified(
        "click",
    )
    .with_verified_delivery()));
    engine.adapter.seams.lock().unwrap().effects.on_action = Some(|adapter| {
        adapter.seams.lock().unwrap().effects.on_read =
            Some(slow_first_post_action_read_then_open_window);
    });

    let outcome = engine
        .act(
            &app,
            &Target::Locate {
                locator: EngineLocator::Match {
                    name: Some("Run".into()),
                    role: None,
                    text: None,
                    within: None,
                    nth: None,
                    after: None,
                },
            },
            &EngineAction::Click {
                count: 1,
                button: PointerButton::Left,
            },
            &deadline,
        )
        .unwrap();

    let reads = engine.adapter.reads.lock().unwrap();
    assert!(reads.iter().any(|read| read == "w-3"), "{reads:?}");
    let model = outcome.model.expect("the outcome carries its final model");
    let late = model
        .windows
        .iter()
        .find(|window| window.title == "Late")
        .expect("the late window is in the model");
    let body = serde_json::to_string(&late.body).unwrap();
    assert!(body.contains("Late body"), "{body}");
}

#[test]
fn a_poll_truncated_inside_a_table_marks_the_changes_as_overflow() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app, deadline) = fixture();
    let before = engine.model(&app, None, &deadline).unwrap();
    verify_click(&engine);
    engine.adapter.seams.lock().unwrap().effects.on_action = Some(truncate_table);

    let outcome = click_run(&engine, &app, deadline, Some("button"));

    assert_eq!(outcome.changes.from, before.version);
    assert!(outcome.changes.overflow);
    engine
        .with_state(&app, deadline, |_, state, _| {
            assert!(state.history.latest().unwrap().truncated.is_some());
            Ok(())
        })
        .unwrap();
}

#[test]
fn a_failed_final_read_keeps_the_last_committed_poll_model() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app, deadline) = fixture();
    engine
        .adapter
        .windows
        .lock()
        .unwrap()
        .retain(|window| window.id == "w-1");
    let before = engine.model(&app, None, &deadline).unwrap();
    verify_click(&engine);
    engine.adapter.seams.lock().unwrap().effects.on_action = Some(|fake| {
        fake.seams.lock().unwrap().effects.on_read = Some(change_row_button_until_reads_fail);
    });

    let outcome = click_run(&engine, &app, deadline, Some("button"));

    assert!(outcome.changes.overflow);
    assert_eq!(outcome.changes.from, before.version);
    assert!(outcome.changes.to > before.version);
    assert!(!outcome.changes.records.is_empty());
    engine
        .with_state(&app, deadline, |_, state, _| {
            assert_eq!(state.history.latest().unwrap().version, outcome.changes.to);
            Ok(())
        })
        .unwrap();
}

#[test]
fn a_truncated_before_model_marks_completed_post_action_additions_as_overflow() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app, deadline) = fixture();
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
    truncate_table(&engine.adapter);
    let before = engine.model(&app, None, &deadline).unwrap();
    assert!(before.truncated.is_some());
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("w-1".into(), table_window("Row 1"));
    engine.adapter.reads.lock().unwrap().clear();
    verify_click(&engine);

    let outcome = engine
        .act(
            &app,
            &Target::Id { id },
            &EngineAction::Click {
                count: 1,
                button: PointerButton::Left,
            },
            &deadline,
        )
        .unwrap();

    assert_eq!(
        engine.adapter.seams.lock().unwrap().effects.reads_at_action,
        Some(0)
    );
    assert!(outcome.changes.records.iter().any(|change| matches!(
        change,
        Change::Added {
            item: Item::Block(block),
            ..
        } if block.label.as_deref() == Some("Row 1")
    )));
    assert!(outcome.changes.overflow);
}
