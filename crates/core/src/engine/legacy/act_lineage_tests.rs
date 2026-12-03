use super::LegacyEngine;
use crate::adapter::minimal_accessibility_node as node;
use crate::engine::legacy::{
    fake_adapter::{FakeAdapter, button, tree},
    legacy_home::LegacyHome,
};
use crate::wait::deadline::VirtualClock;
use crate::{
    AppId, AppModel, Deadline, Engine, EngineAction, EngineLocator, Item, NodeId, PointerButton,
    Target,
};

fn fixture() -> (LegacyEngine<FakeAdapter>, AppId, Deadline) {
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(15_000).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    (engine, app, deadline)
}

fn row(name: &str, token: &str) -> crate::AccessibilityNode {
    let mut row = node("row", "");
    row.identity.name = None;
    let mut cell = node("cell", "");
    cell.identity.name = None;
    let mut control = button(token);
    control.identity.name = Some(name.into());
    cell.children = vec![control];
    row.children = vec![cell];
    row
}

fn window_with_rows(rows: Vec<crate::AccessibilityNode>) -> crate::AccessibilityNode {
    let mut root = tree("Ready", "axtok1:run");
    let mut table = node("table", "Files");
    table.children = rows;
    root.children[0].children.push(table);
    root
}

fn install_rows(engine: &LegacyEngine<FakeAdapter>, rows: Vec<crate::AccessibilityNode>) {
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("w-1".into(), window_with_rows(rows));
}

fn set_status(adapter: &FakeAdapter, text: &str) {
    adapter
        .trees
        .lock()
        .unwrap()
        .get_mut("w-1")
        .unwrap()
        .children[0]
        .children[0]
        .identity
        .name = Some(text.into());
}

fn mark_done(adapter: &FakeAdapter) {
    set_status(adapter, "Done");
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

fn control_in(items: &[Item], name: &str) -> Option<NodeId> {
    for item in items {
        match item {
            Item::Control(control)
                if control.name == name && control.role == crate::RoleWord::Button =>
            {
                return Some(control.id);
            }
            Item::Block(block) => {
                if let Some(id) = control_in(&block.items, name) {
                    return Some(id);
                }
            }
            _ => {}
        }
    }
    None
}

fn control(model: &AppModel, name: &str) -> NodeId {
    model
        .windows
        .iter()
        .find_map(|window| control_in(&window.body.items, name))
        .unwrap()
}

fn latest(engine: &LegacyEngine<FakeAdapter>, app: &AppId, deadline: Deadline) -> AppModel {
    engine
        .with_state(app, deadline, |_, state, _| {
            Ok(state.history.latest().cloned().unwrap())
        })
        .unwrap()
}

#[test]
fn warm_scanned_act_does_not_collide_versions_or_hide_real_changes() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app, deadline) = fixture();
    install_rows(
        &engine,
        vec![
            row("RowA", "axtok1:row-a"),
            row("RowB", "axtok1:row-b"),
            row("RowC", "axtok1:row-c"),
        ],
    );
    let before = engine.model(&app, None, &deadline).unwrap();
    engine.adapter.seams.lock().unwrap().effects.on_action = Some(mark_done);
    let (target, action) = click_run();

    let outcome = engine.act(&app, &target, &action, &deadline).unwrap();

    assert_eq!(outcome.changes.from, before.version);
    assert_eq!(outcome.changes.to, before.version + 1);
    assert!(!outcome.changes.overflow);
    assert!(outcome.changes.records.iter().any(|record| matches!(
        record,
        crate::Change::Text { old, new, .. } if old == "Ready" && new == "Done"
    )));
    assert!(!outcome.changes.records.iter().any(|record| matches!(
        record,
        crate::Change::Added { .. } | crate::Change::Removed { .. }
    )));
    let after = latest(&engine, &app, deadline);
    let replayed =
        crate::engine::model::apply(&before, &outcome.changes.records, outcome.changes.to).unwrap();
    assert_eq!(replayed, after);
}

#[test]
fn cold_scanned_act_reports_overflow_without_false_added_rows() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app, deadline) = fixture();
    install_rows(
        &engine,
        vec![
            row("RowA", "axtok1:row-a"),
            row("RowB", "axtok1:row-b"),
            row("RowC", "axtok1:row-c"),
        ],
    );
    engine.adapter.seams.lock().unwrap().effects.on_action = Some(mark_done);
    let (target, action) = click_run();

    let outcome = engine.act(&app, &target, &action, &deadline).unwrap();

    assert!(outcome.changes.overflow);
    assert_eq!(outcome.changes.from, outcome.changes.to);
    assert!(outcome.changes.records.is_empty());
}

