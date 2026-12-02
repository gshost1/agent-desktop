use super::*;
use crate::adapter::minimal_accessibility_node as node;
use crate::engine::legacy::{
    fake_adapter::{FakeAdapter, tree},
    legacy_home::LegacyHome,
};
use crate::wait::deadline::VirtualClock;
use crate::{
    ActionOutcome, ActionResult, Engine, EngineAction, EngineLocator, PointerButton, Target,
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

fn table_in(
    fake: &FakeAdapter,
) -> std::sync::MutexGuard<'_, std::collections::HashMap<String, crate::AccessibilityNode>> {
    fake.trees.lock().unwrap()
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

fn cut_rows_on_final_read(fake: &FakeAdapter) {
    let is_final = fake
        .seams
        .lock()
        .unwrap()
        .effects
        .renderer
        .rows_unread
        .last()
        .is_some_and(|unread| !*unread);
    if is_final {
        let mut trees = table_in(fake);
        let table = table_mut(&mut trees);
        table.children.clear();
        table.children_count = Some(1);
    }
}

fn change_row_button_until_the_final_read(fake: &FakeAdapter) {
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
    let mut trees = table_in(fake);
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

fn act_on(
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

#[test]
fn rows_cut_from_a_full_final_read_stay_unknown_instead_of_becoming_removals() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app, deadline) = fixture();
    let before = engine.model(&app, None, &deadline).unwrap();
    verify_click(&engine);
    engine.adapter.seams.lock().unwrap().effects.on_action = Some(|fake| {
        fake.seams
            .lock()
            .unwrap()
            .effects
            .renderer
            .rows_unread
            .clear();
        fake.seams.lock().unwrap().effects.on_read = Some(cut_rows_on_final_read);
    });

    let outcome = act_on(&engine, &app, deadline, None);

    assert!(outcome.changes.overflow);
    assert_eq!(outcome.changes.from, before.version);
    assert_eq!(outcome.changes.to, before.version);
    assert!(
        outcome.changes.records.is_empty(),
        "records: {:?}",
        outcome.changes.records
    );
    engine
        .with_state(&app, deadline, |_, state, _| {
            assert_eq!(state.history.latest(), Some(&before));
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
        fake.seams.lock().unwrap().effects.on_read = Some(change_row_button_until_the_final_read);
    });

    let outcome = act_on(&engine, &app, deadline, Some("button"));

    assert!(outcome.changes.overflow);
    assert_eq!(outcome.changes.from, before.version);
    assert!(
        outcome.changes.to > before.version,
        "changes: {:?}",
        outcome.changes
    );
    assert!(
        !outcome.changes.records.is_empty(),
        "changes: {:?}",
        outcome.changes
    );
    engine
        .with_state(&app, deadline, |_, state, _| {
            let latest = state.history.latest().unwrap();
            assert_eq!(latest.version, outcome.changes.to);
            Ok(())
        })
        .unwrap();
}
