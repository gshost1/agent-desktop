use super::target::Target;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum WaitCondition {
    Text { text: String },
    Gone { target: Target },
    Window { title: String },
    Focus { target: Target },
    State { target: Target, state: String },
}
