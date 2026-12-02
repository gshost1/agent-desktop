use crate::{BlockKind, Change, Item, NodeId};

use super::{
    delta::Delta,
    delta_model::{block_word, window_name},
    literal,
};

impl<'a> Delta<'a, '_> {
    pub(super) fn reorder(&mut self, records: &[&Change], parent: NodeId) -> Option<String> {
        let block = self.after.block(parent)?;
        let moved = records
            .iter()
            .filter(|record| matches!(record, Change::Moved { parent: id, .. } if *id == parent))
            .count();
        if moved < 2 {
            return None;
        }
        let label = window_name(
            block_word(&block.kind),
            block.label.as_deref().unwrap_or_default(),
        );
        let first = block
            .items
            .iter()
            .take(3)
            .map(|item| self.preview_item(item))
            .collect::<Vec<_>>();
        Some(format!(
            "~ {label} reordered: {moved} of {} items moved; now first: {}",
            block.items.len(),
            first.join(", ")
        ))
    }

    fn preview_item(&mut self, item: &Item) -> String {
        match item {
            Item::Control(control) => self.control(control, false),
            Item::Text(text) => short(&text.text),
            Item::Block(block) if block.kind == BlockKind::Row => {
                let cells = block
                    .items
                    .iter()
                    .filter_map(|item| match item {
                        Item::Control(control) => Some(control.name.as_str()),
                        Item::Text(text) => Some(text.text.as_str()),
                        Item::Block(_) => None,
                    })
                    .map(|cell| cell.replace('|', "\\|"))
                    .collect::<Vec<_>>();
                short(&cells.join(" \\| "))
            }
            Item::Block(block) => short(
                block
                    .label
                    .as_deref()
                    .unwrap_or_else(|| block_word(&block.kind)),
            ),
        }
    }
}

fn short(text: &str) -> String {
    literal::quote(&literal::one_line(&literal::cap(text, 40)))
}
