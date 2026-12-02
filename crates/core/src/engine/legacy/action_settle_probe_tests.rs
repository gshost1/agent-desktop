use super::*;
use crate::adapter::minimal_accessibility_node as node;
use crate::engine::legacy::{fake_adapter::FakeAdapter, legacy_home::LegacyHome};
use crate::wait::deadline::VirtualClock;
use crate::{ActionResult, Engine, EngineAction, EngineLocator, PointerButton, Target};

fn button(name: &str) -> crate::AccessibilityNode {
    let mut button = node("button", name);
    button.identity.retained_object = Some(format!("axtok1:{name}"));
    button.presentation.available_actions = vec![crate::actions::capability::CLICK.into()];
    button
}

fn table_rows() -> crate::AccessibilityNode {
    let mut table = node("table", "Files");
    let mut row = node("row", "Row 1");
    row.children = vec![button("Row button")];
    table.children = vec![row];
    table
}

fn add_tick_after_action(fake: &FakeAdapter) {
    fake.trees
        .lock()
        .unwrap()
        .get_mut("w-1")
        .unwrap()
        .children
        .push(button("Tick"));
    fake.seams.lock().unwrap().effects.on_read = Some(change_tick_with_rows);
}

fn change_tick_with_rows(fake: &FakeAdapter) {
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
    if read_index < 2 {
        return;
    }
    let mut trees = fake.trees.lock().unwrap();
    let root = trees.get_mut("w-1").unwrap();
    let table = root.children[0]
        .children
        .iter_mut()
        .find(|child| child.role == "table")
        .unwrap();
    if table.children.is_empty() {
        table.children = table_rows().children;
    }
    let tick = root
        .children
        .iter_mut()
        .find(|child| child.role == "button" && child.identity.name.as_deref() == Some("Tick"))
        .unwrap();
    if tick.identity.value.is_none() {
        tick.identity.value = Some("changed".into());
    }
}

#[test]
fn a_committed_poll_resynchronizes_the_rowless_probe_table() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(15_000).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    engine
        .adapter
        .windows
        .lock()
        .unwrap()
        .retain(|window| window.id == "w-1");
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .get_mut("w-1")
        .unwrap()
        .children[0]
        .children
        .push(node("table", "Files"));
    engine.model(&app, None, &deadline).unwrap();
    *engine.adapter.next_action.lock().unwrap() = Some(Ok(ActionResult::delivered_unverified(
        "click",
    )
    .with_verified_delivery()));
    engine.adapter.seams.lock().unwrap().effects.on_action = Some(add_tick_after_action);

    let outcome = engine
        .act(
            &app,
            &Target::Locate {
                locator: EngineLocator::Match {
                    name: Some("Run".into()),
                    role: Some("button".into()),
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

    assert_eq!(outcome.settle, Settle::Quiet { ms: 200 });
}
