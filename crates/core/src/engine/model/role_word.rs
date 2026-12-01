use crate::{Role, RoleWord};

/// The contract role word for a canonical platform role; no platform role name crosses the seam.
pub(crate) fn role_word(role: &str) -> RoleWord {
    match Role::from_token(role) {
        Role::Button | Role::MenuButton => RoleWord::Button,
        Role::Link => RoleWord::Link,
        Role::TextField | Role::DateField | Role::TimeField => RoleWord::Textbox,
        Role::Checkbox => RoleWord::Checkbox,
        Role::Switch => RoleWord::Switch,
        Role::RadioButton => RoleWord::Radio,
        Role::ComboBox => RoleWord::Select,
        Role::Slider => RoleWord::Slider,
        Role::Incrementor => RoleWord::Stepper,
        Role::Tab => RoleWord::Tab,
        Role::Row | Role::TreeItem => RoleWord::Row,
        Role::Cell => RoleWord::Cell,
        Role::MenuItem => RoleWord::Menuitem,
        Role::Disclosure => RoleWord::Disclosure,
        _ => RoleWord::Item,
    }
}

/// The word as the view prints it, which is also the role part of a stable key.
pub(crate) fn role_word_text(word: RoleWord) -> &'static str {
    match word {
        RoleWord::Button => "button",
        RoleWord::Link => "link",
        RoleWord::Textbox => "textbox",
        RoleWord::Checkbox => "checkbox",
        RoleWord::Switch => "switch",
        RoleWord::Radio => "radio",
        RoleWord::Select => "select",
        RoleWord::Slider => "slider",
        RoleWord::Stepper => "stepper",
        RoleWord::Tab => "tab",
        RoleWord::Row => "row",
        RoleWord::Cell => "cell",
        RoleWord::Menuitem => "menuitem",
        RoleWord::Disclosure => "disclosure",
        RoleWord::Item => "item",
    }
}

#[cfg(test)]
#[path = "role_word_tests.rs"]
mod tests;
