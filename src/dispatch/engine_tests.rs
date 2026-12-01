use std::ffi::OsString;

use super::pointer_allowed;

#[test]
fn the_flag_or_deskref_pointer_1_allows_the_pointer() {
    assert!(!pointer_allowed(false, None).unwrap());
    assert!(pointer_allowed(true, None).unwrap());
    assert!(pointer_allowed(false, Some(OsString::from("1"))).unwrap());
    assert!(!pointer_allowed(false, Some(OsString::from("0"))).unwrap());
    assert!(!pointer_allowed(false, Some(OsString::new())).unwrap());
    assert!(pointer_allowed(true, Some(OsString::from("0"))).unwrap());
}

#[test]
fn any_other_deskref_pointer_value_is_a_usage_error() {
    for value in ["yes", "true", " 1", "2"] {
        let error = pointer_allowed(false, Some(OsString::from(value))).unwrap_err();
        assert_eq!(error.exit_code(), 2, "{value}");
        assert!(error.message.contains("DESKREF_POINTER"), "{value}");
    }
}
