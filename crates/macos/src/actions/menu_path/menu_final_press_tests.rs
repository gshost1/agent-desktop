use super::press_final_item;
use crate::actions::chain::chain_delivery::DeliveryOutcome;
use crate::actions::menu_path::menu_open_outcome::OpenOutcome;
use crate::actions::menu_path::menu_segment_walk::{SegmentLevel, walk_path};
use crate::actions::menu_path::menu_segment_walk_outcome::SegmentWalkOutcome;
use agent_desktop_core::{AdapterError, Deadline, DeliverySemantics, ErrorCode};

fn path(titles: &[&str]) -> Vec<String> {
    titles.iter().map(|title| (*title).to_owned()).collect()
}

fn level(items: &[(u32, &str)]) -> SegmentLevel<u32> {
    SegmentLevel {
        items: items.iter().map(|(id, _)| *id).collect(),
        titles: items.iter().map(|(_, title)| (*title).to_owned()).collect(),
        enabled: items.iter().map(|_| true).collect(),
    }
}

fn opened(input_sent: bool) -> OpenOutcome {
    OpenOutcome {
        readable: true,
        input_sent,
    }
}

fn resolved_after_menu_bar_press() -> SegmentWalkOutcome<u32> {
    let walked = walk_path(
        level(&[(1, "File")]),
        &path(&["File", "Export"]),
        |item, parent_index| {
            assert_eq!(*item, 1);
            assert_eq!(parent_index, 0);
            Ok(opened(true))
        },
        |item, segment| {
            assert_eq!(*item, 1);
            assert_eq!(segment, "Export");
            Ok(level(&[(2, "Export")]))
        },
    )
    .unwrap();
    assert_eq!(walked.target, 2);
    assert!(walked.input_sent);
    walked
}

fn resolved_after_nested_press() -> SegmentWalkOutcome<u32> {
    let walked = walk_path(
        level(&[(1, "File")]),
        &path(&["File", "Fixture Actions", "Run"]),
        |item, parent_index| {
            assert!(matches!((*item, parent_index), (1, 0) | (2, 1)));
            Ok(opened(*item == 2))
        },
        |item, segment| match (*item, segment) {
            (1, "Fixture Actions") => Ok(level(&[(2, "Fixture Actions")])),
            (2, "Run") => Ok(level(&[(3, "Run")])),
            _ => panic!("unexpected menu level"),
        },
    )
    .unwrap();
    assert_eq!(walked.target, 3);
    assert!(walked.input_sent);
    walked
}

fn unsupported_final_press(walked: &SegmentWalkOutcome<u32>, segment: &str) -> AdapterError {
    press_final_item(
        &walked.target,
        segment,
        walked.input_sent,
        Deadline::standard().unwrap(),
        |_, _| Ok(DeliveryOutcome::NotDelivered),
    )
    .unwrap_err()
}

#[test]
fn an_unsupported_final_press_after_a_menu_bar_opener_is_uncertain() {
    let walked = resolved_after_menu_bar_press();

    let error = unsupported_final_press(&walked, "Export");

    assert_eq!(error.code, ErrorCode::ActionNotSupported);
    assert_eq!(error.disposition, DeliverySemantics::uncertain());
}

#[test]
fn an_unsupported_final_press_after_a_nested_opener_is_uncertain() {
    let walked = resolved_after_nested_press();

    let error = unsupported_final_press(&walked, "Run");

    assert_eq!(error.code, ErrorCode::ActionNotSupported);
    assert_eq!(error.disposition, DeliverySemantics::uncertain());
}

#[test]
fn a_final_press_ax_error_after_a_menu_bar_opener_is_uncertain() {
    let walked = resolved_after_menu_bar_press();
    let ax_error = AdapterError::new(
        ErrorCode::StaleRef,
        "AXPress returned kAXErrorInvalidUIElement",
    )
    .with_disposition(DeliverySemantics::not_delivered());

    let error = press_final_item(
        &walked.target,
        "Export",
        walked.input_sent,
        Deadline::standard().unwrap(),
        |_, _| Err(ax_error),
    )
    .unwrap_err();

    assert_eq!(error.code, ErrorCode::StaleRef);
    assert_eq!(error.disposition, DeliverySemantics::uncertain());
}

#[test]
fn an_unsupported_final_press_without_an_opener_press_remains_not_delivered() {
    let walked = walk_path(
        level(&[(1, "File")]),
        &path(&["File", "Export"]),
        |_, _| Ok(opened(false)),
        |_, _| Ok(level(&[(2, "Export")])),
    )
    .unwrap();
    assert!(!walked.input_sent);

    let error = unsupported_final_press(&walked, "Export");

    assert_eq!(error.code, ErrorCode::ActionNotSupported);
    assert_eq!(error.disposition, DeliverySemantics::not_delivered());
}

#[test]
fn a_missing_menu_bar_segment_before_any_press_is_not_delivered() {
    let error = walk_path(
        level(&[(1, "File")]),
        &path(&["Help", "Export"]),
        |_, _| panic!("a missing menu-bar item opens no menu"),
        |_, _| panic!("a missing menu-bar item reads no menu"),
    )
    .unwrap_err();

    assert_eq!(error.code, ErrorCode::ElementNotFound);
    assert_eq!(error.disposition, DeliverySemantics::not_delivered());
}
