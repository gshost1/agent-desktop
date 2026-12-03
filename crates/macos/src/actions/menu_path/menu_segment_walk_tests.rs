use super::{SegmentLevel, walk_segments};
use crate::actions::menu_path::menu_open_outcome::OpenOutcome;
use agent_desktop_core::{AdapterError, DeliverySemantics, ErrorCode};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Stub(u32);

fn level(items: &[(u32, &str)]) -> SegmentLevel<Stub> {
    SegmentLevel {
        items: items.iter().map(|(id, _)| Stub(*id)).collect(),
        titles: items.iter().map(|(_, title)| (*title).to_owned()).collect(),
        enabled: items.iter().map(|_| true).collect(),
    }
}

fn opened_without_press() -> OpenOutcome {
    OpenOutcome {
        readable: true,
        input_sent: false,
    }
}

fn opened_by_press() -> OpenOutcome {
    OpenOutcome {
        readable: true,
        input_sent: true,
    }
}

fn unreadable_without_press() -> OpenOutcome {
    OpenOutcome {
        readable: false,
        input_sent: false,
    }
}

fn not_delivered_read_error() -> AdapterError {
    AdapterError::internal("menu read failed").with_disposition(DeliverySemantics::not_delivered())
}

fn assert_uncertain(error: &AdapterError) {
    assert_eq!(error.disposition, DeliverySemantics::uncertain());
}

#[test]
fn each_level_is_opened_and_hydrated_before_the_next_segment_is_matched() {
    let closed = BTreeMap::from([(1, vec![(9, "New")]), (2, vec![(8, "Cancel")])]);
    let opened_titles = BTreeMap::from([
        (1, vec![(9, "New"), (2, "Fixture Actions")]),
        (2, vec![(8, "Cancel"), (3, "Run")]),
    ]);
    let opened = std::cell::RefCell::new(BTreeSet::new());
    let walked = walk_segments(
        Stub(1),
        &["File".into(), "Fixture Actions".into(), "Run".into()],
        |Stub(id), _| {
            assert!(closed.contains_key(id));
            opened.borrow_mut().insert(*id);
            Ok(opened_by_press())
        },
        |Stub(id), _| {
            assert!(opened.borrow().contains(id));
            Ok(level(&opened_titles[id]))
        },
    )
    .unwrap();

    assert_eq!(walked.target, Stub(3));
    assert!(walked.input_sent);
    assert_eq!(opened.into_inner(), BTreeSet::from([1, 2]));
}

#[test]
fn an_opened_duplicate_is_refused_even_when_the_closed_menu_had_one_match() {
    let closed = [(2, "Export")];
    let opened = vec![(2, "Export"), (3, "Export")];
    assert_eq!(closed.len(), 1);
    let error = walk_segments(
        Stub(1),
        &["File".into(), "Export".into()],
        |_, _| Ok(opened_without_press()),
        |_, _| Ok(level(&opened)),
    )
    .unwrap_err();

    assert_eq!(error.code, ErrorCode::AmbiguousTarget);
    assert_eq!(
        error
            .details
            .as_ref()
            .map(|details| details["kind"].as_str()),
        Some(Some("menu_path_ambiguous"))
    );
    assert_eq!(error.disposition, DeliverySemantics::not_delivered());
}

#[test]
fn an_opened_disabled_item_is_refused_even_when_the_closed_menu_had_it_enabled() {
    let closed = SegmentLevel {
        items: vec![Stub(2)],
        titles: vec!["Export".into()],
        enabled: vec![true],
    };
    let opened = SegmentLevel {
        items: closed.items.clone(),
        titles: closed.titles.clone(),
        enabled: vec![false],
    };
    assert!(closed.enabled[0]);
    let error = walk_segments(
        Stub(1),
        &["File".into(), "Export".into()],
        |_, _| Ok(opened_without_press()),
        |_, _| {
            Ok(SegmentLevel {
                items: opened.items.clone(),
                titles: opened.titles.clone(),
                enabled: opened.enabled.clone(),
            })
        },
    )
    .unwrap_err();

    assert_eq!(error.code, ErrorCode::ActionFailed);
    assert_eq!(
        error
            .details
            .as_ref()
            .map(|details| details["kind"].as_str()),
        Some(Some("target_disabled"))
    );
    assert_eq!(error.disposition, DeliverySemantics::not_delivered());
}

