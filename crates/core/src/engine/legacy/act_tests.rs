use super::LegacyEngine;
use crate::adapter::minimal_accessibility_node;
use crate::engine::legacy::fake_adapter::FakeAdapter;
use crate::engine::legacy::legacy_home::LegacyHome;
use crate::wait::deadline::VirtualClock;
use crate::{
    Action, ActionResult, ActionStep, AdapterError, AppId, BlockKind, Change, Deadline, Delivery,
    Direction, Engine, EngineAction, EngineLocator, Item, NodeId, PointerButton, Readback,
    RefusalCode, ScrollTo, Target,
};

fn fixture() -> (LegacyEngine<FakeAdapter>, AppId, Deadline) {
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::standard().unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    (engine, app, deadline)
}

fn menu_path() -> EngineLocator {
    EngineLocator::MenuPath {
        segments: vec!["File".into(), "Export…".into()],
    }
}

fn click() -> EngineAction {
    EngineAction::Click {
        count: 1,
        button: PointerButton::Left,
    }
}

fn select_text() -> EngineAction {
    EngineAction::SelectText {
        text: "chosen".into(),
        before: Some("prefix ".into()),
        after: Some(" suffix".into()),
    }
}

fn editor(engine: &LegacyEngine<FakeAdapter>, app: &AppId, deadline: &Deadline) -> NodeId {
    {
        let mut trees = engine.adapter.trees.lock().unwrap();
        let node = &mut trees.get_mut("w-1").unwrap().children[0].children[1];
        node.role = "textfield".into();
        node.identity.name = Some("Editor".into());
        node.identity.value = Some("prefix chosen suffix".into());
        node.presentation.available_actions = vec![crate::actions::capability::SET_VALUE.into()];
    }
    engine
        .locate(
            app,
            &EngineLocator::Match {
                name: Some("Editor".into()),
                role: None,
                text: None,
                within: None,
                nth: None,
                after: None,
            },
            deadline,
        )
        .unwrap()[0]
}

fn refused(kind: &str) -> AdapterError {
    AdapterError::internal("adapter refused before dispatch")
        .with_details(serde_json::json!({ "kind": kind }))
        .unsent()
}

fn mac_menu_refusal(kind: &str) -> AdapterError {
    let (code, message, details) = match kind {
        "menu_path_not_found" => (
            crate::ErrorCode::ElementNotFound,
            "Menu path segment 2 \"Export…\" is not in that menu",
            serde_json::json!({"kind": kind, "segment": 1, "available": ["New", "Open…", "Save"], "retryable": false}),
        ),
        "target_disabled" => (
            crate::ErrorCode::ActionFailed,
            "Menu item \"Export…\" (segment 2) is disabled",
            serde_json::json!({"kind": kind, "segment": 1, "retryable": false}),
        ),
        _ => (
            crate::ErrorCode::AmbiguousTarget,
            "Menu path segment 2 \"Export…\" matches more than one item",
            serde_json::json!({"kind": kind, "segment": 1, "matches": ["Export…", "Export"], "retryable": false}),
        ),
    };
    AdapterError::new(code, message)
        .with_details(details)
        .unsent()
}

#[test]
fn directional_block_scroll_uses_its_own_ref_with_only_text_children() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app, deadline) = fixture();
    let mut window = minimal_accessibility_node("window", "Fixture");
    let mut area = minimal_accessibility_node("listbox", "Messages");
    area.identity.retained_object = Some("axtok1:messages".into());
    area.presentation.available_actions = vec![crate::actions::capability::SCROLL.into()];
    area.children = vec![minimal_accessibility_node("statictext", "First message")];
    area.children_count = Some(2);
    window.children = vec![area];
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("w-1".into(), window);

    let model = engine.model(&app, None, &deadline).unwrap();
    let [Item::Block(block)] = model.windows[0].body.items.as_slice() else {
        panic!("expected a scrollable block");
    };
    assert!(matches!(&block.items[..], [Item::Text(text)] if text.text == "First message"));

    let outcome = engine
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
        .unwrap();

    assert_eq!(outcome.target, block.id);
    assert_eq!(outcome.delivery, Delivery::Delivered);
    let actions = engine.adapter.actions.lock().unwrap();
    assert_eq!(actions.len(), 1);
    assert!(matches!(
        actions[0].action,
        Action::Scroll(Direction::Down, 3)
    ));
    let seams = engine.adapter.seams.lock().unwrap();
    assert_eq!(seams.effects.last_token.as_deref(), Some("axtok1:messages"));
}

