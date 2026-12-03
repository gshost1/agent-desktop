use crate::tree::{AXElement, surface_read};
use agent_desktop_core::AdapterError;
use std::time::Instant;

/// The items of one menu level (the menu bar or one open or closed menu), with their titles in order.
pub(crate) struct MenuLevel {
    pub(crate) items: Vec<AXElement>,
    pub(crate) titles: Vec<String>,
    pub(crate) enabled: Vec<bool>,
}

impl MenuLevel {
    pub(crate) fn read(
        container: &AXElement,
        item_role: &str,
        until: Instant,
    ) -> Result<Self, AdapterError> {
        let mut items = Vec::new();
        let mut titles = Vec::new();
        let mut enabled = Vec::new();
        for child in surface_read::elements(container, "AXChildren", until)? {
            if surface_read::string(&child, "AXRole", until)?.as_deref() != Some(item_role) {
                continue;
            }
            titles.push(surface_read::string(&child, "AXTitle", until)?.unwrap_or_default());
            enabled.push(is_enabled(&child, until)?);
            items.push(child);
        }
        Ok(Self {
            items,
            titles,
            enabled,
        })
    }

    pub(crate) fn title_refs(&self) -> Vec<&str> {
        self.titles.iter().map(String::as_str).collect()
    }
}

/// The menu an item opens: its first child with the menu role.
pub(crate) fn submenu_of(
    item: &AXElement,
    until: Instant,
) -> Result<Option<AXElement>, AdapterError> {
    for child in surface_read::elements(item, "AXChildren", until)? {
        if surface_read::string(&child, "AXRole", until)?.as_deref() == Some("AXMenu") {
            return Ok(Some(child));
        }
    }
    Ok(None)
}

pub(crate) fn is_enabled(item: &AXElement, until: Instant) -> Result<bool, AdapterError> {
    Ok(surface_read::boolean(item, "AXEnabled", until)? != Some(false))
}
