use super::target::Target;
use super::window_kind::WindowKind;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum WaitCondition {
    Text {
        text: String,
    },
    Gone {
        target: Target,
    },
    Window {
        title: Option<String>,
        kind: Option<WindowKind>,
    },
    Focus {
        target: Target,
    },
    State {
        target: Target,
        state: String,
    },
}
