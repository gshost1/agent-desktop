use crate::{BlockKind, Role, tree::roles::is_row_container_role};

const ELIDABLE_OTHER_ROLES: &[&str] = &[
    "generic",
    "layoutitem",
    "matte",
    "scrollarea",
    "splitter",
    "unknown",
];

/// The block kind a non-control node projects to.
pub(crate) fn block_kind_for(role: &str) -> BlockKind {
    let normalized = role.trim().to_ascii_lowercase();
    match Role::from_token(&normalized) {
        Role::List | Role::ListBox => BlockKind::List,
        Role::Table | Role::Grid => BlockKind::Table,
        Role::Row => BlockKind::Row,
        Role::Outline => BlockKind::Outline,
        Role::Toolbar => BlockKind::Toolbar,
        Role::TabList => BlockKind::TabGroup,
        Role::Menu => BlockKind::Menu,
        Role::WebArea => BlockKind::WebArea,
        Role::Group => BlockKind::Group,
        _ => match normalized.as_str() {
            "menubar" => BlockKind::Menu,
            "tabgroup" => BlockKind::TabGroup,
            "tree" => BlockKind::Outline,
            _ => BlockKind::Other(role.to_string()),
        },
    }
}

/// Only plain groups and explicitly structural containers may be replaced by their single item.
pub(crate) fn is_elidable(kind: &BlockKind) -> bool {
    match kind {
        BlockKind::Group => true,
        BlockKind::Other(role) => {
            let normalized = role.trim().to_ascii_lowercase();
            ELIDABLE_OTHER_ROLES.contains(&normalized.as_str())
        }
        _ => false,
    }
}

/// True for container and landmark roles that stay a Block when named even with zero items.
pub(crate) fn is_container_role(role: &str) -> bool {
    let normalized = role.trim().to_ascii_lowercase();
    is_row_container_role(&normalized)
        || matches!(
            Role::from_token(&normalized),
            Role::Alert
                | Role::AlertDialog
                | Role::Article
                | Role::Banner
                | Role::Complementary
                | Role::ContentInfo
                | Role::Dialog
                | Role::Document
                | Role::Drawer
                | Role::Form
                | Role::Grid
                | Role::Group
                | Role::List
                | Role::ListBox
                | Role::Main
                | Role::Menu
                | Role::Navigation
                | Role::Outline
                | Role::Page
                | Role::Popover
                | Role::RadioGroup
                | Role::Region
                | Role::Row
                | Role::ScrollArea
                | Role::Search
                | Role::Sheet
                | Role::TabList
                | Role::TabPanel
                | Role::Table
                | Role::Toolbar
                | Role::WebArea
        )
        || matches!(normalized.as_str(), "menubar" | "tabgroup" | "tree")
}

/// Interactive collection roles that project as a Block holding their interactive descendants.
pub(crate) fn is_interactive_container_role(role: &str) -> bool {
    is_row_container_role(role)
}
