use super::*;
use crate::actions::capability::TYPE_TEXT;
use crate::adapter::minimal_accessibility_node;
use crate::engine::legacy::{fake_adapter::FakeAdapter, legacy_home::LegacyHome};
use crate::tree::state::FOCUSED;
use crate::wait::deadline::VirtualClock;
use crate::{
    ActionResult, AdapterError, Change, Engine, EngineAction, EngineLocator, ErrorCode, Settle,
    Target, WINDOW_INVENTORY_TIMEOUT_KIND,
};
use serde_json::json;

fn install_menubar(engine: &LegacyEngine<FakeAdapter>) {
    let mut menubar = minimal_accessibility_node("menubar", "Menu bar");
    menubar
        .children
        .push(minimal_accessibility_node("menuitem", "File"));
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("menubar".into(), menubar);
}

fn install_editor(engine: &LegacyEngine<FakeAdapter>, focused: bool) {
    let mut trees = engine.adapter.trees.lock().unwrap();
    let editor = &mut trees.get_mut("w-1").unwrap().children[0].children[1];
    editor.role = "textfield".into();
    editor.identity.name = Some("Editor".into());
    editor.identity.value = Some(String::new());
    editor.presentation.available_actions = vec![TYPE_TEXT.into()];
    if focused {
        editor.presentation.states = vec![FOCUSED.into()];
    }
}

fn verified_action(engine: &LegacyEngine<FakeAdapter>, action: &str) {
    *engine.adapter.next_action.lock().unwrap() = Some(Ok(ActionResult::delivered_unverified(
        action,
    )
    .with_verified_delivery()));
}

fn satisfied_type(engine: &LegacyEngine<FakeAdapter>) {
    *engine.adapter.next_action.lock().unwrap() =
        Some(Ok(ActionResult::satisfied_without_delivery("type")));
}

fn post_action_reads(adapter: &FakeAdapter) -> usize {
    let action_reads = adapter
        .seams
        .lock()
        .unwrap()
        .effects
        .reads_at_action
        .unwrap_or(0);
    adapter
        .reads
        .lock()
        .unwrap()
        .len()
        .saturating_sub(action_reads)
}

fn slow_first_post_action_read(adapter: &FakeAdapter) {
    if post_action_reads(adapter) == 1 {
        sleep(Duration::from_millis(150));
        adapter.seams.lock().unwrap().effects.on_read = None;
    }
}

fn slow_first_post_action_read_then_unfocus_windows(adapter: &FakeAdapter) {
    if post_action_reads(adapter) == 1 {
        sleep(Duration::from_millis(150));
        for window in adapter.windows.lock().unwrap().iter_mut() {
            window.state.is_focused = false;
        }
        adapter.seams.lock().unwrap().effects.on_read = None;
    }
}

fn slow_first_post_action_read_then_reverse_windows(adapter: &FakeAdapter) {
    if post_action_reads(adapter) == 1 {
        sleep(Duration::from_millis(150));
        adapter.windows.lock().unwrap().reverse();
        adapter.seams.lock().unwrap().effects.on_read = None;
    }
}

fn slow_first_post_action_read_then_stall_inventory(adapter: &FakeAdapter) {
    if post_action_reads(adapter) == 1 {
        sleep(Duration::from_millis(150));
        let mut seams = adapter.seams.lock().unwrap();
        seams.effects.reads.inventory_errors.push_back((
            AdapterError::timeout("CoreGraphics window inventory stalled")
                .with_details(json!({ "kind": WINDOW_INVENTORY_TIMEOUT_KIND })),
            false,
        ));
        seams.effects.on_read = None;
    }
}

fn locate(name: &str) -> Target {
    Target::Locate {
        locator: EngineLocator::Match {
            name: Some(name.into()),
            role: None,
            text: None,
            within: None,
            nth: None,
            after: None,
        },
    }
}

fn type_text() -> EngineAction {
    EngineAction::Type {
        text: String::new(),
    }
}

fn click() -> EngineAction {
    EngineAction::Click {
        count: 1,
        button: crate::PointerButton::Left,
    }
}

#[test]
fn targeted_type_reads_no_extra_window_after_a_quiet_settle() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    install_menubar(&engine);
    install_editor(&engine, false);
    let deadline = Deadline::after(30_000).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    satisfied_type(&engine);
    engine.adapter.seams.lock().unwrap().effects.on_action = Some(|adapter| {
        adapter.seams.lock().unwrap().effects.on_read = Some(slow_first_post_action_read);
    });

    let outcome = engine
        .act(&app, &locate("Editor"), &type_text(), &deadline)
        .unwrap();

    assert_eq!(outcome.settle, Settle::Quiet { ms: 150 });
    assert!(outcome.model.is_some());
    assert_eq!(*engine.adapter.reads.lock().unwrap(), ["w-1", "w-1"]);
}

#[test]
fn untargeted_type_adds_only_the_focus_lookup_window_read() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    install_menubar(&engine);
    install_editor(&engine, true);
    let deadline = Deadline::after(30_000).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    let focused = engine
        .model(&app, None, &deadline)
        .unwrap()
        .focused
        .unwrap();
    satisfied_type(&engine);
    engine.adapter.seams.lock().unwrap().effects.on_action = Some(|adapter| {
        adapter.seams.lock().unwrap().effects.on_read = Some(slow_first_post_action_read);
    });

    let outcome = engine
        .act(&app, &Target::Id { id: focused }, &type_text(), &deadline)
        .unwrap();

    assert_eq!(outcome.settle, Settle::Quiet { ms: 150 });
    assert!(outcome.model.is_some());
    assert_eq!(*engine.adapter.reads.lock().unwrap(), ["w-1", "w-1"]);
}

