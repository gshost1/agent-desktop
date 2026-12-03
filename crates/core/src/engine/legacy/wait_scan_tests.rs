use crate::adapter::minimal_accessibility_node as node;
use crate::engine::legacy::legacy_home::LegacyHome;
use crate::engine::legacy::{
    fake_adapter::{FakeAdapter, tree},
    legacy_engine::LegacyEngine,
};
use crate::wait::deadline::VirtualClock;
use crate::{Anchor, AppId, Deadline, Engine, EngineLocator, RefusalCode, Target, WaitCondition};

fn named(name: &str) -> EngineLocator {
    EngineLocator::Match {
        name: Some(name.into()),
        role: None,
        text: None,
        within: None,
        nth: None,
        after: None,
    }
}

fn fixture() -> (LegacyEngine<FakeAdapter>, AppId, Deadline) {
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(450).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    (engine, app, deadline)
}

fn scan_window_without_run(row_truncated: bool) -> crate::AccessibilityNode {
    let mut root = tree("Ready", "axtok1:run");
    let mut table = node("table", "Files");
    let mut row = node("row", "");
    row.identity.name = None;
    row.subtree_truncated = row_truncated;
    let mut cell = node("cell", "");
    cell.identity.name = None;
    let mut control = node("button", "Open");
    control.identity.retained_object = Some("axtok1:open-row".into());
    cell.children = vec![control];
    row.children = vec![cell];
    table.children = vec![row];
    root.children[0].children.push(table);
    root
}

#[test]
fn gone_locator_is_proven_by_a_complete_deferred_scan() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app, deadline) = fixture();
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("w-1".into(), without_run(scan_window_without_run(false)));

    let outcome = engine
        .wait(
            &app,
            &WaitCondition::Gone {
                target: Target::Locate {
                    locator: named("Missing"),
                },
            },
            &deadline,
        )
        .unwrap();

    assert!(outcome.met);
}

#[test]
fn gone_locator_is_not_proven_when_the_deferred_scan_is_incomplete() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app, deadline) = fixture();
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("w-1".into(), scan_window_without_run(true));

    let outcome = engine
        .wait(
            &app,
            &WaitCondition::Gone {
                target: Target::Locate {
                    locator: named("Missing"),
                },
            },
            &deadline,
        )
        .unwrap();

    assert!(!outcome.met);
}

fn saving_window(rows: Vec<crate::AccessibilityNode>) -> crate::AccessibilityNode {
    let mut root = tree("Saving", "axtok1:run");
    let mut table = node("table", "Files");
    table.children = rows;
    root.children[0].children.push(table);
    root
}

fn saving_row(name: &str, token: &str) -> crate::AccessibilityNode {
    let mut row = node("row", "");
    row.identity.name = None;
    let mut cell = node("cell", "");
    cell.identity.name = None;
    let mut control = node("button", name);
    control.identity.retained_object = Some(token.into());
    cell.children = vec![control];
    row.children = vec![cell];
    row
}

fn remove_saving_after_first_wait_read(adapter: &FakeAdapter) {
    if adapter.reads.lock().unwrap().len() < 2 {
        return;
    }
    let mut trees = adapter.trees.lock().unwrap();
    let root = trees.get_mut("w-1").unwrap();
    if root.children[0].children[0].identity.name.as_deref() == Some("Saving") {
        root.children[0].children.remove(0);
    }
}

