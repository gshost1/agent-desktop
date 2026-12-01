use super::{role_word, role_word_text};
use crate::RoleWord;

#[test]
fn platform_roles_map_to_the_format_role_words() {
    assert_eq!(role_word("textfield"), RoleWord::Textbox);
    assert_eq!(role_word("radiobutton"), RoleWord::Radio);
    assert_eq!(role_word("combobox"), RoleWord::Select);
    assert_eq!(role_word("incrementor"), RoleWord::Stepper);
    assert_eq!(role_word("treeitem"), RoleWord::Row);
    assert_eq!(role_word("menubutton"), RoleWord::Button);
    assert_eq!(role_word("colorwell"), RoleWord::Item);
}

#[test]
fn the_printed_word_matches_the_serialized_word() {
    for word in [
        RoleWord::Textbox,
        RoleWord::Menuitem,
        RoleWord::Item,
        RoleWord::Disclosure,
    ] {
        let serialized = serde_json::to_value(word).unwrap_or_default();
        assert_eq!(serialized.as_str(), Some(role_word_text(word)));
    }
}
