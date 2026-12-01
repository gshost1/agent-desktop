use super::pointer_button::PointerButton;
use super::scroll_to::ScrollTo;
use super::target::Target;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum EngineAction {
    Click {
        count: u8,
        button: PointerButton,
    },
    Fill {
        text: String,
    },
    Type {
        text: String,
    },
    Select {
        option: String,
    },
    SetChecked {
        checked: bool,
    },
    Expand {
        expanded: bool,
    },
    Press {
        key: String,
        in_target: bool,
    },
    Focus,
    Hover,
    Scroll {
        to: ScrollTo,
    },
    SelectText {
        text: String,
        before: Option<String>,
        after: Option<String>,
    },
    Drag {
        to: Target,
    },
}
