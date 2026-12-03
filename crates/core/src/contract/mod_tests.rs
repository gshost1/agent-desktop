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
use super::engine_error::EngineError;
use super::engine_locator::EngineLocator;
use super::item::Item;
use super::node_id::NodeId;
use super::pointer_button::PointerButton;
use super::readback::Readback;
use super::refusal_code::RefusalCode;
use super::role_word::RoleWord;
use super::settle::Settle;
use super::stable_key::StableKey;
use super::target::Target;
use super::text_item::TextItem;
use super::wait_condition::WaitCondition;
use super::wait_outcome::WaitOutcome;
use super::window_kind::WindowKind;
use super::window_model::WindowModel;
use crate::{AdapterError, Deadline, ErrorCode};
fn save_button() -> Control {
    Control {
        id: NodeId(7),
        stable: StableKey {
            key: "com.example|AXWindow|AXButton|Save".into(),
            ambiguous: false,
        },
        role: RoleWord::Button,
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
        started_ms: 1_764_547_200_000,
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
                rows_below: Some(12),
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
        Change::Removed {
            id: NodeId(6),
            item: Item::Text(TextItem {
                id: NodeId(6),
                text: "Ready".into(),
            }),
        },
        Change::Replaced {
            id: NodeId(7),
            item: Item::Control(save_button()),
        },
        Change::BlockMeta {
            id: NodeId(2),
            kind: BlockKind::List,
            label: Some("Files".into()),
            rows_below: Some(40),
        },
        Change::WindowMeta {
            id: NodeId(1),
            kind: WindowKind::Sheet,
            on_screen: false,
        },
        Change::Truncated { truncated: None },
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
                rows_below: None,
            },
        },
        Change::MenuClosed { id: NodeId(9) },
    ];
    let answer = ChangesSince::Changes(ChangeSet {
        from: 3,
        to: 4,
        records,
        churn: vec![NodeId(6)],
        overflow: false,
    });
    let json = serde_json::to_string(&answer).unwrap();
    let back: ChangesSince = serde_json::from_str(&json).unwrap();
    assert_eq!(back, answer);
    let gone: ChangesSince = serde_json::from_str(r#"{"type":"gone"}"#).unwrap();
    assert_eq!(gone, ChangesSince::Gone);
}

#[test]
fn carried_outcome_models_stay_out_of_the_contract_wire_format() {
    let changes = ChangeSet {
        from: 3,
        to: 4,
        records: vec![],
        churn: vec![],
        overflow: false,
    };
    let action = ActionOutcome {
        target: NodeId(7),
        delivery: Delivery::Delivered,
        settle: Settle::Quiet { ms: 1 },
        changes: changes.clone(),
        model: Some(model()),
        readback: None,
    };
    assert_eq!(
        serde_json::to_string(&action).unwrap(),
        r#"{"target":7,"delivery":{"type":"delivered"},"settle":{"type":"quiet","ms":1},"changes":{"from":3,"to":4,"records":[]}}"#
    );
    let wait = WaitOutcome {
        met: true,
        version: 4,
        elapsed_ms: 25,
        changes,
        model: Some(model()),
    };
    assert_eq!(
        serde_json::to_string(&wait).unwrap(),
        r#"{"met":true,"version":4,"elapsed_ms":25,"changes":{"from":3,"to":4,"records":[]}}"#
    );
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
            churn: vec![],
            overflow: false,
        },
        model: None,
        readback: Some(Readback::Scroll {
            moved: true,
            at_end: false,
        }),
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
        button: PointerButton::Left,
    };
    let json = serde_json::to_string(&action).unwrap();
    assert_eq!(json, r#"{"type":"click","count":1,"button":"left"}"#);
    assert_eq!(serde_json::from_str::<EngineAction>(&json).unwrap(), action);
}

struct StubEngine;

impl Engine for StubEngine {}

#[test]
fn an_engine_that_implements_nothing_refuses_every_call_as_not_supported() {
    let deadline = Deadline::after(1_000).unwrap();
    let engine = StubEngine;
    assert_eq!(
        engine.apps(&deadline).unwrap_err().code,
        RefusalCode::PlatformNotSupported
    );
    let refusal = engine.model(&app(), None, &deadline).unwrap_err();
    assert_eq!(refusal.code, RefusalCode::PlatformNotSupported);
    let target = Target::Id { id: NodeId(7) };
    let refusal = engine
        .act(&app(), &target, &EngineAction::Focus, &deadline)
        .unwrap_err();
    assert_eq!(refusal.code, RefusalCode::PlatformNotSupported);
}

