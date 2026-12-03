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
fn each_lazy_level_is_opened_before_the_next_segment_is_matched() {
    let closed = BTreeMap::from([(1, vec![(9, "New")]), (2, vec![(8, "Cancel")])]);
    let opened_titles = BTreeMap::from([
        (1, vec![(9, "New"), (2, "Fixture Actions")]),
        (2, vec![(8, "Cancel"), (3, "Run")]),
    ]);
    let opened = std::cell::RefCell::new(BTreeSet::new());
    let target = walk_segments(
        Stub(1),
        &["File".into(), "Fixture Actions".into(), "Run".into()],
        |Stub(id)| {
            let items = if opened.borrow().contains(id) {
                &opened_titles[id]
            } else {
                &closed[id]
            };
            Ok(level(items))
        },
        |Stub(id)| {
            opened.borrow_mut().insert(*id);
            Ok(true)
        },
        |Stub(id), _| {
            opened.borrow_mut().insert(*id);
            Ok(level(&opened_titles[id]))
        },
    )
    .unwrap();

    assert_eq!(target, Stub(3));
    assert_eq!(opened.into_inner(), BTreeSet::from([1, 2]));
}

#[test]
fn an_unopened_lazy_level_reports_the_next_level_as_missing() {
    let error = walk_segments(
        Stub(1),
        &["File".into(), "Fixture Actions".into()],
        |_| Ok(level(&[])),
        |_| Ok(false),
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
        move |_| Ok(disabled()),
        |_| Ok(false),
        |_, _| Ok(level(&[])),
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
