use serde::{Deserialize, Serialize};

/// The fixed role vocabulary the view prints; the engine maps every platform role to one of these words.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RoleWord {
    Button,
    Link,
    Textbox,
    Checkbox,
    Switch,
    Radio,
    Select,
    Slider,
    Stepper,
    Tab,
    Row,
    Cell,
    Menuitem,
    Disclosure,
    Item,
}

impl RoleWord {
    /// The contract role word for a canonical platform role.
    pub fn from_platform_role(role: &str) -> Self {
        match crate::Role::from_token(role) {
            crate::Role::Button | crate::Role::MenuButton => Self::Button,
            crate::Role::Link => Self::Link,
            crate::Role::TextField | crate::Role::DateField | crate::Role::TimeField => {
                Self::Textbox
            }
            crate::Role::Checkbox => Self::Checkbox,
            crate::Role::Switch => Self::Switch,
            crate::Role::RadioButton => Self::Radio,
            crate::Role::ComboBox => Self::Select,
            crate::Role::Slider => Self::Slider,
            crate::Role::Incrementor => Self::Stepper,
            crate::Role::Tab => Self::Tab,
            crate::Role::Row | crate::Role::TreeItem => Self::Row,
            crate::Role::Cell => Self::Cell,
            crate::Role::MenuItem => Self::Menuitem,
            crate::Role::Disclosure => Self::Disclosure,
            _ => Self::Item,
        }
    }

    /// The word as the view prints it and locators name it.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Button => "button",
            Self::Link => "link",
            Self::Textbox => "textbox",
            Self::Checkbox => "checkbox",
            Self::Switch => "switch",
            Self::Radio => "radio",
            Self::Select => "select",
            Self::Slider => "slider",
            Self::Stepper => "stepper",
            Self::Tab => "tab",
            Self::Row => "row",
            Self::Cell => "cell",
            Self::Menuitem => "menuitem",
            Self::Disclosure => "disclosure",
            Self::Item => "item",
        }
    }
}
