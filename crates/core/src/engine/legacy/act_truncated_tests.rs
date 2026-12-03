use super::LegacyEngine;
use crate::adapter::minimal_accessibility_node as node;
use crate::engine::legacy::{
    fake_adapter::{FakeAdapter, button, tree},
    legacy_home::LegacyHome,
};
use crate::wait::deadline::{VirtualClock, sleep};
use crate::{
    AppId, Deadline, Delivery, Direction, Engine, EngineAction, EngineLocator, PointerButton,
    RefusalCode, ScrollTo, Target,
};
use std::time::Duration;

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

fn truncated_run_window() -> crate::AccessibilityNode {
    let mut root = tree("Ready", "axtok1:run");
    let group = &mut root.children[0];
    group.subtree_truncated = true;
    group.children_count = Some(4);
    root
}

#[test]
fn a_locator_match_cut_before_a_possible_duplicate_never_delivers() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app, deadline) = fixture();
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("w-1".into(), truncated_run_window());
    let (target, action) = click_run();

    let error = engine.act(&app, &target, &action, &deadline).unwrap_err();

    assert_eq!(error.code, RefusalCode::DeadlineBeforeSend);
    assert!(engine.adapter.actions.lock().unwrap().is_empty());
}

#[test]
fn a_truncated_pre_read_that_holds_the_target_never_delivers() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app, deadline) = fixture();
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("w-1".into(), truncated_run_window());
    engine.adapter.seams.lock().unwrap().effects.on_read = Some(|adapter| {
        if adapter.reads.lock().unwrap().len() != 1 {
            return;
        }
        let budget = {
            let mut seams = adapter.seams.lock().unwrap();
            seams.effects.on_read = None;
            *seams.effects.reads.window_budgets.last().unwrap()
        };
        assert_eq!(budget, 9_750, "locate read budget");
        sleep(Duration::from_millis(budget));
    });
    let (target, action) = click_run();

    let error = engine.act(&app, &target, &action, &deadline).unwrap_err();

    assert_eq!(error.code, RefusalCode::DeadlineBeforeSend);
    assert_eq!(error.details.unwrap()["kind"], "locator_incomplete");
    assert!(engine.adapter.actions.lock().unwrap().is_empty());
}

#[test]
fn a_complete_read_with_one_locator_match_still_delivers() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app, deadline) = fixture();
    let (target, action) = click_run();

    let outcome = engine.act(&app, &target, &action, &deadline).unwrap();

    assert_eq!(outcome.delivery, Delivery::Delivered);
    assert_eq!(engine.adapter.actions.lock().unwrap().len(), 1);
}

#[test]
fn a_block_match_cut_before_a_possible_duplicate_never_delivers() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app, deadline) = fixture();
    let mut root = node("window", "Fixture");
    let mut block = node("list", "Messages");
    let mut first = button("axtok1:first");
    first.identity.name = Some("First".into());
    block.children = vec![first];
    block.children_count = Some(3);
    block.subtree_truncated = true;
    root.children = vec![block];
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("w-1".into(), root);

    let error = engine
        .act(
            &app,
            &Target::Block {
                label: "Messages".into(),
            },
            &EngineAction::Scroll {
                to: ScrollTo::Down { amount: 3 },
            },
            &deadline,
        )
        .unwrap_err();

    assert_eq!(error.code, RefusalCode::DeadlineBeforeSend);
    assert!(engine.adapter.actions.lock().unwrap().is_empty());
    assert!(
        !engine
            .adapter
            .actions
            .lock()
            .unwrap()
            .iter()
            .any(|request| matches!(request.action, crate::Action::Scroll(Direction::Down, 3)))
    );
}

fn two_button_window() -> crate::AccessibilityNode {
    let mut root = tree("Ready", "axtok1:run");
    let mut later = button("axtok1:later");
    later.identity.name = Some("Later".into());
    root.children[0].children.push(later);
    root
}

fn truncated_without_later() -> crate::AccessibilityNode {
    let mut partial = two_button_window();
    let group = &mut partial.children[0];
    group.children.pop();
    group.children_count = Some(3);
    group.subtree_truncated = true;
    partial
}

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

#[test]
fn a_tokened_ref_beyond_the_truncation_cut_still_resolves_strictly() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app, deadline) = fixture();
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("w-1".into(), two_button_window());
    let later = engine.locate(&app, &named("Later"), &deadline).unwrap()[0];
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("w-1".into(), truncated_without_later());
    let model = engine.model(&app, None, &deadline).unwrap();
    assert!(model.truncated.is_some());
    assert!(!crate::engine::legacy::model_walk::contains(&model, later));
    engine.adapter.reads.lock().unwrap().clear();

    let outcome = engine
        .act(&app, &Target::Id { id: later }, &click_run().1, &deadline)
        .unwrap();

    assert_eq!(outcome.delivery, Delivery::Delivered);
    assert_eq!(engine.adapter.actions.lock().unwrap().len(), 1);
    assert_eq!(
        engine.adapter.seams.lock().unwrap().effects.reads_at_action,
        Some(0)
    );
    assert_eq!(
        engine
            .adapter
            .seams
            .lock()
            .unwrap()
            .effects
            .last_token
            .as_deref(),
        Some("axtok1:later")
    );
}

