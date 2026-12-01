use crate::{Block, BlockKind, Item};

use super::{
    body::{Body, held_by, indent},
    cut::Cut,
    items::{direct_outline, is_collection, without_repeated_labels},
    line::Line,
    literal,
    part::Part,
    row_items::{column, control_ids, flatten, is_row, row_span},
};

enum OutlineLine<'a> {
    Row(&'a [Item], usize, Option<usize>),
    Unloaded(&'a Block, usize, usize),
    Collection(&'a Block, usize, Option<usize>),
}

impl<'data> Body<'data, '_> {
    pub(super) fn rows(&mut self, block: &'data Block, depth: usize, heading: bool) {
        let table = block.kind == BlockKind::Table;
        let word = if table { "row" } else { "item" };
        let label = block
            .label
            .as_deref()
            .map(literal::plain_label)
            .filter(|label| !label.is_empty());
        let outline = (block.kind == BlockKind::Outline).then(|| {
            let mut lines = Vec::new();
            self.outline_lines(&block.items, depth, None, &mut lines);
            lines
        });
        let rows: Vec<_> = block
            .items
            .iter()
            .enumerate()
            .filter(|(_, item)| outline.is_none() && is_row(item, self.title))
            .collect();
        let total = outline.as_ref().map_or(rows.len(), |lines| {
            lines
                .iter()
                .filter(|line| matches!(line, OutlineLine::Row(..)))
                .count()
        });
        let title = match &label {
            Some(label) => format!(
                "{} {} ",
                if table { "table" } else { "list" },
                literal::quote(label)
            ),
            None if table => "table ".into(),
            None => String::new(),
        };
        let mut header = format!("{}{title}{}:", indent(depth), literal::count(total, word));
        if table {
            let columns: Vec<_> = block
                .items
                .iter()
                .filter_map(|item| column(item, self.title))
                .collect();
            if !columns.is_empty() {
                header.push(' ');
                header.push_str(&columns.join(" | "));
            }
        }
        if heading {
            self.push(Line::text(header));
        }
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
        let row_depth = if table { depth + 2 } else { depth };
        let line_start = self.lines.len();
        if start > 0 {
            self.row_cut(row_depth, word, start, total, None);
        }
        if let Some(outline) = outline {
            self.render_outline(outline, start..end);
        }
        for (position, &(index, item)) in rows.iter().enumerate().take(end).skip(start) {
            let prefix = match (table, self.options.rows.is_some()) {
                (true, true) => format!("#{} ", position + 1),
                (true, false) => String::new(),
                (false, _) => "- ".into(),
            };
            match item {
                Item::Block(row) if row.kind == BlockKind::Row => {
                    self.row(&row.items, row_depth, &prefix)
                }
                Item::Block(nested) if is_collection(nested) && !table => {
                    self.nested_rows(nested, row_depth + 2)
                }
                item => self.row(
                    &block.items[index..index + row_span(item, &block.items[index + 1..])],
                    row_depth,
                    &prefix,
                ),
            }
        }
        if end < total {
            self.row_cut(row_depth, word, total - end, total, Some(end + 1));
        }
        self.unloaded(
            block.rows_below,
            line_start,
            row_depth,
            word,
            label.as_deref(),
        );
    }

    fn outline_lines(
        &self,
        items: &'data [Item],
        depth: usize,
        parent: Option<usize>,
        lines: &mut Vec<OutlineLine<'data>>,
    ) {
        let mut previous = None;
        for (index, item) in items.iter().enumerate() {
            if let Some(block) = direct_outline(item) {
                self.outline_group(block, depth + 2, previous.or(parent), lines);
            } else if is_row(item, self.title) {
                let row = match item {
                    Item::Block(block) if block.kind == BlockKind::Row => &block.items,
                    _ => &items[index..index + row_span(item, &items[index + 1..])],
                };
                let visible = without_repeated_labels(row, self.title).any(|item| match item {
                    Item::Block(block) => !is_collection(block) && is_row(item, self.title),
                    _ => true,
                });
                let owner = if visible {
                    let current = lines.len();
                    lines.push(OutlineLine::Row(row, depth, parent));
                    previous = Some(current);
                    Some(current)
                } else {
                    parent
                };
                for item in row {
                    if let Some(nested) = direct_outline(item) {
                        self.outline_group(nested, depth + 2, owner, lines);
                    } else if !visible
                        && let Item::Block(block) = item
                        && is_collection(block)
                    {
                        let anchor = lines
                            .iter()
                            .rposition(|line| matches!(line, OutlineLine::Row(..)));
                        lines.push(OutlineLine::Collection(block, depth + 2, anchor));
                    }
                }
            }
        }
    }

    fn outline_group(
        &self,
        block: &'data Block,
        depth: usize,
        parent: Option<usize>,
        lines: &mut Vec<OutlineLine<'data>>,
    ) {
        let from = lines.len();
        self.outline_lines(&block.items, depth, parent, lines);
        if block.rows_below.is_some_and(|count| count > 0) {
            lines.push(OutlineLine::Unloaded(block, depth, from));
        }
    }

    fn render_outline(&mut self, lines: Vec<OutlineLine<'data>>, window: std::ops::Range<usize>) {
        let mut selected = vec![false; lines.len()];
        for (row, (index, _)) in lines
            .iter()
            .enumerate()
            .filter(|(_, line)| matches!(line, OutlineLine::Row(..)))
            .enumerate()
        {
            selected[index] = window.contains(&row);
        }
        let in_window = selected.clone();
        for (index, line) in lines.iter().enumerate().rev() {
            if let OutlineLine::Row(_, _, Some(parent)) = line
                && selected[index]
            {
                selected[*parent] = true;
            }
        }
        let lines_kind: Vec<bool> = lines
            .iter()
            .map(|line| matches!(line, OutlineLine::Row(..)))
            .collect();
        let mut offsets = Vec::with_capacity(lines.len());
        for (index, line) in lines.into_iter().enumerate() {
            offsets.push(self.lines.len());
            match line {
                OutlineLine::Row(items, depth, _) if selected[index] => {
                    self.render_row(items, depth, "- ", true)
                }
                OutlineLine::Unloaded(block, depth, from)
                    if group_shown(&lines_kind, &in_window, from..index, &window) =>
                {
                    let label = block.label.as_deref().map(literal::plain_label);
                    self.unloaded(
                        block.rows_below,
                        offsets[from],
                        depth,
                        "item",
                        label.as_deref().filter(|label| !label.is_empty()),
                    );
                }
                OutlineLine::Collection(block, depth, anchor)
                    if anchor.map_or(window.start == 0, |row| in_window[row]) =>
                {
                    let outer = self.enter_nested();
                    self.block(block, depth);
                    self.leave_nested(outer);
                }
                _ => {}
            }
        }
    }

    fn nested_rows(&mut self, block: &'data Block, depth: usize) {
        let outer = self.enter_nested();
        if block.kind == BlockKind::Outline {
            self.rows(block, depth, false);
        } else {
            self.block(block, depth);
        }
        self.leave_nested(outer);
    }

    /// A collection nested in one row of another keeps its own row cap, but the outer `--rows` window chooses outer
    /// rows and cannot reach its cut rows, so it is not applied inside.
    fn enter_nested(&mut self) -> (Option<(u32, Option<u32>)>, bool) {
        let outer = (self.options.rows.take(), self.nested);
        self.nested = true;
        outer
    }

    fn leave_nested(&mut self, (rows, nested): (Option<(u32, Option<u32>)>, bool)) {
        self.options.rows = rows;
        self.nested = nested;
    }

    pub(super) fn unloaded(
        &mut self,
        count: Option<u32>,
        start: usize,
        depth: usize,
        word: &str,
        label: Option<&str>,
    ) {
        if let Some(unloaded) = count.filter(|n| *n > 0) {
            let mut line = Line::text(format!(
                "{}… {unloaded} more {word}{} below",
                indent(depth),
                if unloaded == 1 { "" } else { "s" }
            ));
            if let Some(label) = label {
                line.parts.push(Part::Text(format!(
                    ": deskref scroll down in {}",
                    literal::quote(label)
                )));
            } else {
                let ids = self.lines[start..].iter().flat_map(control_ids).collect();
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
        let command = if self.nested {
            "deskref snap --all".to_owned()
        } else {
            format!("deskref snap --rows {}-", after.unwrap_or(1))
        };
        let mut line = Line::text(format!(
            "{}… {description} ({total} in all): {command}",
            indent(depth)
        ));
        line.cuts.push(Cut::new(omitted, word, command));
        self.push(line);
    }

    pub(super) fn row(&mut self, items: &'data [Item], depth: usize, prefix: &str) {
        self.render_row(items, depth, prefix, false);
    }

    fn render_row(&mut self, items: &'data [Item], depth: usize, prefix: &str, outline: bool) {
        let table = !prefix.starts_with("- ");
        let mut cells = Vec::new();
        let mut nested = Vec::new();
        for item in without_repeated_labels(items, self.title) {
            match item {
                Item::Block(block) if outline && block.kind == BlockKind::Outline => {}
                Item::Block(block) if is_collection(block) && !table => nested.push(block),
                item => flatten(item, self.title, &mut cells),
            }
        }
        let mut cells = cells.into_iter().peekable();
        let mut line = Line::text(format!("{}{prefix}", indent(depth)));
        while let Some(item) = cells.next() {
            let cell = match item {
                Item::Control(control) if control.state.visible => Part::Control(control),
                Item::Text(text) if !text.text.trim().is_empty() => {
                    let label = literal::label(&text.text);
                    Part::Text(if line.parts.len() == 1 && prefix.is_empty() {
                        literal::line_start(&label)
                    } else {
                        label
                    })
                }
                _ => continue,
            };
            if line.parts.len() > 1 {
                line.parts
                    .push(Part::Text(if table { " | ".into() } else { " ".into() }));
            }
            line.parts.push(cell);
            if let Item::Control(control) = item
                && let Some(held) = cells.peek().and_then(|next| held_by(next, control.id))
            {
                cells.next();
                self.push(line);
                self.held(held, depth + 2);
                line = Line::text(indent(depth));
            }
        }
        if line.parts.len() > 1 {
            self.push(line);
        }
        for block in nested {
            self.nested_rows(block, depth + 2);
        }
    }
}

/// A group's "more items below" line belongs after its last loaded row, so it prints only in the window that shows
/// that row; a group with no loaded rows follows the last row before it, or the first window when there is none.
/// `in_window` marks rows the window selected, not parents printed only as context.
fn group_shown(
    rows: &[bool],
    in_window: &[bool],
    group: std::ops::Range<usize>,
    window: &std::ops::Range<usize>,
) -> bool {
    let last = group.clone().rev().find(|&index| rows[index]);
    let before = || (0..group.start).rev().find(|&index| rows[index]);
    match last.or_else(before) {
        Some(row) => in_window[row],
        None => window.start == 0,
    }
}
