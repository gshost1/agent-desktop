use crate::{Block, BlockKind, Control, Item, NodeId, WindowKind};

use super::{cut::Cut, line::Line, literal, numbers::Numbers, options::Options, part::Part};

const PACK_WIDTH: usize = 110;
const PROSE_START: usize = 40;

pub(super) struct Body<'data, 'state> {
    pub(super) lines: Vec<Line<'data>>,
    pub(super) numbers: Numbers<'state>,
    pub(super) options: Options,
}

impl<'data> Body<'data, '_> {
    pub(super) fn push(&mut self, line: Line<'data>) {
        let mut pending = Vec::new();
        line.render(&self.numbers, &mut pending, usize::MAX);
        self.numbers.accept(pending);
        self.lines.push(line);
    }

    pub(super) fn modal(&mut self, kind: WindowKind, label: &str, block: &'data Block) {
        self.push(Line::text(kind_label(window_word(kind), Some(label))));
        self.items(&block.items, 2, kind == WindowKind::Menu);
    }

    pub(super) fn block(&mut self, block: &'data Block, depth: usize) {
        let label = block
            .label
            .as_deref()
            .filter(|label| !label.trim().is_empty());
        let word = match &block.kind {
            BlockKind::List | BlockKind::Table | BlockKind::Outline => {
                self.rows(block, depth);
                return;
            }
            BlockKind::Row => {
                self.row(block.items.as_slice(), depth, "- ");
                return;
            }
            BlockKind::Group if label.is_none() => {
                self.items(&block.items, depth, false);
                return;
            }
            BlockKind::Group => "",
            BlockKind::Toolbar => "toolbar",
            BlockKind::TabGroup => "tabs",
            BlockKind::WebArea => "web",
            BlockKind::Menu => "menu",
            BlockKind::Held { .. } => return,
            BlockKind::Other(word) => word,
        };
        let heading = if word.is_empty() {
            format!(
                "{}:",
                literal::line_start(&literal::label(label.unwrap_or_default()))
            )
        } else {
            kind_label(word, label)
        };
        let header = self.lines.len();
        self.push(Line::text(format!("{}{heading}", indent(depth))));
        self.items(&block.items, depth + 2, block.kind == BlockKind::Menu);
        if block.kind != BlockKind::Menu
            && self.lines.len() == header + 2
            && !contains_block(&block.items)
        {
            self.inline(header, depth + 2);
        }
    }

    pub(super) fn items(&mut self, items: &'data [Item], depth: usize, menu: bool) {
        let mut adjacent = Vec::new();
        let mut items = items.iter().peekable();
        while let Some(item) = items.next() {
            if let Item::Control(control) = item {
                if control.state.visible {
                    adjacent.push(control);
                }
                if let Some(held) = items.peek().and_then(|item| held_by(item, control.id)) {
                    items.next();
                    if control.state.visible {
                        self.pack(&adjacent, depth);
                        adjacent.clear();
                        self.held(held, depth + 2);
                    }
                }
                continue;
            }
            if menu && matches!(item, Item::Text(_)) {
                continue;
            }
            self.pack(&adjacent, depth);
            adjacent.clear();
            match item {
                Item::Text(text) => {
                    let mut prose = vec![text];
                    while let Some(Item::Text(text)) = items.peek() {
                        prose.push(text);
                        items.next();
                    }
                    let paragraphs = prose
                        .iter()
                        .flat_map(|text| text.text.lines())
                        .filter(|line| literal::width(line) >= PROSE_START)
                        .count();
                    let cap = self.options.prose_limit(paragraphs);
                    for text in prose {
                        self.text(&text.text, depth, cap);
                    }
                }
                Item::Block(block) => self.block(block, depth),
                Item::Control(_) => {}
            }
        }
        self.pack(&adjacent, depth);
    }

    pub(super) fn held(&mut self, block: &'data Block, depth: usize) {
        let start = self.lines.len();
        self.items(&block.items, depth, false);
        self.unloaded(block.rows_below, start, depth, "row", None);
    }

    fn text(&mut self, text: &str, depth: usize, prose_cap: usize) {
        for value in text.lines().filter(|line| !line.trim().is_empty()) {
            let capped = if literal::width(value) >= PROSE_START {
                literal::cap(value, prose_cap)
            } else {
                value.to_owned()
            };
            let escaped = literal::line_start(&literal::brackets(&capped));
            let mut line = Line::text(format!("{}{escaped}", indent(depth)));
            if capped != value {
                line.cuts.push(Cut::new(1, "paragraph", "deskref read"));
            }
            self.push(line);
        }
    }

    fn pack(&mut self, controls: &[&'data Control], depth: usize) {
        let mut line = Line::text(indent(depth));
        let mut pending = Vec::new();
        let mut width = depth;
        for control in controls {
            let number = self.numbers.preview(control.id, &mut pending);
            let len = literal::width(&super::token::control(control, Some(number)));
            if line.parts.len() > 1 {
                if width + 1 + len > PACK_WIDTH {
                    self.push(line);
                    line = Line::text(indent(depth));
                    width = depth;
                    pending.clear();
                    self.numbers.preview(control.id, &mut pending);
                } else {
                    line.parts.push(Part::Text(" ".into()));
                    width += 1;
                }
            }
            width += len;
            line.parts.push(Part::Control(control));
        }
        if line.parts.len() > 1 {
            self.push(line);
        }
    }

    fn inline(&mut self, header: usize, child_depth: usize) {
        let Some(mut child) = self.lines.pop() else {
            return;
        };
        let first = &mut self.lines[header];
        let len = literal::width(&first.render(&self.numbers, &mut Vec::new(), usize::MAX));
        let child_len = literal::width(&child.render(&self.numbers, &mut Vec::new(), usize::MAX));
        if len + 1 + child_len.saturating_sub(child_depth) <= PACK_WIDTH
            && let Some(Part::Text(text)) = child.parts.first_mut()
            && let Some(unindented) = text.get(child_depth..)
        {
            *text = format!(" {unindented}");
            first.parts.extend(child.parts);
            first.cuts.extend(child.cuts);
        } else {
            self.lines.push(child);
        }
    }
}

fn contains_block(items: &[Item]) -> bool {
    items.iter().any(|item| matches!(item, Item::Block(_)))
}

pub(super) fn held_by(item: &Item, owner: NodeId) -> Option<&Block> {
    match item {
        Item::Block(block) if block.kind == (BlockKind::Held { owner }) => Some(block),
        _ => None,
    }
}

pub(super) fn kind_label(word: &str, label: Option<&str>) -> String {
    label.filter(|label| !label.trim().is_empty()).map_or_else(
        || format!("{word}:"),
        |label| format!("{word} {}:", literal::quote(&literal::plain_label(label))),
    )
}

pub(super) fn window_word(kind: WindowKind) -> &'static str {
    match kind {
        WindowKind::Window => "window",
        WindowKind::Sheet => "sheet",
        WindowKind::Dialog => "dialog",
        WindowKind::Alert => "alert",
        WindowKind::Popover => "popover",
        WindowKind::Menu => "menu",
    }
}

pub(super) fn indent(depth: usize) -> String {
    " ".repeat(depth)
}
