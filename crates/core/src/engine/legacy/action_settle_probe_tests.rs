use super::*;
use crate::adapter::minimal_accessibility_node as node;
use crate::engine::id_assigner::IdAssigner;
use crate::engine::identity::node_table::NodeTable;
use crate::engine::legacy::{
    fake_adapter::{FakeAdapter, window},
    legacy_home::LegacyHome,
};
use crate::engine::node_key::NodeKey;

fn key(token: &str) -> NodeKey {
    NodeKey::Token {
        pid: 1,
        token: token.into(),
    }
}

#[test]
fn probe_resynchronization_reuses_ids_committed_after_the_probe_started() {
    let mut committed = NodeTable::with_salt(9);
    let mut probe = committed.clone();
    committed.assign(&key("decoy")).unwrap();
    let tick = committed.assign(&key("tick")).unwrap();

    super::super::action_settle_probe::resync_probe_table(&committed, &mut probe);

    assert_eq!(probe.assign(&key("tick")).unwrap(), tick);
}

use crate::wait::deadline::VirtualClock;
use crate::{ActionResult, Engine, EngineAction, EngineLocator, PointerButton, Target};

fn button(name: &str) -> crate::AccessibilityNode {
    let mut button = node("button", name);
    button.identity.retained_object = Some(format!("axtok1:{name}"));
    button.presentation.available_actions = vec![crate::actions::capability::CLICK.into()];
    button
}

fn rowed_table() -> crate::AccessibilityNode {
    let mut table = node("table", "Files");
    let mut row = node("row", "Row 1");
    row.children = vec![button("Row button")];
    table.children = vec![row];
    table
}

fn open_decoy_window_after_action(fake: &FakeAdapter) {
    fake.windows
        .lock()
        .unwrap()
        .insert(0, window("w-2", "Decoy window", false));
    let mut decoy_root = node("window", "Decoy window");
    decoy_root.children = vec![button("Decoy")];
    fake.trees.lock().unwrap().insert("w-2".into(), decoy_root);
    fake.trees
        .lock()
        .unwrap()
        .get_mut("w-1")
        .unwrap()
        .children
        .push(button("Tick"));
    fake.seams.lock().unwrap().effects.on_read = Some(fill_rows_on_later_read);
}

fn fill_rows_on_later_read(fake: &FakeAdapter) {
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
    if read_index < 3 {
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
        table.children = rowed_table().children;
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
    engine.adapter.seams.lock().unwrap().effects.on_action = Some(open_decoy_window_after_action);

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
