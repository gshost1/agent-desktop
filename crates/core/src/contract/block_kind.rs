use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BlockKind {
    Group,
    List,
    Table,
    Row,
    Outline,
    Toolbar,
    TabGroup,
    Menu,
    WebArea,
    Other(String),
}
