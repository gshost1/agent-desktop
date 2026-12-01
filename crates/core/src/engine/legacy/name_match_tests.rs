use super::*;

#[test]
fn normalization_collapses_spaces_and_removes_trailing_label_marks() {
    assert_eq!(normalize("  Price  ($) :"), "price ($)");
    assert_eq!(normalize("Email *"), "email");
}

#[test]
fn ranking_uses_whole_words_and_prefers_exact_names_and_descriptions() {
    assert_eq!(rank("Price", None, "price"), Some(0));
    assert_eq!(rank("▲", Some("Price"), "price"), Some(1));
    assert_eq!(rank("Price ($)", None, "price"), Some(2));
    assert_eq!(rank("Unit price", None, "price"), Some(3));
    assert_eq!(rank("▲", Some("Unit price in dollars"), "price"), Some(4));
    assert_eq!(rank("Priceless", None, "price"), None);
    assert_eq!(rank("Surprice", None, "price"), None);
}

#[test]
fn scope_text_prefers_the_whole_label_then_a_word_then_a_substring() {
    assert_eq!(scope_rank("Row 1", Some("Row 10"), "row 1"), Some(1));
    assert_eq!(scope_rank("Edit Row 1 (low)", None, "row 1"), Some(2));
    assert_eq!(scope_rank("Row 10", None, "row 1"), Some(3));
}