#[test]
fn an_adapter_refusal_becomes_a_snake_case_engine_error_that_replays() {
    let refusal = EngineError::from(AdapterError::new(
        ErrorCode::StaleRef,
        "the element is gone",
    ));
    let json = serde_json::to_string(&refusal).unwrap();
    assert_eq!(
        json,
        r#"{"code":"stale_ref","message":"the element is gone"}"#
    );
    assert_eq!(serde_json::from_str::<EngineError>(&json).unwrap(), refusal);
    assert!(serde_json::from_str::<EngineError>(r#"{"code":"stale_reff","message":"x"}"#).is_err());
}

#[test]
fn a_wait_can_name_an_untitled_sheet_by_kind() {
    let condition = WaitCondition::Window {
        title: None,
        kind: Some(WindowKind::Sheet),
    };
    let json = serde_json::to_string(&condition).unwrap();
    assert_eq!(
        serde_json::from_str::<WaitCondition>(&json).unwrap(),
        condition
    );
}

#[test]
fn delivery_codes_are_the_closed_refusal_set() {
    let json = r#"{"type":"uncertain","code":"app_unresponsive","message":"no answer"}"#;
    let delivery: Delivery = serde_json::from_str(json).unwrap();
    assert_eq!(
        delivery,
        Delivery::Uncertain {
            code: RefusalCode::AppUnresponsive,
            message: "no answer".into()
        }
    );
    assert!(
        serde_json::from_str::<Delivery>(r#"{"type":"uncertain","code":"oops","message":"x"}"#)
            .is_err()
    );
}

#[test]
fn a_control_role_is_one_of_the_fixed_words() {
    let json = serde_json::to_value(save_button()).unwrap();
    assert_eq!(json["role"], "button");
    let bad = json.to_string().replace("\"button\"", "\"AXButton\"");
    assert!(serde_json::from_str::<Control>(&bad).is_err());
}

#[test]
fn legacy_codes_map_onto_the_shared_core_table() {
    assert_eq!(
        RefusalCode::from(&ErrorCode::ElementNotFound),
        RefusalCode::LocateNotFound
    );
    assert_eq!(
        RefusalCode::from(&ErrorCode::AmbiguousTarget),
        RefusalCode::LocateAmbiguous
    );
    let json = serde_json::to_string(&RefusalCode::LocateNthOutOfRange).unwrap();
    assert_eq!(json, r#""locate_nth_out_of_range""#);
    assert!(serde_json::from_str::<RefusalCode>(r#""element_not_found""#).is_err());
}

#[test]
fn a_block_target_names_a_region_by_its_label() {
    let target = Target::Block {
        label: "Recent files".into(),
    };
    let json = serde_json::to_string(&target).unwrap();
    assert_eq!(json, r#"{"type":"block","label":"Recent files"}"#);
    assert_eq!(serde_json::from_str::<Target>(&json).unwrap(), target);
}

#[test]
fn a_locator_anchor_is_a_ref_or_text_the_engine_resolves() {
    use super::anchor::Anchor;
    let locator = EngineLocator::Match {
        name: Some("Delete".into()),
        role: None,
        text: None,
        within: Some(Anchor::Text {
            text: "Recent files".into(),
        }),
        nth: None,
        after: Some(Anchor::Id { id: NodeId(7) }),
    };
    let json = serde_json::to_string(&locator).unwrap();
    assert_eq!(
        serde_json::from_str::<EngineLocator>(&json).unwrap(),
        locator
    );
    assert!(json.contains(r#""within":{"type":"text","text":"Recent files"}"#));
}

#[test]
fn a_held_block_names_the_control_that_holds_it() {
    let kind = BlockKind::Held { owner: NodeId(7) };
    let json = serde_json::to_string(&kind).unwrap();
    assert_eq!(json, r#"{"held":{"owner":7}}"#);
    assert_eq!(serde_json::from_str::<BlockKind>(&json).unwrap(), kind);
    assert_eq!(
        serde_json::from_str::<BlockKind>(r#""list""#).unwrap(),
        BlockKind::List
    );
}
