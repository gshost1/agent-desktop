use super::matching;

fn options(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).to_owned()).collect()
}

#[test]
fn an_exact_option_wins_over_a_longer_suffixed_one() {
    assert_eq!(matching(&options(&["Pro", "Pro Max"]), "Pro"), ["Pro"]);
}

#[test]
fn slash_separated_choice_parts_share_the_exact_tier() {
    assert_eq!(matching(&options(&["S", "M", "M/L"]), "M"), ["M", "M/L"]);
}

#[test]
fn a_unique_word_prefix_or_substring_matches_after_exact_misses() {
    assert_eq!(
        matching(&options(&["Extra large", "Small"]), "large"),
        ["Extra large"]
    );
    assert_eq!(matching(&options(&["Medium", "Small"]), "Med"), ["Medium"]);
    assert_eq!(
        matching(&options(&["Extra-large", "Small"]), "large"),
        ["Extra-large"]
    );
}

#[test]
fn several_matches_in_the_winning_tier_are_all_returned() {
    assert_eq!(
        matching(&options(&["Saturday 9:00", "Saturday 11:00"]), "Sat"),
        ["Saturday 9:00", "Saturday 11:00"]
    );
    assert!(matching(&options(&["S", "M"]), "XL").is_empty());
}
