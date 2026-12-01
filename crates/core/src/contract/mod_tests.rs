use super::action_outcome::ActionOutcome;
use super::app_id::AppId;
use super::app_model::AppModel;
use super::block::Block;
use super::block_kind::BlockKind;
use super::change::Change;
use super::change_set::ChangeSet;
use super::changes_since::ChangesSince;
use super::control::Control;
use super::control_state::ControlState;
use super::delivery::Delivery;
use super::engine::Engine;
use super::engine_action::EngineAction;
use super::engine_locator::EngineLocator;
use super::item::Item;
use super::node_id::NodeId;
use super::settle::Settle;
use super::stable_key::StableKey;
use super::target::Target;
use super::text_item::TextItem;
use super::window_kind::WindowKind;
use super::window_model::WindowModel;
use crate::{Deadline, ErrorCode, MouseButton};

fn save_button() -> Control {
    Control {
        id: NodeId(7),
        stable: StableKey {
            key: "com.example|AXWindow|AXButton|Save".into(),
            ambiguous: false,
        },
        role: "button".into(),
        name: "Save".into(),
        value: None,
        state: ControlState {
            states: vec![],
            options: None,
            actions: vec!["press".into()],
            visible: true,
        },
        rebound: false,
    }
}

fn app() -> AppId {
    AppId {
        pid: 42,
        bundle_id: Some("com.example".into()),
        name: "Example".into(),
    }
}

fn model() -> AppModel {
    AppModel {
        app: app(),
        version: 3,
        windows: vec![WindowModel {
            id: NodeId(1),
            kind: WindowKind::Window,
            title: "Untitled".into(),
            on_screen: true,
            body: Block {
                id: NodeId(2),
                kind: BlockKind::Toolbar,
                label: None,
                items: vec![
                    Item::Text(TextItem {
                        id: NodeId(6),
                        text: "Ready".into(),
                    }),
                    Item::Control(save_button()),
                ],
            },
        }],
        menubar: None,
        focused: Some(NodeId(7)),
        truncated: None,
    }
}

#[test]
fn app_model_round_trips_through_json() {
    let original = model();
    let json = serde_json::to_string(&original).unwrap();
    let back: AppModel = serde_json::from_str(&json).unwrap();
    assert_eq!(back, original);
}

#[test]
fn empty_optional_fields_stay_out_of_the_json() {
    let json = serde_json::to_value(save_button()).unwrap();
    assert!(json.get("value").is_none());
    assert!(json.get("rebound").is_none());
    assert!(json["state"].get("options").is_none());
    assert!(json["stable"].get("ambiguous").is_none());
}

#[test]
fn every_change_record_round_trips_through_json() {
    let records = vec![
        Change::Added {
            parent: NodeId(2),
            after: Some(NodeId(6)),
            item: Item::Control(save_button()),
        },
        Change::Removed { id: NodeId(6) },
        Change::Text {
            id: NodeId(6),
            old: "Ready".into(),
            new: "Saved".into(),
        },
        Change::Value {
            id: NodeId(7),
            old: None,
            new: Some("x".into()),
        },
        Change::States {
            id: NodeId(7),
            added: vec!["disabled".into()],
            removed: vec![],
        },
        Change::Moved {
            id: NodeId(7),
            parent: NodeId(2),
            after: None,
        },
        Change::Title {
            window: NodeId(1),
            old: "Untitled".into(),
            new: "Doc".into(),
        },
        Change::WindowOpened {
            window: model().windows[0].clone(),
        },
        Change::WindowClosed { id: NodeId(1) },
        Change::Focus {
            from: Some(NodeId(7)),
            to: None,
        },
        Change::MenuOpened {
            menu: Block {
                id: NodeId(9),
                kind: BlockKind::Menu,
                label: Some("File".into()),
                items: vec![],
            },
        },
        Change::MenuClosed { id: NodeId(9) },
    ];
    let answer = ChangesSince::Changes(ChangeSet {
        from: 3,
        to: 4,
        records,
        overflow: false,
    });
    let json = serde_json::to_string(&answer).unwrap();
    let back: ChangesSince = serde_json::from_str(&json).unwrap();
    assert_eq!(back, answer);
    let gone: ChangesSince = serde_json::from_str(r#"{"type":"gone"}"#).unwrap();
    assert_eq!(gone, ChangesSince::Gone);
}

#[test]
fn action_outcome_and_menu_target_round_trip_through_json() {
    let outcome = ActionOutcome {
        target: NodeId(7),
        delivery: Delivery::Verified {
            signal: "window_closed".into(),
        },
        settle: Settle::Quiet { ms: 250 },
        changes: ChangeSet {
            from: 3,
            to: 3,
            records: vec![],
            overflow: false,
        },
        readback: None,
    };
    let json = serde_json::to_string(&outcome).unwrap();
    assert_eq!(
        serde_json::from_str::<ActionOutcome>(&json).unwrap(),
        outcome
    );
    let target = Target::Locate {
        locator: EngineLocator::MenuPath {
            segments: vec!["Format".into(), "Font".into(), "Strikethrough".into()],
        },
    };
    let json = serde_json::to_string(&target).unwrap();
    assert_eq!(serde_json::from_str::<Target>(&json).unwrap(), target);
    let action = EngineAction::Click {
        count: 1,
        button: MouseButton::Left,
    };
    assert!(
        serde_json::to_string(&action)
            .unwrap()
            .contains("\"click\"")
    );
}

struct StubEngine;

impl Engine for StubEngine {}

#[test]
fn an_engine_that_implements_nothing_refuses_every_call_as_not_supported() {
    let deadline = Deadline::after(1_000).unwrap();
    let engine = StubEngine;
    assert_eq!(
        engine.apps(&deadline).unwrap_err().code,
        ErrorCode::PlatformNotSupported
    );
    let refusal = engine.model(&app(), None, &deadline).unwrap_err();
    assert_eq!(refusal.code, ErrorCode::PlatformNotSupported);
    let target = Target::Id { id: NodeId(7) };
    let refusal = engine
        .act(&app(), &target, &EngineAction::Focus, &deadline)
        .unwrap_err();
    assert_eq!(refusal.code, ErrorCode::PlatformNotSupported);
}