#[test]
fn an_unopened_lazy_level_reports_the_next_level_as_missing() {
    let error = walk_segments(
        Stub(1),
        &["File".into(), "Fixture Actions".into()],
        |_, _| Ok(unreadable_without_press()),
        |_, _| Ok(level(&[])),
    )
    .unwrap_err();

    assert_eq!(error.code, ErrorCode::ElementNotFound);
    assert_eq!(error.disposition, DeliverySemantics::not_delivered());
}

#[test]
fn a_disabled_nested_segment_is_refused_before_delivery() {
    let disabled = || SegmentLevel {
        items: vec![Stub(2)],
        titles: vec!["Fixture Actions".into()],
        enabled: vec![false],
    };
    let error = walk_segments(
        Stub(1),
        &["File".into(), "Fixture Actions".into()],
        |_, _| Ok(opened_without_press()),
        |_, _| Ok(disabled()),
    )
    .unwrap_err();

    assert_eq!(error.code, ErrorCode::ActionFailed);
    assert_eq!(
        error
            .details
            .as_ref()
            .map(|details| details["kind"].as_str()),
        Some(Some("target_disabled"))
    );
    assert_eq!(error.disposition, DeliverySemantics::not_delivered());
}

#[test]
fn a_missing_segment_after_a_menu_bar_press_is_delivery_uncertain() {
    let error = walk_segments(
        Stub(1),
        &["File".into(), "Fixture Actions".into()],
        |_, _| Ok(opened_by_press()),
        |_, _| Ok(level(&[(2, "New")])),
    )
    .unwrap_err();

    assert_eq!(error.code, ErrorCode::ElementNotFound);
    assert_uncertain(&error);
}

#[test]
fn a_duplicated_segment_after_a_menu_bar_press_is_delivery_uncertain() {
    let error = walk_segments(
        Stub(1),
        &["File".into(), "Export".into()],
        |_, _| Ok(opened_by_press()),
        |_, _| Ok(level(&[(2, "Export"), (3, "Export")])),
    )
    .unwrap_err();

    assert_eq!(error.code, ErrorCode::AmbiguousTarget);
    assert_uncertain(&error);
}

#[test]
fn a_disabled_segment_after_a_menu_bar_press_is_delivery_uncertain() {
    let disabled = SegmentLevel {
        items: vec![Stub(2)],
        titles: vec!["Export".into()],
        enabled: vec![false],
    };
    let error = walk_segments(
        Stub(1),
        &["File".into(), "Export".into()],
        |_, _| Ok(opened_by_press()),
        |_, _| {
            Ok(SegmentLevel {
                items: disabled.items.clone(),
                titles: disabled.titles.clone(),
                enabled: disabled.enabled.clone(),
            })
        },
    )
    .unwrap_err();

    assert_eq!(error.code, ErrorCode::ActionFailed);
    assert_uncertain(&error);
}

#[test]
fn a_missing_segment_after_a_nested_submenu_press_is_delivery_uncertain() {
    let error = walk_segments(
        Stub(1),
        &["File".into(), "Fixture Actions".into(), "Run".into()],
        |_, parent_index| {
            Ok(OpenOutcome {
                readable: true,
                input_sent: parent_index == 1,
            })
        },
        |Stub(id), _| {
            if *id == 1 {
                Ok(level(&[(2, "Fixture Actions")]))
            } else {
                Ok(level(&[(3, "Cancel")]))
            }
        },
    )
    .unwrap_err();

    assert_eq!(error.code, ErrorCode::ElementNotFound);
    assert_uncertain(&error);
}

#[test]
fn an_open_failure_after_an_earlier_press_is_delivery_uncertain() {
    let error = walk_segments(
        Stub(1),
        &["File".into(), "Fixture Actions".into(), "Run".into()],
        |_, parent_index| {
            if parent_index == 0 {
                Ok(opened_by_press())
            } else {
                Err(not_delivered_read_error())
            }
        },
        |Stub(id), _| {
            assert_eq!(*id, 1);
            Ok(level(&[(2, "Fixture Actions")]))
        },
    )
    .unwrap_err();

    assert_uncertain(&error);
}

#[test]
fn a_hydration_failure_after_a_press_is_delivery_uncertain() {
    let error = walk_segments(
        Stub(1),
        &["File".into(), "Fixture Actions".into()],
        |_, _| Ok(opened_by_press()),
        |_, _| Err(not_delivered_read_error()),
    )
    .unwrap_err();

    assert_uncertain(&error);
}
