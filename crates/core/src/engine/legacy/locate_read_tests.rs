use crate::adapter::minimal_accessibility_node as node;
use crate::engine::legacy::{
    fake_adapter::{FakeAdapter, button, tree},
    legacy_engine::LegacyEngine,
    legacy_home::LegacyHome,
};
use crate::{
    Anchor, Deadline, Engine, EngineAction, EngineError, EngineLocator, PointerButton, RefusalCode,
    Target,
};

fn missing_click(engine: &LegacyEngine<FakeAdapter>, deadline: Deadline) -> EngineError {
    let app = engine.apps(&deadline).unwrap().remove(0);
    engine
        .act(
            &app,
            &Target::Locate {
                locator: EngineLocator::Match {
                    name: Some("Missing".into()),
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
        .unwrap_err()
}

#[test]
fn an_empty_window_retries_a_missing_locator_once() {
    let _home = LegacyHome::new();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(5_000).unwrap();
    let mut empty = tree("Ready", "axtok1:run");
    empty.children.clear();
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("w-1".into(), empty);

    let error = missing_click(&engine, deadline);

    assert_eq!(error.code, RefusalCode::LocateNotFound);
    assert_eq!(engine.adapter.reads.lock().unwrap().len(), 2);
}

#[test]
fn a_deadline_truncated_read_fails_a_missing_locator_before_send() {
    let _home = LegacyHome::new();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(5_000).unwrap();
    let mut truncated = tree("Ready", "axtok1:run");
    truncated.subtree_truncated = true;
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("w-1".into(), truncated);

    let error = missing_click(&engine, deadline);

    assert_eq!(error.code, RefusalCode::DeadlineBeforeSend);
    assert_eq!(engine.adapter.reads.lock().unwrap().len(), 1);
}

#[test]
fn a_truncated_public_locate_read_times_out_instead_of_returning_a_partial_match() {
    let _home = LegacyHome::new();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(5_000).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    let mut truncated = tree("Ready", "axtok1:run");
    truncated.children[0].subtree_truncated = true;
    truncated.children[0].children_count = Some(4);
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("w-1".into(), truncated);

    let error = engine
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
        .unwrap_err();

    assert_eq!(error.code, RefusalCode::Timeout);
}

#[test]
fn an_engine_locate_read_still_refreshes_the_menubar() {
    let _home = LegacyHome::new();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(5_000).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    engine.adapter.trees.lock().unwrap().insert(
        "menubar".into(),
        crate::adapter::minimal_accessibility_node("menubar", "Menu bar"),
    );

    let matches = engine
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
        .unwrap();

    assert_eq!(matches.len(), 1);
    assert_eq!(
        engine
            .adapter
            .seams
            .lock()
            .unwrap()
            .effects
            .reads
            .menubar
            .count,
        1
    );
}

fn scan_row(name: &str, token: &str, truncated: bool) -> crate::AccessibilityNode {
    let mut row = node("row", "");
    row.identity.name = None;
    row.subtree_truncated = truncated;
    let mut cell = node("cell", "");
    cell.identity.name = None;
    let mut control = button(token);
    control.identity.name = Some(name.into());
    cell.children = vec![control];
    row.children = vec![cell];
    row
}

fn scan_window(label: &str, rows: Vec<crate::AccessibilityNode>) -> crate::AccessibilityNode {
    let mut root = tree(label, "axtok1:run");
    let mut table = node("table", "Files");
    table.children = rows;
    root.children[0].children.push(table);
    root
}

#[test]
fn deferred_scan_transport_error_or_deadline_refuses_locator_incomplete() {
    let _home = LegacyHome::new();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(5_000).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    let rows = vec![
        scan_row("Open", "axtok1:row-0", true),
        scan_row("Move", "axtok1:row-1", false),
    ];
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("w-1".into(), scan_window("Ready", rows));

    let error = engine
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
        .unwrap_err();

    assert_eq!(error.code, RefusalCode::Timeout);
    assert_eq!(error.details.unwrap()["kind"], "locator_incomplete");
}

#[test]
fn scope_text_duplicate_in_deferred_row_caught_by_scan() {
    let _home = LegacyHome::new();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(5_000).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    let rows = vec![
        scan_row("Open", "axtok1:row-0", false),
        scan_row("Section", "axtok1:row-1", false),
    ];
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("w-1".into(), scan_window("Section", rows));

    let error = engine
        .locate(
            &app,
            &EngineLocator::Match {
                name: Some("Run".into()),
                role: None,
                text: None,
                within: Some(Anchor::Text {
                    text: "Section".into(),
                }),
                nth: None,
                after: None,
            },
            &deadline,
        )
        .unwrap_err();

    assert_eq!(error.code, RefusalCode::LocateAmbiguous);
}