#[test]
fn a_false_window_focus_bit_does_not_drop_the_carried_element_focus() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    install_menubar(&engine);
    install_editor(&engine, true);
    let deadline = Deadline::after(30_000).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    let focused = engine
        .model(&app, None, &deadline)
        .unwrap()
        .focused
        .unwrap();
    satisfied_type(&engine);
    engine.adapter.seams.lock().unwrap().effects.on_action = Some(|adapter| {
        adapter.seams.lock().unwrap().effects.on_read =
            Some(slow_first_post_action_read_then_unfocus_windows);
    });

    let outcome = engine
        .act(&app, &Target::Id { id: focused }, &type_text(), &deadline)
        .unwrap();

    assert_eq!(outcome.settle, Settle::Quiet { ms: 150 });
    let model = outcome.model.expect("the outcome carries its final model");
    assert_eq!(model.focused, Some(focused));
    assert!(
        !outcome
            .changes
            .records
            .iter()
            .any(|record| matches!(record, Change::Focus { .. }))
    );
}

#[test]
fn a_reordered_inventory_does_not_reorder_the_carried_windows() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    install_menubar(&engine);
    let deadline = Deadline::after(30_000).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    let before = engine.model(&app, None, &deadline).unwrap();
    let titles: Vec<_> = before
        .windows
        .iter()
        .map(|window| window.title.as_str())
        .collect();
    assert_eq!(titles, ["Main", "Extra"]);
    verified_action(&engine, "click");
    engine.adapter.seams.lock().unwrap().effects.on_action = Some(|adapter| {
        adapter.seams.lock().unwrap().effects.on_read =
            Some(slow_first_post_action_read_then_reverse_windows);
    });

    let outcome = engine
        .act(&app, &locate("Run"), &click(), &deadline)
        .unwrap();

    assert_eq!(outcome.settle, Settle::Quiet { ms: 150 });
    assert_eq!(outcome.changes.to, before.version);
    let model = outcome.model.expect("the outcome carries its final model");
    let titles: Vec<_> = model
        .windows
        .iter()
        .map(|window| window.title.as_str())
        .collect();
    assert_eq!(titles, ["Main", "Extra"]);
    let replayed =
        crate::engine::model::apply(&before, &outcome.changes.records, outcome.changes.to).unwrap();
    assert_eq!(replayed, model);
}

#[test]
fn a_nonterminal_menubar_refresh_error_falls_back_to_the_full_final_read() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    install_menubar(&engine);
    let deadline = Deadline::after(30_000).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    verified_action(&engine, "click");
    {
        let mut seams = engine.adapter.seams.lock().unwrap();
        seams
            .effects
            .reads
            .menubar
            .errors
            .push_back(AdapterError::new(ErrorCode::AppUnresponsive, "busy menu"));
        seams.effects.on_action = Some(|adapter| {
            adapter.seams.lock().unwrap().effects.on_read = Some(slow_first_post_action_read);
        });
    }

    let outcome = engine
        .act(&app, &locate("Run"), &click(), &deadline)
        .unwrap();

    assert_eq!(outcome.settle, Settle::Quiet { ms: 150 });
    assert!(outcome.model.is_some());
    assert!(outcome.model.as_ref().unwrap().menubar.is_some());
    assert!(!outcome.changes.overflow);
    assert_eq!(*engine.adapter.reads.lock().unwrap(), ["w-1", "w-1", "w-1"]);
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
        2
    );
}

#[test]
fn a_terminal_menubar_refresh_error_keeps_the_drop_model_path() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    install_menubar(&engine);
    let deadline = Deadline::after(30_000).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    verified_action(&engine, "click");
    {
        let mut seams = engine.adapter.seams.lock().unwrap();
        seams
            .effects
            .reads
            .menubar
            .errors
            .push_back(AdapterError::new(ErrorCode::AppNotFound, "app gone"));
        seams.effects.on_action = Some(|adapter| {
            adapter.seams.lock().unwrap().effects.on_read = Some(slow_first_post_action_read);
        });
    }

    let outcome = engine
        .act(&app, &locate("Run"), &click(), &deadline)
        .unwrap();

    assert_eq!(outcome.settle, Settle::Quiet { ms: 150 });
    assert!(outcome.model.is_none());
    assert_eq!(*engine.adapter.reads.lock().unwrap(), ["w-1", "w-1"]);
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

#[test]
fn a_cg_stall_in_the_menubar_refresh_halves_the_full_read_probe() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    install_menubar(&engine);
    let deadline = Deadline::after(30_000).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    verified_action(&engine, "click");
    engine.adapter.seams.lock().unwrap().effects.on_action = Some(|adapter| {
        adapter.seams.lock().unwrap().effects.on_read =
            Some(slow_first_post_action_read_then_stall_inventory);
    });

    let outcome = engine
        .act(&app, &locate("Run"), &click(), &deadline)
        .unwrap();

    assert_eq!(outcome.settle, Settle::Quiet { ms: 150 });
    assert!(outcome.model.is_some());
    assert_eq!(*engine.adapter.reads.lock().unwrap(), ["w-1", "w-1", "w-1"]);
    let budgets = &engine
        .adapter
        .seams
        .lock()
        .unwrap()
        .effects
        .reads
        .window_budgets;
    assert_eq!(*budgets.last().unwrap(), 563);
}