#[test]
fn menu_press_addresses_the_app_and_reloads_the_newly_focused_window() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app, deadline) = fixture();
    let model = engine.model(&app, None, &deadline).unwrap();
    assert!(model.focused.is_none());
    assert!(model.menubar.is_none());
    {
        let mut windows = engine.adapter.windows.lock().unwrap();
        windows[0].state.is_focused = false;
        windows[1].state.is_focused = true;
    }
    engine.adapter.seams.lock().unwrap().menu_focus = Some("w-1".into());
    engine.adapter.reads.lock().unwrap().clear();

    let target = Target::Locate {
        locator: menu_path(),
    };
    let outcome = engine.act(&app, &target, &click(), &deadline).unwrap();
    assert_eq!(outcome.target, model.windows[1].id);
    assert_eq!(outcome.delivery, Delivery::Delivered);
    assert!(outcome.changes.records.iter().any(|change| matches!(
        change,
        Change::Text { old, new, .. } if old == "Ready" && new == "Done"
    )));
    assert!(outcome.readback.is_none());
    let reads = engine.adapter.reads.lock().unwrap();
    assert_eq!(&reads[..2], ["w-2", "w-1"]);
    assert!(reads[2..].iter().all(|window| window == "w-1"));
    let seams = engine.adapter.seams.lock().unwrap();
    assert_eq!(seams.menus.len(), 1);
    assert_eq!(seams.menus[0].pid.get(), u32::try_from(app.pid).unwrap());
    assert_eq!(seams.menus[0].segments, ["File", "Export…"]);
    assert!(engine.adapter.actions.lock().unwrap().is_empty());
}

#[test]
fn menu_press_uses_the_menubar_id_when_available() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app, deadline) = fixture();
    let mut menubar = minimal_accessibility_node("menubar", "Menu bar");
    let mut file = minimal_accessibility_node("menuitem", "File");
    file.children
        .push(minimal_accessibility_node("menuitem", "Export"));
    menubar.children = vec![file, minimal_accessibility_node("menuitem", "Edit")];
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("menubar".into(), menubar);
    let bar = engine
        .model(&app, None, &deadline)
        .unwrap()
        .menubar
        .unwrap();
    assert_eq!(bar.kind, BlockKind::Menu);
    assert!(
        matches!(&bar.items[..], [Item::Control(file), Item::Control(edit)]
        if file.name == "File" && edit.name == "Edit")
    );
    let target = Target::Locate {
        locator: menu_path(),
    };
    engine.adapter.reads.lock().unwrap().clear();
    engine
        .adapter
        .seams
        .lock()
        .unwrap()
        .effects
        .reads
        .menubar
        .count = 0;
    assert_eq!(
        engine
            .act(&app, &target, &click(), &deadline)
            .unwrap()
            .target,
        bar.id
    );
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
    assert!(engine.adapter.reads.lock().unwrap().len() > 2);
    engine
        .with_state(&app, deadline, |_, state, _| {
            assert_eq!(state.history.latest().unwrap().menubar.as_ref(), Some(&bar));
            Ok(())
        })
        .unwrap();
}

#[test]
fn action_refusals_after_locating_carry_the_target_and_operation() {
    let _home = LegacyHome::new();
    let (engine, app, deadline) = fixture();
    let locator = EngineLocator::Match {
        name: Some("Run".into()),
        role: None,
        text: None,
        within: None,
        nth: None,
        after: None,
    };
    let id = engine.locate(&app, &locator, &deadline).unwrap()[0];
    let action = EngineAction::Click {
        count: 2,
        button: PointerButton::Right,
    };
    let error = engine
        .act(&app, &Target::Locate { locator }, &action, &deadline)
        .unwrap_err();
    assert_eq!(error.code, RefusalCode::ActionNotSupported);
    let details = error.details.unwrap();
    assert_eq!(details["node_id"], id.0);
    assert_eq!(details["operation"], "right-click");
    assert!(engine.adapter.actions.lock().unwrap().is_empty());
}

