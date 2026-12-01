use super::{TextRangeQuery, locate_text_range};
use crate::actions::text_range_pick::TextRangePick;

fn query(text: &str) -> TextRangeQuery<'_> {
    TextRangeQuery {
        text,
        before: None,
        after: None,
    }
}

#[test]
fn a_single_occurrence_is_found_in_utf16_units() {
    assert_eq!(
        locate_text_range("Hello world", query("world")),
        TextRangePick::Found {
            start: 6,
            length: 5
        }
    );
}

#[test]
fn offsets_count_utf16_code_units_not_bytes_or_chars() {
    assert_eq!(
        locate_text_range("é😀 total", query("total")),
        TextRangePick::Found {
            start: 4,
            length: 5
        }
    );
}

#[test]
fn repeated_text_without_context_is_ambiguous() {
    assert_eq!(
        locate_text_range("ok, ok", query("ok")),
        TextRangePick::Ambiguous(2)
    );
}

#[test]
fn overlapping_occurrences_count() {
    assert_eq!(
        locate_text_range("aaa", query("aa")),
        TextRangePick::Ambiguous(2)
    );
}

#[test]
fn before_and_after_pick_one_occurrence_ignoring_whitespace_at_the_seam() {
    let text = "Total: 10\nTax: 10\n";
    let picked = locate_text_range(
        text,
        TextRangeQuery {
            text: "10",
            before: Some("Tax:"),
            after: None,
        },
    );
    assert_eq!(
        picked,
        TextRangePick::Found {
            start: 15,
            length: 2
        }
    );
    let by_after = locate_text_range(
        "a cat, a cat sat",
        TextRangeQuery {
            text: "cat",
            before: None,
            after: Some("sat"),
        },
    );
    assert_eq!(
        by_after,
        TextRangePick::Found {
            start: 9,
            length: 3
        }
    );
}

#[test]
fn missing_text_or_unmet_context_is_missing() {
    assert_eq!(locate_text_range("abc", query("z")), TextRangePick::Missing);
    assert_eq!(locate_text_range("abc", query("")), TextRangePick::Missing);
    let unmet = locate_text_range(
        "abc",
        TextRangeQuery {
            text: "b",
            before: Some("x"),
            after: None,
        },
    );
    assert_eq!(unmet, TextRangePick::Missing);
}
