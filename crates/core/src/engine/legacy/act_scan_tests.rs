use super::LegacyEngine;
use crate::adapter::minimal_accessibility_node as node;
use crate::engine::legacy::{
    fake_adapter::{FakeAdapter, button, tree},
    legacy_home::LegacyHome,
};
use crate::wait::deadline::VirtualClock;
use crate::{
    AppId, Deadline, Engine, EngineAction, EngineLocator, PointerButton, RefusalCode, Target,
};

fn fixture() -> (LegacyEngine<FakeAdapter>, AppId, Deadline) {
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(15_000).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    (engine, app, deadline)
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

fn deferred_row(name: &str, token: &str) -> crate::AccessibilityNode {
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

fn deferred_text_row(text: &str) -> crate::AccessibilityNode {
    let mut row = node("row", "");
    row.identity.name = None;
    let mut cell = node("cell", "");
    cell.identity.name = None;
    let mut label = node("statictext", "");
    label.identity.name = None;
    label.identity.value = Some(text.into());
    cell.children = vec![label];
    row.children = vec![cell];
    row
}

fn deferred_window_with_rows(rows: Vec<crate::AccessibilityNode>) -> crate::AccessibilityNode {
    let mut root = tree("Ready", "axtok1:run");
    let mut table = node("table", "Files");
    table.children = rows;
    root.children[0].children.push(table);
    root
}

#[test]
fn non_candidate_row_text_never_hides_a_real_duplicate_control() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app, deadline) = fixture();
    let rows = vec![
        deferred_text_row("Run"),
        deferred_text_row("Run"),
        deferred_row("Run", "axtok1:row-real"),
    ];
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("w-1".into(), deferred_window_with_rows(rows));
    let (target, action) = click_run();

    let error = engine.act(&app, &target, &action, &deadline).unwrap_err();

    assert_eq!(error.code, RefusalCode::LocateAmbiguous);
    assert!(engine.adapter.actions.lock().unwrap().is_empty());
}

#[test]
fn deferred_role_match_canonicalizes_textfield_to_textbox() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app, deadline) = fixture();
    let mut row = deferred_row("Save", "axtok1:field");
    let cell = &mut row.children[0];
    cell.children[0].role = "textfield".into();
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("w-1".into(), deferred_window_with_rows(vec![row]));
    let locator = EngineLocator::Match {
        name: Some("Save".into()),
        role: Some("textbox".into()),
        text: None,
        within: None,
        nth: None,
        after: None,
    };

    let matches = engine.locate(&app, &locator, &deadline).unwrap();

    assert_eq!(matches.len(), 1);
}
