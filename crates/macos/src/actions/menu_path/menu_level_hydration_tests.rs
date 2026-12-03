use super::{ITEM_HYDRATE_CAP, ITEM_POLL, hydrate_missing_segment, hydration_budget};
use crate::actions::menu_path::menu_open_outcome::OpenOutcome;
use crate::actions::menu_path::menu_segment_walk::{SegmentLevel, walk_segments};
use agent_desktop_core::{Deadline, DeliverySemantics, ErrorCode};
use std::cell::Cell;
use std::time::Duration;

#[derive(Clone, Debug, PartialEq, Eq)]
struct Item(u32);

fn level(titles: &[&str]) -> SegmentLevel<Item> {
    SegmentLevel {
        items: titles
            .iter()
            .enumerate()
            .map(|(index, _)| Item(index as u32 + 1))
            .collect(),
        titles: titles.iter().map(|title| (*title).to_owned()).collect(),
        enabled: titles.iter().map(|_| true).collect(),
    }
}

#[test]
fn the_lazy_item_window_is_capped_and_shared_with_the_command() {
    let deadline = Deadline::after(15_000).unwrap();
    assert_eq!(hydration_budget(deadline), ITEM_HYDRATE_CAP);
    let short = Deadline::after(2_000).unwrap();
    assert!(hydration_budget(short) <= Duration::from_millis(500));
}

#[test]
fn a_missing_segment_in_a_stable_open_menu_is_refused_well_before_the_deadline() {
    let virtual_now = Cell::new(Duration::ZERO);
    let reads = Cell::new(0);
    let deadline = Deadline::after(15_000).unwrap();
    let error = walk_segments(
        Item(1),
        &["File".into(), "No Such Item".into()],
        |_, _| {
            Ok(OpenOutcome {
                readable: true,
                input_sent: true,
            })
        },
        |_, segment| {
            hydrate_missing_segment(
                segment,
                deadline,
                || {
                    reads.set(reads.get() + 1);
                    Ok(level(&["New", "Open"]))
                },
                || virtual_now.get(),
                |pause| virtual_now.set(virtual_now.get() + pause),
            )
        },
    )
    .unwrap_err();

    assert_eq!(error.code, ErrorCode::ElementNotFound);
    assert_eq!(
        error
            .details
            .as_ref()
            .map(|details| details["kind"].as_str()),
        Some(Some("menu_path_not_found"))
    );
    assert_eq!(error.disposition, DeliverySemantics::uncertain());
    assert_eq!(reads.get(), 2);
    assert!(virtual_now.get() <= ITEM_POLL);
    assert!(virtual_now.get() < Duration::from_millis(15_000));
}

#[test]
fn a_changing_lazy_menu_is_polled_until_it_stabilizes_or_the_window_ends() {
    let virtual_now = Cell::new(Duration::ZERO);
    let reads = Cell::new(0);
    let deadline = Deadline::after(15_000).unwrap();
    let level = hydrate_missing_segment(
        "Missing",
        deadline,
        || {
            let read = reads.get();
            reads.set(read + 1);
            Ok(match read {
                0 => self::level(&[]),
                1 => self::level(&["New"]),
                _ => self::level(&["New", "Open"]),
            })
        },
        || virtual_now.get(),
        |pause| virtual_now.set(virtual_now.get() + pause),
    )
    .unwrap();

    assert_eq!(level.titles, ["New", "Open"]);
    assert_eq!(reads.get(), 4);
    assert_eq!(virtual_now.get(), ITEM_POLL * 3);
}

#[test]
fn a_never_stable_menu_without_the_segment_stops_at_the_hydration_window() {
    let virtual_now = Cell::new(Duration::ZERO);
    let reads = Cell::new(0);
    let deadline = Deadline::after(15_000).unwrap();
    let error = walk_segments(
        Item(1),
        &["File".into(), "No Such Item".into()],
        |_, _| {
            Ok(OpenOutcome {
                readable: true,
                input_sent: true,
            })
        },
        |_, segment| {
            hydrate_missing_segment(
                segment,
                deadline,
                || {
                    let read = reads.get();
                    reads.set(read + 1);
                    if read % 2 == 0 {
                        Ok(level(&["New", "Open"]))
                    } else {
                        Ok(level(&["New", "Save"]))
                    }
                },
                || virtual_now.get(),
                |pause| virtual_now.set(virtual_now.get() + pause),
            )
        },
    )
    .unwrap_err();

    assert_eq!(error.code, ErrorCode::ElementNotFound);
    assert_eq!(
        error
            .details
            .as_ref()
            .map(|details| details["kind"].as_str()),
        Some(Some("menu_path_not_found"))
    );
    assert_eq!(error.disposition, DeliverySemantics::uncertain());
    assert_eq!(virtual_now.get(), ITEM_HYDRATE_CAP);
    assert_eq!(
        reads.get(),
        (ITEM_HYDRATE_CAP.as_millis() / ITEM_POLL.as_millis() + 1) as usize
    );
    assert!(virtual_now.get() < Duration::from_millis(15_000));
}
