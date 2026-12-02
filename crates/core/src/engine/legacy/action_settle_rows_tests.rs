use super::*;
use crate::adapter::minimal_accessibility_node as node;
use crate::engine::legacy::{
    fake_adapter::{FakeAdapter, tree},
    legacy_home::LegacyHome,
};
use crate::wait::deadline::VirtualClock;
use crate::{Engine, EngineAction, EngineLocator, PointerButton, Target};

fn rowless_after_action(fake: &FakeAdapter) {
    let mut trees = fake.trees.lock().unwrap();
    let root = trees.get_mut("w-1").unwrap();
    let table = root.children[0]
        .children
        .iter_mut()
        .find(|child| child.role == "table")
        .unwrap();
    let count = u32::try_from(table.children.len()).unwrap();
    table.children_count = Some(count);
    table.children.clear();
    table.subtree_truncated = true;
}

#[test]
fn rows_read_before_an_action_are_not_reported_removed_by_a_rowless_settle_read() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(5_000).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    let mut root = tree("Ready", "axtok1:run");
    let mut table = node("table", "Files");
    let mut row = node("row", "Row 1");
    row.children = vec![node("statictext", "Row 1")];
    table.children = vec![row];
    root.children[0].children.push(table);
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("w-1".into(), root);
    let before = engine.model(&app, None, &deadline).unwrap();
    engine.adapter.seams.lock().unwrap().effects.on_action = Some(rowless_after_action);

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

    assert!(
        !outcome
            .changes
            .records
            .iter()
            .any(|record| matches!(record, Change::Removed { .. })),
        "records: {:?}",
        outcome.changes.records
    );
    let after = engine
        .with_state(&app, deadline, |_, state, _| {
            Ok(state.history.latest().cloned().unwrap())
        })
        .unwrap();
    let replayed =
        crate::engine::model::apply(&before, &outcome.changes.records, outcome.changes.to).unwrap();
    assert_eq!(replayed, after);
}