#[test]
fn repeated_scanned_locates_preserve_prior_row_refs_and_hydrate_new_target() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app, deadline) = fixture();
    install_rows(
        &engine,
        vec![
            row("RowA", "axtok1:row-a"),
            row("RowB", "axtok1:row-b"),
            row("RowC", "axtok1:row-c"),
        ],
    );
    let before = engine.model(&app, None, &deadline).unwrap();
    let row_a = control(&before, "RowA");
    let row_b = control(&before, "RowB");
    let row_c = control(&before, "RowC");
    install_rows(
        &engine,
        vec![
            row("RowA", "axtok1:row-a"),
            row("RowB", "axtok1:row-b"),
            row("RowC", "axtok1:row-c"),
            row("RowD", "axtok1:row-d"),
        ],
    );
    let locator = EngineLocator::Match {
        name: Some("RowD".into()),
        role: Some("button".into()),
        text: None,
        within: None,
        nth: None,
        after: None,
    };

    let mut row_d = None;
    for _ in 0..5 {
        let found = engine.locate(&app, &locator, &deadline).unwrap();
        assert_eq!(found.len(), 1);
        row_d = Some(found[0]);
    }

    let latest = latest(&engine, &app, deadline);
    assert_eq!(latest, before);
    engine
        .with_state(&app, deadline, |_, state, _| {
            for id in [row_a, row_b, row_c] {
                assert!(state.table.knows(id));
                assert!(state.refs.iter().any(|binding| binding.id == id));
            }
            Ok(())
        })
        .unwrap();
    engine
        .act(
            &app,
            &Target::Id { id: row_a },
            &EngineAction::Click {
                count: 1,
                button: PointerButton::Left,
            },
            &deadline,
        )
        .unwrap();
    engine.observe(&app, row_d, None, &deadline).unwrap();
}

fn mark_working_then_finish_done(adapter: &FakeAdapter) {
    set_status(adapter, "Working");
    adapter.seams.lock().unwrap().effects.on_read = Some(finish_done_after_working_poll);
}

fn finish_done_after_working_poll(adapter: &FakeAdapter) {
    let at_action = adapter
        .seams
        .lock()
        .unwrap()
        .effects
        .reads_at_action
        .unwrap_or(0);
    if adapter.reads.lock().unwrap().len() >= at_action + 2 {
        set_status(adapter, "Done");
        adapter.seams.lock().unwrap().effects.on_read = None;
    }
}

#[test]
fn warm_scanned_act_with_two_post_polls_never_emits_false_added_rows() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app, deadline) = fixture();
    install_rows(
        &engine,
        vec![
            row("RowA", "axtok1:row-a"),
            row("RowB", "axtok1:row-b"),
            row("RowC", "axtok1:row-c"),
        ],
    );
    let before = engine.model(&app, None, &deadline).unwrap();
    engine.adapter.seams.lock().unwrap().effects.on_action = Some(mark_working_then_finish_done);
    let (target, action) = click_run();

    let outcome = engine.act(&app, &target, &action, &deadline).unwrap();

    assert_eq!(outcome.changes.from, before.version);
    assert_eq!(outcome.changes.to, before.version + 2);
    assert!(!outcome.changes.overflow);
    assert!(outcome.changes.records.iter().any(|record| matches!(
        record,
        crate::Change::Text { old, new, .. } if old == "Ready" && new == "Done"
    )));
    assert!(
        !outcome
            .changes
            .records
            .iter()
            .any(|record| matches!(record, crate::Change::Added { .. }))
    );
    let after = latest(&engine, &app, deadline);
    let replayed =
        crate::engine::model::apply(&before, &outcome.changes.records, outcome.changes.to).unwrap();
    assert_eq!(replayed, after);
}

#[test]
fn incomplete_scanned_locate_never_commits_or_corrupts_history() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app, deadline) = fixture();
    let mut incomplete = row("RowA", "axtok1:row-a");
    incomplete.subtree_truncated = true;
    install_rows(
        &engine,
        vec![
            incomplete,
            row("RowB", "axtok1:row-b"),
            row("RowC", "axtok1:row-c"),
        ],
    );
    let before = engine.model(&app, None, &deadline).unwrap();
    let locator = EngineLocator::Match {
        name: Some("Missing".into()),
        role: Some("button".into()),
        text: None,
        within: None,
        nth: None,
        after: None,
    };

    let error = engine.locate(&app, &locator, &deadline).unwrap_err();

    assert_eq!(error.code, crate::RefusalCode::Timeout);
    assert_eq!(latest(&engine, &app, deadline), before);
    let changes = engine
        .changes_since(&app, before.version, &deadline)
        .unwrap();
    let crate::ChangesSince::Changes(changes) = changes else {
        panic!("committed history must survive the ephemeral scan");
    };
    assert!(changes.records.is_empty());
    assert!(!changes.overflow);
}
