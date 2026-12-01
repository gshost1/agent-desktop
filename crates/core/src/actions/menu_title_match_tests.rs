use super::pick_menu_item;
use crate::actions::menu_pick::MenuPick;

#[test]
fn an_exact_title_wins_over_a_case_insensitive_one() {
    assert_eq!(
        pick_menu_item(&["save", "Save"], "Save"),
        MenuPick::Found(1)
    );
}

#[test]
fn case_is_ignored_when_nothing_matches_exactly() {
    assert_eq!(
        pick_menu_item(&["Open", "Export"], "export"),
        MenuPick::Found(1)
    );
}

#[test]
fn a_trailing_ellipsis_is_ignored_on_either_side() {
    assert_eq!(
        pick_menu_item(&["Export…", "Close"], "Export"),
        MenuPick::Found(0)
    );
    assert_eq!(
        pick_menu_item(&["Export", "Close"], "Export..."),
        MenuPick::Found(0)
    );
    assert_eq!(
        pick_menu_item(&["Save As\u{2026}"], "save as"),
        MenuPick::Found(0)
    );
}

#[test]
fn two_matches_in_the_deciding_stage_are_ambiguous() {
    assert_eq!(
        pick_menu_item(&["Recent", "Close", "recent"], "RECENT"),
        MenuPick::Ambiguous(vec![0, 2])
    );
}

#[test]
fn an_earlier_stage_decides_even_when_a_later_stage_would_match_more() {
    assert_eq!(
        pick_menu_item(&["Export", "Export…"], "Export"),
        MenuPick::Found(0)
    );
}

#[test]
fn a_missing_or_empty_segment_matches_nothing() {
    assert_eq!(pick_menu_item(&["Open"], "Print"), MenuPick::Missing);
    assert_eq!(pick_menu_item(&["", "Open"], ""), MenuPick::Missing);
}
