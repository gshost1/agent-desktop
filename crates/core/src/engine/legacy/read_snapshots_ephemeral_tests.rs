use super::ephemeral_read;

#[test]
fn unread_rows_make_a_read_ephemeral_even_without_a_scan() {
    assert!(ephemeral_read(true, false, false));
}

#[test]
fn only_a_requested_incomplete_scan_makes_a_read_ephemeral() {
    assert!(ephemeral_read(false, true, true));
    assert!(!ephemeral_read(false, true, false));
    assert!(!ephemeral_read(false, false, true));
}
