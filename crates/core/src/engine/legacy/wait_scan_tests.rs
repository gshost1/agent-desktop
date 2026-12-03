use crate::adapter::minimal_accessibility_node as node;
use crate::engine::legacy::legacy_home::LegacyHome;
use crate::engine::legacy::{
    fake_adapter::{FakeAdapter, tree},
    legacy_engine::LegacyEngine,
};
use crate::wait::deadline::VirtualClock;
use crate::{AppId, Deadline, Engine, EngineLocator, Target, WaitCondition};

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
        .insert("w-1".into(), scan_window_without_run(false));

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
