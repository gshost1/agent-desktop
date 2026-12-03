use super::DeltaCap;

#[test]
fn all_twelve_lines_fit_and_the_thirteenth_does_not() {
    let mut cap = DeltaCap::default();
    for _ in 0..12 {
        assert!(cap.accept("+ item", [0, 1, 0, 0, 0]));
    }
    assert_eq!(cap.summary(), None);
    assert!(!cap.accept("+ extra", [0, 1, 0, 0, 0]));
    assert_eq!(
        cap.summary().as_deref(),
        Some("… 1 more change (1 added): deskref snap")
    );
}

#[test]
fn counts_characters_not_bytes_and_lists_nonzero_categories_in_order() {
    let mut cap = DeltaCap::default();
    assert!(cap.accept(&"é".repeat(800), [1, 0, 0, 0, 0]));
    assert!(!cap.accept("a", [0, 0, 0, 0, 1]));
    assert!(!cap.accept("b", [1, 0, 0, 2, 0]));
    assert!(!cap.accept("c", [0, 3, 0, 0, 0]));
    assert_eq!(
        cap.summary().as_deref(),
        Some("… 7 more changes (1 text, 3 added, 2 changed, 1 moved): deskref snap")
    );
}

#[test]
fn multi_line_records_count_every_line_and_character() {
    let mut cap = DeltaCap::default();
    let block = format!("+ group:\n  {}", "x".repeat(789));
    assert!(cap.accept(&block, [0, 1, 0, 0, 0]));
    assert!(!cap.accept("+ extra", [0, 1, 0, 0, 0]));
    assert_eq!(
        cap.summary().as_deref(),
        Some("… 1 more change (1 added): deskref snap")
    );

    let mut cap = DeltaCap::default();
    let six_lines = "+ group:\n  a\n  b\n  c\n  d\n  e";
    assert!(cap.accept(six_lines, [0, 1, 0, 0, 0]));
    assert!(cap.accept(six_lines, [0, 1, 0, 0, 0]));
    assert!(!cap.accept("+ extra", [0, 1, 0, 0, 0]));
}
