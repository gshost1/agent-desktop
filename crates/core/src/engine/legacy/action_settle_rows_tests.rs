use super::*;
use crate::adapter::minimal_accessibility_node as node;
use crate::engine::legacy::{
    fake_adapter::{FakeAdapter, tree},
    legacy_home::LegacyHome,
};
use crate::wait::deadline::VirtualClock;
use crate::{
    ActionOutcome, ActionResult, Engine, EngineAction, EngineLocator, PointerButton, Settle, Target,
};

fn row(name: &str) -> crate::AccessibilityNode {
    let mut row = node("row", name);
    let mut button = node("button", name);
    button.identity.retained_object = Some(format!("axtok1:{name}"));
    button.presentation.available_actions = vec![crate::actions::capability::CLICK.into()];
    row.children = vec![button];
    row
}

fn table_window(row_name: &str, children_count: Option<u32>) -> crate::AccessibilityNode {
    let mut root = tree("Ready", "axtok1:run");
    let mut table = node("table", "Files");
    table.children = vec![row(row_name)];
    table.children_count = children_count;
    root.children[0].children.push(table);
    root
}

fn table_in(
    fake: &FakeAdapter,
) -> std::sync::MutexGuard<'_, std::collections::HashMap<String, crate::AccessibilityNode>> {
    fake.trees.lock().unwrap()
}

fn replace_with_row_two(fake: &FakeAdapter) {
    let mut trees = table_in(fake);
    let table = trees.get_mut("w-1").unwrap().children[0]
        .children
        .iter_mut()
        .find(|child| child.role == "table")
        .unwrap();
    table.children = vec![row("Row 2")];
    fake.seams
        .lock()
        .unwrap()
        .effects
        .renderer
        .rows_unread
        .clear();
}

fn mark_three_children(fake: &FakeAdapter) {
    let mut trees = table_in(fake);
    let table = trees.get_mut("w-1").unwrap().children[0]
        .children
        .iter_mut()
        .find(|child| child.role == "table")
        .unwrap();
    table.children_count = Some(3);
    fake.seams
        .lock()
        .unwrap()
        .effects
        .renderer
        .rows_unread
        .clear();
}

fn restore_count_on_final_read(fake: &FakeAdapter) {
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
        let table = trees.get_mut("w-1").unwrap().children[0]
            .children
            .iter_mut()
            .find(|child| child.role == "table")
            .unwrap();
        table.children_count = Some(1);
    }
}

fn fail_final_read(fake: &FakeAdapter) {
    let mut seams = fake.seams.lock().unwrap();
    let rows = &seams.effects.renderer.rows_unread;
    if rows.len() == 3 && rows.last().is_some_and(|unread| *unread) {
        seams.effects.fail_reads = true;
    }
}

fn fixture(
    row_name: &str,
    count: Option<u32>,
) -> (LegacyEngine<FakeAdapter>, crate::AppId, Deadline) {
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(15_000).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("w-1".into(), table_window(row_name, count));
    (engine, app, deadline)
}

fn click_run(
    engine: &LegacyEngine<FakeAdapter>,
    app: &crate::AppId,
    deadline: Deadline,
) -> ActionOutcome {
    engine
        .act(
            app,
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
        .unwrap()
}

fn verify_click(engine: &LegacyEngine<FakeAdapter>) {
    *engine.adapter.next_action.lock().unwrap() = Some(Ok(ActionResult::delivered_unverified(
        "click",
    )
    .with_verified_delivery()));
}

fn item_debug_has(record: &Change, wanted: &str) -> bool {
    match record {
        Change::Added { item, .. } | Change::Removed { item, .. } => {
            format!("{item:?}").contains(wanted)
        }
        _ => false,
    }
}

#[test]
fn toolbar_action_reloading_table_reports_row_changes_and_replays_exact() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app, deadline) = fixture("Row 1", None);
    let before = engine.model(&app, None, &deadline).unwrap();
    verify_click(&engine);
    engine.adapter.seams.lock().unwrap().effects.on_action = Some(replace_with_row_two);

    let outcome = click_run(&engine, &app, deadline);

    let rows = &engine
        .adapter
        .seams
        .lock()
        .unwrap()
        .effects
        .renderer
        .rows_unread;
    assert!(rows.iter().any(|unread| *unread), "rows: {rows:?}");
    assert_eq!(rows.last(), Some(&false), "rows: {rows:?}");
    assert!(
        outcome
            .changes
            .records
            .iter()
            .any(|record| matches!(record, Change::Removed { .. })
                && item_debug_has(record, "Row 1")),
        "records: {:?}",
        outcome.changes.records
    );
    assert!(
        outcome
            .changes
            .records
            .iter()
            .any(|record| matches!(record, Change::Added { .. }) && item_debug_has(record, "Row 2")),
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
    assert_eq!(
        after.windows[0]
            .body
            .items
            .iter()
            .filter_map(|item| match item {
                Item::Block(block) if block.kind == BlockKind::Table => block.rows_below,
                _ => None,
            })
            .next(),
        None
    );
}

#[test]
fn rowless_polls_never_commit_or_evict_row_refs_when_final_read_fails() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app, deadline) = fixture("Row 1", None);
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
        fake.seams.lock().unwrap().effects.on_read = Some(fail_final_read);
    });

    let outcome = click_run(&engine, &app, deadline);

    assert!(outcome.changes.overflow);
    assert_eq!(outcome.changes.from, before.version);
    assert_eq!(outcome.changes.to, before.version);
    assert!(outcome.changes.records.is_empty());
    engine
        .with_state(&app, deadline, |_, state, _| {
            assert_eq!(state.history.latest(), Some(&before));
            assert!(
                state
                    .refs
                    .iter()
                    .any(|binding| binding.entry.identity.name.as_deref() == Some("Row 1"))
            );
            Ok(())
        })
        .unwrap();
}

#[test]
fn poll1_child_count_mismatch_does_not_cut_first_change_window() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app, deadline) = fixture("Row 1", Some(1));
    engine.model(&app, None, &deadline).unwrap();
    engine.adapter.seams.lock().unwrap().effects.on_action = Some(|fake| {
        mark_three_children(fake);
        fake.seams.lock().unwrap().effects.on_read = Some(restore_count_on_final_read);
    });

    let outcome = click_run(&engine, &app, deadline);

    assert_eq!(outcome.settle, Settle::Quiet { ms: 3_000 });
    assert!(
        outcome.changes.records.is_empty(),
        "records: {:?}",
        outcome.changes.records
    );
    let rows = &engine
        .adapter
        .seams
        .lock()
        .unwrap()
        .effects
        .renderer
        .rows_unread;
    assert_eq!(rows.last(), Some(&false), "rows: {rows:?}");
}