fn sized_select(
    engine: &LegacyEngine<FakeAdapter>,
    app: &AppId,
    deadline: &Deadline,
    options: Vec<&str>,
) -> NodeId {
    {
        let mut trees = engine.adapter.trees.lock().unwrap();
        let node = &mut trees.get_mut("w-1").unwrap().children[0].children[1];
        *node = minimal_accessibility_node("combobox", "Size");
        node.identity.retained_object = Some("axtok1:size".into());
        node.presentation.available_actions = vec![crate::actions::capability::SELECT.into()];
        node.children = options
            .into_iter()
            .map(|option| minimal_accessibility_node("option", option))
            .collect();
    }
    engine
        .locate(
            app,
            &EngineLocator::Match {
                name: Some("Size".into()),
                role: None,
                text: None,
                within: None,
                nth: None,
                after: None,
            },
            deadline,
        )
        .unwrap()[0]
}

#[test]
fn select_refuses_a_missing_or_duplicated_option_before_dispatch() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    for (options, requested, code, detail, count) in [
        (
            vec!["S", "M", "L"],
            "XL",
            RefusalCode::OptionUnavailable,
            "options",
            3,
        ),
        (
            vec!["S", "M", "M"],
            "M",
            RefusalCode::OptionAmbiguous,
            "matches",
            2,
        ),
    ] {
        let (engine, app, deadline) = fixture();
        let id = sized_select(&engine, &app, &deadline, options.clone());
        let error = engine
            .act(
                &app,
                &Target::Id { id },
                &EngineAction::Select {
                    option: requested.into(),
                },
                &deadline,
            )
            .unwrap_err();
        assert_eq!(error.code, code);
        let details = error.details.unwrap();
        assert_eq!(details["option"], requested);
        assert_eq!(details[detail].as_array().unwrap().len(), count);
        assert_eq!(details["node_id"], id.0);
        assert_eq!(details["operation"], "select");
        assert!(engine.adapter.actions.lock().unwrap().is_empty());
    }
}

#[test]
fn select_dispatches_the_one_matching_option() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app, deadline) = fixture();
    let id = sized_select(&engine, &app, &deadline, vec!["S", "M", "L"]);
    let outcome = engine
        .act(
            &app,
            &Target::Id { id },
            &EngineAction::Select { option: "M".into() },
            &deadline,
        )
        .unwrap();
    assert_eq!(outcome.target, id);
    let actions = engine.adapter.actions.lock().unwrap();
    assert!(matches!(&actions[0].action, Action::Select(option) if option == "M"));
}

#[test]
fn menu_path_refusals_preserve_codes_without_dispatching_a_press() {
    let _home = LegacyHome::new();
    let (engine, app, deadline) = fixture();
    let target = Target::Locate {
        locator: menu_path(),
    };
    for (kind, code) in [
        ("menu_path_not_found", RefusalCode::MenuPathNotFound),
        ("target_disabled", RefusalCode::ElementDisabled),
        ("menu_path_ambiguous", RefusalCode::LocateAmbiguous),
    ] {
        engine.adapter.seams.lock().unwrap().menu_result = Some(Err(mac_menu_refusal(kind)));
        let error = engine.act(&app, &target, &click(), &deadline).unwrap_err();
        assert_eq!(error.code, code);
        let details = error.details.clone().unwrap();
        assert_eq!(details["kind"], kind);
        assert_eq!(details["segments"], serde_json::json!(["File", "Export…"]));
        assert!(!error.message.starts_with("Menu path segment"), "{error:?}");
        assert!(!error.message.starts_with("Menu item"), "{error:?}");
        let seams = engine.adapter.seams.lock().unwrap();
        assert!(seams.menu_result.is_none());
        assert!(seams.menus.is_empty());
        assert!(engine.adapter.actions.lock().unwrap().is_empty());
    }
    assert_eq!(*engine.adapter.reads.lock().unwrap(), ["w-1", "w-1", "w-1"]);
}

