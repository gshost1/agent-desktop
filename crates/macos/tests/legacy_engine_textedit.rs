//! Real-app checks for LegacyEngine on macOS. They drive TextEdit, so they are ignored by default; run them on a
//! Mac with Accessibility granted:
//! `cargo test -p agent-desktop-macos --test legacy_engine_textedit -- --ignored --test-threads=1`

use agent_desktop_core::{
    AppId, AppModel, Change, ChangesSince, Deadline, Delivery, Engine, EngineAction, EngineLocator,
    Item, LegacyEngine, NodeId, PointerButton, RefusalCode, RoleWord, Target, WaitCondition,
};
use agent_desktop_macos::MacOSAdapter;
use std::process::Command;
use std::time::Duration;

const FIXTURE_TEXT: &str = "alpha beta gamma";

fn deadline() -> Deadline {
    Deadline::after(15_000).unwrap()
}

fn open_fixture(engine: &LegacyEngine<MacOSAdapter>) -> AppId {
    let path = std::env::temp_dir().join("d2-legacy-engine-fixture.txt");
    std::fs::write(&path, FIXTURE_TEXT).unwrap();
    let status = Command::new("open")
        .args(["-a", "TextEdit"])
        .arg(&path)
        .status()
        .unwrap();
    assert!(status.success());
    for _ in 0..40 {
        std::thread::sleep(Duration::from_millis(250));
        if let Ok(apps) = engine.apps(&deadline())
            && let Some(app) = apps.into_iter().find(|app| app.name == "TextEdit")
        {
            std::thread::sleep(Duration::from_millis(500));
            return app;
        }
    }
    panic!("TextEdit did not start");
}

fn find_textbox(items: &[Item], needle: &str) -> Option<NodeId> {
    items.iter().find_map(|item| match item {
        Item::Control(control)
            if control.role == RoleWord::Textbox
                && control
                    .value
                    .as_deref()
                    .is_some_and(|value| value.contains(needle)) =>
        {
            Some(control.id)
        }
        Item::Block(block) => find_textbox(&block.items, needle),
        _ => None,
    })
}

fn document_textbox(model: &AppModel) -> NodeId {
    model
        .windows
        .iter()
        .find_map(|window| find_textbox(&window.body.items, "alpha beta"))
        .expect("the fixture document's text area is in the model")
}

#[test]
#[ignore = "drives TextEdit; run on a Mac with --ignored"]
fn the_engine_reads_types_and_reports_the_change_with_stable_ids() {
    let engine = LegacyEngine::new(MacOSAdapter::new());
    let app = open_fixture(&engine);
    let first = engine.model(&app, None, &deadline()).unwrap();
    let id = document_textbox(&first);
    let again = engine.model(&app, None, &deadline()).unwrap();
    assert_eq!(document_textbox(&again), id, "ids stay stable across reads");

    let located = engine
        .locate(
            &app,
            &EngineLocator::Match {
                name: None,
                role: Some("textbox".into()),
                text: Some("alpha beta".into()),
                within: None,
                nth: None,
                after: None,
            },
            &deadline(),
        )
        .unwrap();
    assert!(located.contains(&id));

    let outcome = engine
        .act(
            &app,
            &Target::Id { id },
            &EngineAction::Type {
                text: " delta".into(),
            },
            &deadline(),
        )
        .unwrap();
    assert!(
        matches!(
            outcome.delivery,
            Delivery::Verified { .. } | Delivery::Delivered
        ),
        "{:?}",
        outcome.delivery
    );
    assert!(
        outcome.changes.records.iter().any(|record| matches!(
            record,
            Change::Value { id: changed, new: Some(new), .. } if *changed == id && new.contains("delta")
        )),
        "{:?}",
        outcome.changes.records
    );

    let observed = engine
        .observe(&app, None, Some(first.version), &deadline())
        .unwrap();
    match observed.changes {
        Some(ChangesSince::Changes(set)) => assert_eq!(set.to, observed.model.version),
        other => panic!("expected changes since the first read, got {other:?}"),
    }
    let waited = engine
        .wait(
            &app,
            &WaitCondition::Text {
                text: "delta".into(),
            },
            &deadline(),
        )
        .unwrap();
    assert!(waited.met);
    assert!(
        !engine
            .search(&app, "delta", None, &deadline())
            .unwrap()
            .hits
            .is_empty()
    );
}

#[test]
#[ignore = "drives TextEdit; run on a Mac with --ignored"]
fn a_menu_path_opens_a_window_whose_full_view_comes_back_with_the_action() {
    let engine = LegacyEngine::new(MacOSAdapter::new());
    let app = open_fixture(&engine);
    engine.model(&app, None, &deadline()).unwrap();
    let outcome = engine
        .act(
            &app,
            &Target::Locate {
                locator: EngineLocator::MenuPath {
                    segments: vec!["File".into(), "New".into()],
                },
            },
            &EngineAction::Click {
                count: 1,
                button: PointerButton::Left,
            },
            &deadline(),
        )
        .unwrap();
    let opened = outcome
        .changes
        .records
        .iter()
        .find_map(|record| match record {
            Change::WindowOpened { window } => Some(window),
            _ => None,
        });
    let window = opened.expect("File > New reports the new window");
    assert!(
        !window.body.items.is_empty(),
        "the opened window carries its full view"
    );
}

#[test]
#[ignore = "drives TextEdit; run on a Mac with --ignored"]
fn an_id_from_another_engine_instance_is_refused_before_anything_is_sent() {
    let engine = LegacyEngine::new(MacOSAdapter::new());
    let app = open_fixture(&engine);
    engine.model(&app, None, &deadline()).unwrap();
    let foreign = NodeId(u64::MAX >> 1);
    let refused = engine
        .act(
            &app,
            &Target::Id { id: foreign },
            &EngineAction::Focus,
            &deadline(),
        )
        .unwrap_err();
    assert_eq!(refused.code, RefusalCode::StaleRef);
}
