//! Pure helpers for list, table and outline rows: which items make a row, how many items a row spans, column
//! headers and the controls a line holds.

use crate::{Block, BlockKind, Item, NodeId};

use super::{
    body::held_by,
    items::{prints, without_repeated_labels},
    line::Line,
    literal,
    part::Part,
};

pub(super) fn flatten<'a>(item: &'a Item, title: &'a str, cells: &mut Vec<&'a Item>) {
    match item {
        Item::Block(block) if !matches!(block.kind, BlockKind::Held { .. }) => {
            for item in without_repeated_labels(&block.items, title) {
                flatten(item, title, cells);
            }
        }
        item => cells.push(item),
    }
}

pub(super) fn row_span(item: &Item, following: &[Item]) -> usize {
    if let Item::Control(control) = item
        && following
            .first()
            .and_then(|next| held_by(next, control.id))
            .is_some()
    {
        2
    } else {
        1
    }
}

pub(super) fn is_row(item: &Item, title: &str) -> bool {
    match item {
        Item::Block(block) => {
            !matches!(block.kind, BlockKind::Held { .. })
                && !is_column(block)
                && block.items.iter().any(|item| is_row(item, title))
        }
        item => prints(item, title),
    }
}

fn is_column(block: &Block) -> bool {
    matches!(&block.kind, BlockKind::Other(word) if word == "columnheader")
}

pub(super) fn column(item: &Item, title: &str) -> Option<String> {
    let Item::Block(block) = item else {
        return None;
    };
    if !is_column(block) {
        return None;
    }
    block.label.as_deref().map(literal::label).or_else(|| {
        block.items.iter().find_map(|item| match item {
            Item::Text(text) if prints(item, title) => Some(literal::label(&text.text)),
            _ => None,
        })
    })
}

pub(super) fn control_ids<'a>(line: &'a Line<'_>) -> impl Iterator<Item = NodeId> + 'a {
    line.parts.iter().filter_map(|part| match part {
        Part::Control(control) => Some(control.id),
        _ => None,
    })
}
