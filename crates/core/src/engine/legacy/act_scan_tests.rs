use super::LegacyEngine;
use crate::adapter::minimal_accessibility_node as node;
use crate::engine::legacy::{
    fake_adapter::{FakeAdapter, button, tree},
    legacy_home::LegacyHome,
};
use crate::wait::deadline::VirtualClock;
use crate::{
    Anchor, AppId, Deadline, Engine, EngineAction, EngineLocator, PointerButton, RefusalCode,
    Target,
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

fn named_button(name: &str, token: &str) -> crate::AccessibilityNode {
    let mut control = button(token);
    control.identity.name = Some(name.into());
    control
}

#[test]
fn nth_match_before_a_deferred_list_skips_the_list_and_delivers() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app, deadline) = fixture();
    let mut root = node("window", "Fixture");
    let mut group = node("group", "Panel");
    let mut table = node("table", "Files");
    let mut row = node("row", "");
    row.identity.name = None;
    row.subtree_truncated = true;
    table.children = vec![row];
    group.children = vec![
        named_button("E2E Choice", "axtok1:choice-1"),
        named_button("E2E Choice", "axtok1:choice-2"),
        table,
    ];
    root.children = vec![group];
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("w-1".into(), root);
    let target = Target::Locate {
        locator: EngineLocator::Match {
            name: Some("E2E Choice".into()),
            role: None,
            text: None,
            within: None,
            nth: Some(2),
            after: None,
        },
    };
    let action = EngineAction::Click {
        count: 1,
        button: PointerButton::Left,
    };

    let outcome = engine.act(&app, &target, &action, &deadline).unwrap();

    assert_eq!(outcome.delivery, crate::Delivery::Delivered);
    assert_eq!(engine.adapter.actions.lock().unwrap().len(), 1);
    assert_eq!(
        engine
            .adapter
            .seams
            .lock()
            .unwrap()
            .effects
            .last_token
            .as_deref(),
        Some("axtok1:choice-2")
    );
}

fn target_row(name: &str, token: &str) -> crate::AccessibilityNode {
    let mut row = node("row", "");
    row.identity.name = None;
    let mut cell = node("cell", "");
    cell.identity.name = None;
    cell.children = vec![named_button(name, token)];
    row.children = vec![cell];
    row
}

fn scoped_target_row(token: &str) -> crate::AccessibilityNode {
    let mut row = target_row("Save", token);
    let mut scope = node("statictext", "Scope");
    scope.identity.name = Some("Scope".into());
    row.children[0].children.insert(0, scope);
    row
}

#[test]
fn scoped_locator_scans_past_out_of_scope_matches_to_the_scoped_target() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app, deadline) = fixture();
    let mut table = node("table", "Files");
    table.children = vec![
        target_row("Save", "axtok1:out-1"),
        target_row("Save", "axtok1:out-2"),
        scoped_target_row("axtok1:scoped-save"),
    ];
    let mut root = tree("Ready", "axtok1:run");
    root.children[0].children.push(table);
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("w-1".into(), root);
    let target = Target::Locate {
        locator: EngineLocator::Match {
            name: Some("Save".into()),
            role: None,
            text: None,
            within: Some(Anchor::Text {
                text: "Scope".into(),
            }),
            nth: None,
            after: None,
        },
    };
    let action = EngineAction::Click {
        count: 1,
        button: PointerButton::Left,
    };

    let outcome = engine.act(&app, &target, &action, &deadline).unwrap();

    assert_eq!(outcome.delivery, crate::Delivery::Delivered);
    assert_eq!(
        engine
            .adapter
            .seams
            .lock()
            .unwrap()
            .effects
            .last_token
            .as_deref(),
        Some("axtok1:scoped-save")
    );
}

#[test]
fn ambiguous_scan_proof_survives_a_failed_second_hydration() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app, deadline) = fixture();
    let mut second = deferred_row("RowDupe", "axtok1:row-lost");
    second.presentation.hint = Some("scan-hydration-failure".into());
    engine.adapter.trees.lock().unwrap().insert(
        "w-1".into(),
        deferred_window_with_rows(vec![deferred_row("RowDupe", "axtok1:row-kept"), second]),
    );
    let target = Target::Locate {
        locator: EngineLocator::Match {
            name: Some("RowDupe".into()),
            role: Some("button".into()),
            text: None,
            within: None,
            nth: None,
            after: None,
        },
    };
    let action = EngineAction::Click {
        count: 1,
        button: PointerButton::Left,
    };

    let error = engine.act(&app, &target, &action, &deadline).unwrap_err();

    assert_eq!(error.code, RefusalCode::LocateAmbiguous);
    assert!(engine.adapter.actions.lock().unwrap().is_empty());
}

#[test]
fn scan_row_omissions_are_not_committed_as_window_removals() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app, deadline) = fixture();
    engine.adapter.trees.lock().unwrap().insert(
        "w-1".into(),
        deferred_window_with_rows(vec![
            deferred_row("RowRun", "axtok1:row-kept"),
            deferred_row("Other", "axtok1:row-other"),
        ]),
    );
    let before = engine.model(&app, None, &deadline).unwrap();

    let matches = engine
        .locate(
            &app,
            &EngineLocator::Match {
                name: Some("RowRun".into()),
                role: Some("button".into()),
                text: None,
                within: None,
                nth: None,
                after: None,
            },
            &deadline,
        )
        .unwrap();

    assert_eq!(matches.len(), 1);
    let latest = engine
        .with_state(&app, deadline, |_, state, _| {
            Ok(state.history.latest().cloned())
        })
        .unwrap();
    assert_eq!(latest.as_ref(), Some(&before));
    let changes = engine
        .changes_since(&app, before.version, &deadline)
        .unwrap();
    let crate::ChangesSince::Changes(changes) = changes else {
        panic!("scan must not evict the authoritative window model");
    };
    assert!(
        !changes
            .records
            .iter()
            .any(|record| matches!(record, crate::Change::Removed { .. })),
        "{:?}",
        changes.records
    );
}

fn deferred_group_row(name: &str, token: &str) -> crate::AccessibilityNode {
    let mut row = node("row", "");
    row.identity.name = None;
    let mut cell = node("cell", "");
    cell.identity.name = None;
    let mut control = node("group", name);
    control.identity.retained_object = Some(token.into());
    control.presentation.available_actions = vec![crate::actions::capability::CLICK.into()];
    control.presentation.bounds = Some(crate::Rect {
        x: 1.0,
        y: 1.0,
        width: 20.0,
        height: 20.0,
    });
    cell.children = vec![control];
    row.children = vec![cell];
    row
}

#[test]
fn actionable_group_in_deferred_row_proves_ambiguity_with_candidates() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app, deadline) = fixture();
    let mut root = tree("Ready", "axtok1:run");
    let mut table = node("table", "Files");
    table.children = vec![
        deferred_row("Open", "axtok1:row-0"),
        deferred_group_row("Run", "axtok1:row-1"),
    ];
    root.children[0].children.push(table);
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("w-1".into(), root);
    let (target, action) = click_run();

    let error = engine.act(&app, &target, &action, &deadline).unwrap_err();

    assert_eq!(error.code, RefusalCode::LocateAmbiguous);
    assert!(error.candidates.len() >= 2);
    assert!(engine.adapter.actions.lock().unwrap().is_empty());
}