#[test]
fn wait_gone_scanned_polls_run_final_full_read_without_false_removed_rows() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app, deadline) = fixture();
    engine.adapter.trees.lock().unwrap().insert(
        "w-1".into(),
        saving_window(vec![
            saving_row("RowA", "axtok1:row-a"),
            saving_row("RowB", "axtok1:row-b"),
            saving_row("RowC", "axtok1:row-c"),
        ]),
    );
    let before = engine.model(&app, None, &deadline).unwrap();
    engine.adapter.reads.lock().unwrap().clear();
    engine.adapter.seams.lock().unwrap().effects.on_read =
        Some(remove_saving_after_first_wait_read);

    let outcome = engine
        .wait(
            &app,
            &WaitCondition::Gone {
                target: Target::Locate {
                    locator: named("Saving"),
                },
            },
            &deadline,
        )
        .unwrap();

    assert!(outcome.met);
    assert_eq!(outcome.changes.from, before.version);
    assert_eq!(outcome.changes.to, before.version + 1);
    assert_eq!(
        outcome
            .changes
            .records
            .iter()
            .filter(|record| matches!(record, crate::Change::Removed { .. }))
            .count(),
        1
    );
    assert!(
        !outcome
            .changes
            .records
            .iter()
            .any(|record| matches!(record, crate::Change::Added { .. }))
    );
    let latest = engine
        .with_state(&app, deadline, |_, state, _| {
            Ok(state.history.latest().cloned().unwrap())
        })
        .unwrap();
    let replayed =
        crate::engine::model::apply(&before, &outcome.changes.records, outcome.changes.to).unwrap();
    assert_eq!(replayed, latest);
}

fn without_run(mut root: crate::AccessibilityNode) -> crate::AccessibilityNode {
    root.children[0]
        .children
        .retain(|child| child.role != "button");
    root
}

fn truncate_rows_after_first_wait_read(adapter: &FakeAdapter) {
    if adapter.reads.lock().unwrap().len() < 2 {
        return;
    }
    let mut trees = adapter.trees.lock().unwrap();
    let root = trees.get_mut("w-1").unwrap();
    let mut truncated = without_run(scan_window_without_run(true));
    truncated.children[0].children[0].identity.name = Some("Ready".into());
    *root = truncated;
}

#[test]
fn wait_gone_does_not_reuse_scan_completeness_from_an_earlier_poll() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app, deadline) = fixture();
    engine.adapter.trees.lock().unwrap().insert(
        "w-1".into(),
        saving_window(vec![
            saving_row("RowA", "axtok1:row-a"),
            saving_row("RowB", "axtok1:row-b"),
        ]),
    );
    engine.adapter.reads.lock().unwrap().clear();
    engine.adapter.seams.lock().unwrap().effects.on_read =
        Some(truncate_rows_after_first_wait_read);

    let outcome = engine
        .wait(
            &app,
            &WaitCondition::Gone {
                target: Target::Locate {
                    locator: named("Run"),
                },
            },
            &deadline,
        )
        .unwrap();

    assert!(!outcome.met);
}

fn remove_rows_after_first_wait_read(adapter: &FakeAdapter) {
    if adapter.reads.lock().unwrap().len() < 2 {
        return;
    }
    adapter
        .trees
        .lock()
        .unwrap()
        .insert("w-1".into(), without_run(tree("Ready", "axtok1:run")));
}

#[test]
fn cold_wait_baseline_is_never_upgraded_from_a_later_committed_read() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app, deadline) = fixture();
    engine.adapter.trees.lock().unwrap().insert(
        "w-1".into(),
        saving_window(vec![
            saving_row("RowA", "axtok1:row-a"),
            saving_row("RowB", "axtok1:row-b"),
        ]),
    );
    engine.adapter.reads.lock().unwrap().clear();
    engine.adapter.seams.lock().unwrap().effects.on_read = Some(remove_rows_after_first_wait_read);

    let outcome = engine
        .wait(
            &app,
            &WaitCondition::Gone {
                target: Target::Locate {
                    locator: named("Run"),
                },
            },
            &deadline,
        )
        .unwrap();

    assert!(outcome.met);
    assert!(outcome.changes.overflow);
    assert_eq!(outcome.changes.from, outcome.changes.to);
}

#[test]
fn gone_with_a_missing_scope_refuses_when_scan_evidence_is_complete() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app, deadline) = fixture();
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("w-1".into(), without_run(scan_window_without_run(false)));
    let mut locator = named("Save");
    let EngineLocator::Match { within, .. } = &mut locator else {
        unreachable!()
    };
    *within = Some(Anchor::Text {
        text: "MissingScope".into(),
    });

    let error = engine
        .wait(
            &app,
            &WaitCondition::Gone {
                target: Target::Locate { locator },
            },
            &deadline,
        )
        .unwrap_err();

    assert_eq!(error.code, RefusalCode::LocateScopeNotFound);
}