#[test]
fn a_tokened_ref_missing_from_a_refreshed_truncated_read_reaches_strict_resolution() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app, deadline) = fixture();
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("w-1".into(), two_button_window());
    let later = engine.locate(&app, &named("Later"), &deadline).unwrap()[0];
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("w-1".into(), truncated_without_later());
    engine
        .with_state(&app, deadline, |_, state, file| {
            state.observation_busy = true;
            state.save(file)
        })
        .unwrap();
    engine.adapter.reads.lock().unwrap().clear();

    let outcome = engine
        .act(&app, &Target::Id { id: later }, &click_run().1, &deadline)
        .unwrap();

    assert_eq!(outcome.delivery, Delivery::Delivered);
    assert_eq!(engine.adapter.actions.lock().unwrap().len(), 1);
    assert_eq!(
        engine.adapter.seams.lock().unwrap().effects.reads_at_action,
        Some(1)
    );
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

fn deferred_window(row_names: &[&str]) -> crate::AccessibilityNode {
    let mut root = tree("Ready", "axtok1:run");
    let mut table = node("table", "Files");
    table.children = row_names
        .iter()
        .enumerate()
        .map(|(index, name)| deferred_row(name, &format!("axtok1:row-{index}")))
        .collect();
    root.children[0].children.push(table);
    root
}

fn scanned_nodes_read(engine: &LegacyEngine<FakeAdapter>, app: &AppId, deadline: Deadline) -> u32 {
    engine
        .with_state(app, deadline, |_, state, _| {
            Ok(state
                .history
                .latest()
                .and_then(|model| model.truncated.as_ref())
                .map(|truncated| truncated.nodes_read)
                .unwrap_or(0))
        })
        .unwrap()
}

#[test]
fn chrome_match_with_exhaustively_scanned_clean_rows_delivers() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app, deadline) = fixture();
    engine.adapter.trees.lock().unwrap().insert(
        "w-1".into(),
        deferred_window(&["Open", "Move", "Copy", "Delete", "Rename"]),
    );
    let (target, action) = click_run();

    let outcome = engine.act(&app, &target, &action, &deadline).unwrap();

    assert_eq!(outcome.delivery, Delivery::Delivered);
    assert_eq!(engine.adapter.actions.lock().unwrap().len(), 1);
    assert!(
        scanned_nodes_read(&engine, &app, deadline) < 8,
        "no row branch may be hydrated for a chrome-only match"
    );
}

#[test]
fn deferred_row_duplicate_refuses_ambiguous_without_delivery() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app, deadline) = fixture();
    engine.adapter.trees.lock().unwrap().insert(
        "w-1".into(),
        deferred_window(&["Open", "Run", "Copy", "Delete", "Rename"]),
    );
    let (target, action) = click_run();

    let error = engine.act(&app, &target, &action, &deadline).unwrap_err();

    assert_eq!(error.code, RefusalCode::LocateAmbiguous);
    assert!(engine.adapter.actions.lock().unwrap().is_empty());
}

#[test]
fn deferred_row_unique_match_hydrates_only_matching_branch() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app, deadline) = fixture();
    engine.adapter.trees.lock().unwrap().insert(
        "w-1".into(),
        deferred_window(&["Open", "Move", "files1-row-6", "Delete", "Rename"]),
    );
    let locator = EngineLocator::Match {
        name: Some("files1-row-6".into()),
        role: Some("button".into()),
        text: None,
        within: None,
        nth: None,
        after: None,
    };

    let matches = engine.locate(&app, &locator, &deadline).unwrap();

    assert_eq!(matches.len(), 1);
    let nodes_read = scanned_nodes_read(&engine, &app, deadline);
    assert!(
        nodes_read > 0 && nodes_read < 11,
        "only the matching three-node row branch may be hydrated; nodes_read={nodes_read}"
    );
    let evidence = engine
        .with_state(&app, deadline, |_, state, _| {
            Ok(state.entry(matches[0]).map(|entry| {
                (
                    entry.capabilities.available_actions.clone(),
                    entry.identity.retained_object.clone(),
                )
            }))
        })
        .unwrap()
        .expect("hydrated row button keeps a ref entry");
    assert!(
        evidence
            .0
            .iter()
            .any(|action| action.eq_ignore_ascii_case("click"))
    );
    assert_eq!(evidence.1.as_deref(), Some("axtok1:row-2"));
}
