use super::LegacyEngine;
use crate::adapter::minimal_accessibility_node;
use crate::engine::legacy::fake_adapter::FakeAdapter;
use crate::engine::legacy::legacy_home::LegacyHome;
use crate::wait::deadline::VirtualClock;
use crate::{
    ActionResult, AppId, Deadline, Engine, EngineAction, Readback, RefusalCode, ScrollTo, Target,
};

fn fixture_with(role: &str, label: &str) -> (LegacyEngine<FakeAdapter>, AppId, Deadline) {
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::standard().unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    let mut window = minimal_accessibility_node("window", "Fixture");
    let mut area = minimal_accessibility_node(role, label);
    area.identity.retained_object = Some("axtok1:area".into());
    area.presentation.available_actions = vec![crate::actions::capability::SCROLL.into()];
    area.children = vec![minimal_accessibility_node("statictext", "First row")];
    window.children = vec![area];
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("w-1".into(), window);
    (engine, app, deadline)
}

fn scroll_down(
    engine: &LegacyEngine<FakeAdapter>,
    app: &AppId,
    label: &str,
    deadline: &Deadline,
) -> Result<crate::ActionOutcome, crate::EngineError> {
    engine.act(
        app,
        &Target::Block {
            label: label.into(),
        },
        &EngineAction::Scroll {
            to: ScrollTo::Down { amount: 1 },
        },
        deadline,
    )
}

fn next_scroll_reports(
    engine: &LegacyEngine<FakeAdapter>,
    moved: Option<bool>,
    at_end: Option<bool>,
) {
    *engine.adapter.next_action.lock().unwrap() = Some(Ok(ActionResult::delivered_unverified(
        "scroll",
    )
    .with_scroll_position(moved, at_end)));
}

#[test]
fn a_labelled_table_or_outline_is_a_scroll_target() {
    for role in ["table", "outline"] {
        let _home = LegacyHome::new();
        let _clock = VirtualClock::freeze();
        let (engine, app, deadline) = fixture_with(role, "Files");
        let outcome = scroll_down(&engine, &app, "Files", &deadline);
        assert!(outcome.is_ok(), "{role}: {outcome:?}");
    }
}

#[test]
fn a_block_that_is_not_scrollable_is_still_refused_by_label() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app, deadline) = fixture_with("toolbar", "Files");
    let error = scroll_down(&engine, &app, "Files", &deadline).unwrap_err();
    assert_eq!(error.code, RefusalCode::LocateNotFound);
}

#[test]
fn a_scroll_reads_back_whether_the_area_moved_and_reached_its_end() {
    let cases = [
        ((Some(true), Some(false)), Some((true, false))),
        ((Some(true), Some(true)), Some((true, true))),
        ((Some(false), None), Some((false, true))),
        ((None, Some(true)), Some((false, true))),
        ((None, None), None),
        ((None, Some(false)), None),
    ];
    for ((moved, at_end), expected) in cases {
        let _home = LegacyHome::new();
        let _clock = VirtualClock::freeze();
        let (engine, app, deadline) = fixture_with("table", "Files");
        next_scroll_reports(&engine, moved, at_end);
        let outcome = scroll_down(&engine, &app, "Files", &deadline).unwrap();
        let readback = match outcome.readback {
            Some(Readback::Scroll { moved, at_end }) => Some((moved, at_end)),
            None => None,
            other => panic!("unexpected readback {other:?}"),
        };
        assert_eq!(readback, expected, "position {moved:?}/{at_end:?}");
    }
}

#[test]
fn a_page_scroll_refused_at_the_end_reads_back_the_end_instead_of_failing() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app, deadline) = fixture_with("table", "Files");
    *engine.adapter.next_action.lock().unwrap() = Some(Err(crate::AdapterError::new(
        crate::ErrorCode::ActionNotSupported,
        "page down is not available",
    )
    .with_details(serde_json::json!({ "kind": crate::SCROLL_ACTION_UNAVAILABLE_KIND }))
    .unsent()));
    let outcome = scroll_down(&engine, &app, "Files", &deadline).unwrap();
    assert!(matches!(
        outcome.delivery,
        crate::Delivery::NotDelivered { .. }
    ));
    assert_eq!(
        outcome.readback,
        Some(Readback::Scroll {
            moved: false,
            at_end: true
        })
    );
}

#[test]
fn any_other_unsent_scroll_refusal_still_fails() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app, deadline) = fixture_with("table", "Files");
    *engine.adapter.next_action.lock().unwrap() = Some(Err(crate::AdapterError::new(
        crate::ErrorCode::ActionNotSupported,
        "inert",
    )
    .with_details(serde_json::json!({ "kind": "scroll_advertised_but_inert" }))
    .unsent()));
    assert!(scroll_down(&engine, &app, "Files", &deadline).is_err());
}
