use super::{live_app::LiveApp, window_inventory::WindowInventory};
use crate::{AppModel, Block, BlockKind, Truncation, WindowModel, WindowSummary};

pub(super) fn truncated(
    app: &LiveApp,
    previous: Option<&AppModel>,
    inventory: &WindowInventory,
    truncation: Truncation,
) -> AppModel {
    let windows = inventory
        .summaries
        .iter()
        .map(|summary| {
            let mut window = empty_window(summary);
            window.body.rows_below = inventory.item_counts.get(&summary.id).copied();
            window
        })
        .collect();
    AppModel {
        app: app.id.clone(),
        version: previous.map_or(0, |model| model.version),
        windows,
        menubar: None,
        focused: None,
        truncated: Some(truncation),
    }
}

pub(super) fn empty_window(summary: &WindowSummary) -> WindowModel {
    WindowModel {
        id: summary.id,
        kind: summary.kind,
        title: summary.title.clone(),
        on_screen: summary.on_screen,
        body: Block {
            id: summary.id,
            kind: BlockKind::Group,
            label: None,
            items: Vec::new(),
            rows_below: None,
        },
    }
}
