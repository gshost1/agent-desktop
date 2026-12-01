use crate::{BlockKind, Role};

/// The block kind a non-control node projects to.
pub(crate) fn block_kind_for(role: &str) -> BlockKind {
    let normalized = role.trim().to_ascii_lowercase();
    match Role::from_token(&normalized) {
        Role::List => BlockKind::List,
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
            _ => BlockKind::Other(role.to_string()),
        },
    }
}

/// Only plain groups and unclassified containers may be replaced by their single item.
pub(crate) fn is_elidable(kind: &BlockKind) -> bool {
    matches!(kind, BlockKind::Group | BlockKind::Other(_))
}
