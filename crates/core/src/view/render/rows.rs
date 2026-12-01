use crate::{Block, BlockKind, Item, NodeId};

use super::{
    body::{Body, indent},
    cut::Cut,
    line::Line,
    literal,
    part::Part,
};

impl<'data> Body<'data, '_> {
    pub(super) fn rows(&mut self, block: &'data Block, depth: usize) {
        let table = block.kind == BlockKind::Table;
        let word = if table { "row" } else { "item" };
        let label = block
            .label
            .as_deref()
            .map(literal::plain_label)
            .filter(|label| !label.is_empty());
        let rows: Vec<_> = block.items.iter().filter(|item| is_row(item)).collect();
        let total = rows.len();
        let title = match (&label, table) {
            (Some(label), _) => format!(
                "{} {} ",
                if table { "table" } else { "list" },
                literal::quote(label)
            ),
            (None, true) => "table ".into(),
            (None, false) => String::new(),
        };
        let mut header = format!("{}{title}{}:", indent(depth), literal::count(total, word));
        if table {
            let columns: Vec<_> = block.items.iter().filter_map(column).collect();
            if !columns.is_empty() {
                header.push(' ');
                header.push_str(&columns.join(" | "));
            }
        }
        self.push(Line::text(header));
        let (start, end) =
            self.options
                .rows
                .map_or((0, self.options.row_limit), |(first, last)| {
                    (
                        first.saturating_sub(1) as usize,
                        last.map_or(usize::MAX, |last| last as usize),
                    )
                });
        let start = start.min(total);
        let end = end.min(total).max(start);
        let row_depth = depth + 2;
        let line_start = self.lines.len();
        if start > 0 {
            self.row_cut(row_depth, word, start, total, None);
        }
        for (position, item) in rows.iter().enumerate().take(end).skip(start) {
            let prefix = if table {
                if self.options.rows.is_some() {
                    format!("#{} ", position + 1)
                } else {
                    String::new()
                }
            } else {
                "- ".into()
            };
            match item {
                Item::Block(row) if row.kind == BlockKind::Row => {
                    self.row(&row.items, row_depth, &prefix)
                }
                Item::Block(nested) if is_collection(nested) && !table => {
                    self.block(nested, row_depth)
                }
                item => self.row(std::slice::from_ref(*item), row_depth, &prefix),
            }
        }
        if end < total {
            self.row_cut(row_depth, word, total - end, total, Some(end + 1));
        }
        if let Some(unloaded) = block.rows_below.filter(|n| *n > 0) {
            let mut line = Line::text(format!(
                "{}… {unloaded} more {word}{} below",
                indent(row_depth),
                if unloaded == 1 { "" } else { "s" }
            ));
            if let Some(label) = label {
                line.parts.push(Part::Text(format!(
                    ": deskref scroll down in {}",
                    literal::quote(&label)
                )));
            } else {
                let ids = self.lines[line_start..]
                    .iter()
                    .flat_map(control_ids)
                    .collect();
                line.parts.push(Part::Scroll(ids));
            }
            self.push(line);
        }
    }

    fn row_cut(
        &mut self,
        depth: usize,
        word: &'static str,
        omitted: usize,
        total: usize,
        after: Option<usize>,
    ) {
        let noun = if omitted == 1 {
            word.into()
        } else {
            format!("{word}s")
        };
        let description = after.map_or_else(
            || format!("{omitted} {noun} before these"),
            |_| format!("{omitted} more {noun}"),
        );
        let command = format!("deskref snap --rows {}-", after.unwrap_or(1));
        let mut line = Line::text(format!(
            "{}… {description} ({total} in all): {command}",
            indent(depth)
        ));
        line.cuts.push(Cut::new(omitted, word, command));
        self.push(line);
    }

    pub(super) fn row(&mut self, items: &'data [Item], depth: usize, prefix: &str) {
        let table = !prefix.starts_with("- ");
        let mut cells = Vec::new();
        let mut nested = Vec::new();
        for item in items {
            match item {
                Item::Block(block) if is_collection(block) && !table => nested.push(block),
                item => flatten(item, &mut cells),
            }
        }
        if !cells.is_empty() {
            let mut line = Line::text(format!("{}{prefix}", indent(depth)));
            for (index, cell) in cells.into_iter().enumerate() {
                if index > 0 {
                    line.parts
                        .push(Part::Text(if table { " | ".into() } else { " ".into() }));
                }
                line.parts.push(match cell {
                    Part::Text(text) if index == 0 && prefix.is_empty() => {
                        Part::Text(literal::line_start(&text))
                    }
                    cell => cell,
                });
            }
            self.push(line);
        }
        for block in nested {
            self.block(block, depth + 2);
        }
    }
}

fn flatten<'a>(item: &'a Item, parts: &mut Vec<Part<'a>>) {
    match item {
        Item::Control(control) if control.state.visible => parts.push(Part::Control(control)),
        Item::Text(text) if !text.text.trim().is_empty() => {
            parts.push(Part::Text(literal::label(&text.text)))
        }
        Item::Block(block) => {
            for item in &block.items {
                flatten(item, parts);
            }
        }
        _ => {}
    }
}

fn is_row(item: &Item) -> bool {
    match item {
        Item::Control(control) => control.state.visible,
        Item::Text(text) => !text.text.trim().is_empty(),
        Item::Block(block) => !is_column(block) && block.items.iter().any(is_row),
    }
}

fn is_collection(block: &Block) -> bool {
    matches!(
        block.kind,
        BlockKind::Table | BlockKind::List | BlockKind::Outline
    )
}

fn is_column(block: &Block) -> bool {
    matches!(&block.kind, BlockKind::Other(word) if word == "columnheader")
}

fn column(item: &Item) -> Option<String> {
    let Item::Block(block) = item else {
        return None;
    };
    if !is_column(block) {
        return None;
    }
    block.label.as_deref().map(literal::label).or_else(|| {
        block.items.iter().find_map(|item| match item {
            Item::Text(text) => Some(literal::label(&text.text)),
            _ => None,
        })
    })
}

fn control_ids<'a>(line: &'a Line<'_>) -> impl Iterator<Item = NodeId> + 'a {
    line.parts.iter().filter_map(|part| match part {
        Part::Control(control) => Some(control.id),
        _ => None,
    })
}
