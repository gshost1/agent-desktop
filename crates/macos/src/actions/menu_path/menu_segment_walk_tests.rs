use super::{SegmentLevel, walk_segments};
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

#[test]
fn each_level_is_opened_and_hydrated_before_the_next_segment_is_matched() {
    let closed = BTreeMap::from([(1, vec![(9, "New")]), (2, vec![(8, "Cancel")])]);
    let opened_titles = BTreeMap::from([
        (1, vec![(9, "New"), (2, "Fixture Actions")]),
        (2, vec![(8, "Cancel"), (3, "Run")]),
    ]);
    let opened = std::cell::RefCell::new(BTreeSet::new());
    let target = walk_segments(
        Stub(1),
        &["File".into(), "Fixture Actions".into(), "Run".into()],
        |Stub(id), _| {
            assert!(closed.contains_key(id));
            opened.borrow_mut().insert(*id);
            Ok(true)
        },
        |Stub(id), _| {
            assert!(opened.borrow().contains(id));
            Ok(level(&opened_titles[id]))
        },
    )
    .unwrap();

    assert_eq!(target, Stub(3));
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
        |_, _| Ok(true),
        |_, _| Ok(level(&opened)),
    )
    .unwrap_err();

    assert_eq!(error.code, agent_desktop_core::ErrorCode::AmbiguousTarget);
    assert_eq!(
        error
            .details
            .as_ref()
            .map(|details| details["kind"].as_str()),
        Some(Some("menu_path_ambiguous"))
    );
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
        |_, _| Ok(true),
        |_, _| {
            Ok(SegmentLevel {
                items: opened.items.clone(),
                titles: opened.titles.clone(),
                enabled: opened.enabled.clone(),
            })
        },
    )
    .unwrap_err();

    assert_eq!(error.code, agent_desktop_core::ErrorCode::ActionFailed);
    assert_eq!(
        error
            .details
            .as_ref()
            .map(|details| details["kind"].as_str()),
        Some(Some("target_disabled"))
    );
    assert_eq!(
        error.disposition,
        agent_desktop_core::DeliverySemantics::NotDelivered
    );
}

#[test]
fn an_unopened_lazy_level_reports_the_next_level_as_missing() {
    let error = walk_segments(
        Stub(1),
        &["File".into(), "Fixture Actions".into()],
        |_, _| Ok(false),
        |_, _| Ok(level(&[])),
    )
    .unwrap_err();

    assert_eq!(error.code, agent_desktop_core::ErrorCode::ElementNotFound);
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
        |_, _| Ok(true),
        |_, _| Ok(disabled()),
    )
    .unwrap_err();

    assert_eq!(error.code, agent_desktop_core::ErrorCode::ActionFailed);
    assert_eq!(
        error
            .details
            .as_ref()
            .map(|details| details["kind"].as_str()),
        Some(Some("target_disabled"))
    );
    assert_eq!(
        error.disposition,
        agent_desktop_core::DeliverySemantics::NotDelivered
    );
}
