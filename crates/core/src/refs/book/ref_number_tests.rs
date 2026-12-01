use super::RefNumber;

#[test]
fn parses_only_the_printed_form() {
    assert_eq!(RefNumber::parse("e12"), Some(RefNumber(12)));
    assert_eq!(RefNumber::parse("e1"), Some(RefNumber(1)));
    for bad in ["", "e", "e0", "e012", "12", "E12", "e1x", "@s1:e1", " e1"] {
        assert_eq!(RefNumber::parse(bad), None, "{bad:?}");
    }
}

#[test]
fn prints_as_e_and_the_number() {
    assert_eq!(RefNumber(40).to_string(), "e40");
}
