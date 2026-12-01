use std::collections::HashSet;

use crate::{BlockKind, Change, Item, NodeId};

use super::{
    delta::Delta,
    delta_model::{block_word, quote_label, window_name},
    literal,
};

impl<'a> Delta<'a, '_> {
    pub(super) fn fold_move(
        &mut self,
        records: &[&'a Change],
        current: usize,
        consumed: &HashSet<usize>,
    ) -> Option<(usize, String)> {
        let record = records.get(current)?;
        for (index, candidate) in records.iter().enumerate().skip(current + 1) {
            if consumed.contains(&index) {
                continue;
            }
            let (id, old, parent, new) = match (record, candidate) {
                (
                    Change::Removed { id, item: old },
                    Change::Added {
                        parent, item: new, ..
                    },
                )
                | (
                    Change::Added {
                        parent, item: new, ..
                    },
                    Change::Removed { id, item: old },
                ) => (id, old, parent, new),
                _ => continue,
            };
            if !same_content(old, new)
                || self
                    .before
                    .find(*id)
                    .is_none_or(|(_, block)| block.id != *parent)
            {
                continue;
            }
            let label = self
                .after
                .block(*parent)
                .and_then(|block| block.label.as_deref())
                .unwrap_or_default();
            let item = match new {
                Item::Text(text) => super::receipt::value_literal(&text.text),
                _ => self.item(new, false),
            };
            return Some((index, format!("~ moved {item} to {}", quote_label(label))));
        }
        None
    }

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

fn same_content(old: &Item, new: &Item) -> bool {
    match (old, new) {
        (Item::Text(old), Item::Text(new)) => old.text == new.text,
        (Item::Control(old), Item::Control(new)) => {
            old.role == new.role
                && old.name == new.name
                && old.value == new.value
                && old.state == new.state
        }
        _ => old == new,
    }
}

fn short(text: &str) -> String {
    literal::quote(&literal::one_line(&literal::cap(text, 40)))
}