#[test]
fn menu_path_requires_a_single_left_click_and_cannot_be_located() {
    let _home = LegacyHome::new();
    let (engine, app, deadline) = fixture();
    let target = Target::Locate {
        locator: menu_path(),
    };
    for action in [
        EngineAction::Focus,
        EngineAction::Click {
            count: 2,
            button: PointerButton::Left,
        },
        EngineAction::Click {
            count: 1,
            button: PointerButton::Right,
        },
    ] {
        let error = engine.act(&app, &target, &action, &deadline).unwrap_err();
        assert_eq!(error.code, RefusalCode::ActionNotSupported);
    }
    let error = engine.locate(&app, &menu_path(), &deadline).unwrap_err();
    assert_eq!(error.code, RefusalCode::ActionNotSupported);
    assert!(engine.adapter.seams.lock().unwrap().menus.is_empty());
    assert!(engine.adapter.actions.lock().unwrap().is_empty());
    assert!(engine.adapter.reads.lock().unwrap().is_empty());
}

#[test]
fn text_selection_passes_the_strict_ref_and_only_reads_back_verified_text() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app, deadline) = fixture();
    let id = editor(&engine, &app, &deadline);
    let target = Target::Id { id };
    engine.adapter.seams.lock().unwrap().text_result = Some(Ok(ActionResult::from_execution(
        &Action::SetFocus,
        vec![ActionStep::succeeded("selected_range").with_verified(true)],
    )));

    let outcome = engine
        .act(&app, &target, &select_text(), &deadline)
        .unwrap();
    assert_eq!(outcome.target, id);
    assert_eq!(
        outcome.delivery,
        Delivery::Verified {
            signal: "selected_range".into(),
        }
    );
    assert_eq!(
        outcome.readback,
        Some(Readback::Value {
            value: "chosen".into()
        })
    );
    {
        let seams = engine.adapter.seams.lock().unwrap();
        let [(entry, request)] = seams.selections.as_slice() else {
            panic!("expected one selection");
        };
        assert_eq!(entry.identity.name.as_deref(), Some("Editor"));
        assert_eq!(
            entry.identity.retained_object.as_deref(),
            Some("axtok1:run")
        );
        assert_eq!(request.text, "chosen");
        assert_eq!(request.before.as_deref(), Some("prefix "));
        assert_eq!(request.after.as_deref(), Some(" suffix"));
    }
    let unverified = engine
        .act(&app, &target, &select_text(), &deadline)
        .unwrap();
    assert_eq!(unverified.delivery, Delivery::Delivered);
    assert!(unverified.readback.is_none());
    assert!(engine.adapter.actions.lock().unwrap().is_empty());
}

#[test]
fn text_selection_refuses_missing_and_ambiguous_matches_without_dispatch() {
    let _home = LegacyHome::new();
    let (engine, app, deadline) = fixture();
    let target = Target::Id {
        id: editor(&engine, &app, &deadline),
    };
    for (kind, code) in [
        ("text_not_found", RefusalCode::LocateNotFound),
        ("text_ambiguous", RefusalCode::LocateAmbiguous),
    ] {
        engine.adapter.seams.lock().unwrap().text_result = Some(Err(refused(kind)));
        let error = engine
            .act(&app, &target, &select_text(), &deadline)
            .unwrap_err();
        assert_eq!(error.code, code);
        assert_eq!(error.details.unwrap()["kind"], kind);
        let seams = engine.adapter.seams.lock().unwrap();
        assert!(seams.text_result.is_none());
        assert!(seams.selections.is_empty());
    }
    assert!(engine.adapter.actions.lock().unwrap().is_empty());
}

#[test]
fn text_selection_does_not_dispatch_if_strict_ref_resolution_fails() {
    let _home = LegacyHome::new();
    let (engine, app, deadline) = fixture();
    let target = Target::Id {
        id: editor(&engine, &app, &deadline),
    };
    engine.adapter.seams.lock().unwrap().strict_error = Some(AdapterError::stale_ref("e1"));
    let error = engine
        .act(&app, &target, &select_text(), &deadline)
        .unwrap_err();
    assert_eq!(error.code, RefusalCode::StaleRef);
    let seams = engine.adapter.seams.lock().unwrap();
    assert!(seams.strict_error.is_none());
    assert!(seams.selections.is_empty());
}
