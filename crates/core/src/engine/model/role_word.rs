use crate::Role;

/// The contract role word for a canonical platform role; no platform role name crosses the seam.
pub(crate) fn role_word(role: &str) -> &'static str {
    match Role::from_token(role) {
        Role::Button | Role::MenuButton => "button",
        Role::Link => "link",
        Role::TextField | Role::DateField | Role::TimeField => "textbox",
        Role::Checkbox => "checkbox",
        Role::Switch => "switch",
        Role::RadioButton => "radio",
        Role::ComboBox => "select",
        Role::Slider => "slider",
        Role::Incrementor => "stepper",
        Role::Tab => "tab",
        Role::Row | Role::TreeItem => "row",
        Role::Cell => "cell",
        Role::MenuItem => "menuitem",
        Role::Disclosure => "disclosure",
        _ => "item",
    }
}
