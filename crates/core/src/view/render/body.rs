use crate::{Block, BlockKind, Item, NodeId, WindowKind};

use super::{
    cut::Cut,
    items::{is_form_control, is_form_item, without_repeated_labels},
    line::Line,
    literal,
    numbers::Numbers,
    options::Options,
    pack::{ITEM_WIDTH, LINE_WIDTH, Pack},
    part::Part,
};

pub(super) struct Body<'data, 'state> {
    pub(super) lines: Vec<Line<'data>>,
    pub(super) numbers: Numbers<'state>,
    pub(super) options: Options,
    pub(super) title: &'data str,
}

impl<'data> Body<'data, '_> {
    pub(super) fn push(&mut self, line: Line<'data>) {
        let mut pending = Vec::new();
        line.render(&self.numbers, &mut pending, usize::MAX);
        self.numbers.accept(pending);
        self.lines.push(line);
    }

    pub(super) fn modal(&mut self, kind: WindowKind, label: &'data str, block: &'data Block) {
        self.title = label;
        self.labelled(
            block,
            kind_label(window_word(kind), Some(label)),
            0,
            kind == WindowKind::Menu,
        );
    }

    pub(super) fn block(&mut self, block: &'data Block, depth: usize) {
        let label = block
            .label
            .as_deref()
            .filter(|label| !label.trim().is_empty());
        let word = match &block.kind {
            BlockKind::List | BlockKind::Table | BlockKind::Outline => {
                self.rows(block, depth, true);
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
        self.labelled(block, heading, depth, block.kind == BlockKind::Menu);
    }

    fn labelled(&mut self, block: &'data Block, heading: String, depth: usize, menu: bool) {
        let header = self.lines.len();
        self.push(Line::text(format!("{}{heading}", indent(depth))));
        self.items(&block.items, depth + 2, menu);
        if self.lines.len() == header + 2 && !contains_block(&block.items) {
            self.inline(header);
        }
    }

    pub(super) fn items(&mut self, items: &'data [Item], depth: usize, menu: bool) {
        let mut line = Pack::new(depth);
        let visible: Vec<_> = without_repeated_labels(items, self.title)
            .filter(|item| !menu || !matches!(item, Item::Text(_)))
            .collect();
        let mut items = visible
            .chunk_by(|left, right| is_form_item(left) && is_form_item(right))
            .flat_map(|run| {
                let has_form_control = run.iter().any(|item| is_form_control(item));
                run.iter().map(move |&item| (item, has_form_control))
            })
            .peekable();
        while let Some((item, in_form)) = items.next() {
            if let Item::Control(control) = item {
                line.control(self, control);
                if let Some(held) = items.peek().and_then(|(item, _)| held_by(item, control.id)) {
                    items.next();
                    line.flush(self);
                    self.held(held, depth + 2);
                }
                continue;
            }
            match item {
                Item::Text(text) => {
                    let mut prose = vec![(text, in_form)];
                    while let Some(&(Item::Text(text), in_form)) = items.peek() {
                        prose.push((text, in_form));
                        items.next();
                    }
                    let paragraphs = prose
                        .iter()
                        .flat_map(|(text, _)| text.text.lines())
                        .filter(|value| literal::width(value) > ITEM_WIDTH)
                        .count();
                    let cap = self.options.prose_limit(paragraphs);
                    for (text, in_form) in prose {
                        if in_form {
                            line.text(self, &text.text);
                        } else {
                            line.flush(self);
                            self.text(&text.text, depth, cap);
                        }
                    }
                }
                Item::Block(block) => {
                    line.flush(self);
                    self.block(block, depth);
                }
                Item::Control(_) => {}
            }
        }
        line.flush(self);
    }

    pub(super) fn held(&mut self, block: &'data Block, depth: usize) {
        let start = self.lines.len();
        self.items(&block.items, depth, false);
        self.unloaded(block.rows_below, start, depth, "row", None);
    }

    fn text(&mut self, text: &str, depth: usize, prose_cap: usize) {
        for value in text.lines().filter(|line| !line.trim().is_empty()) {
            let capped = if literal::width(value) > ITEM_WIDTH {
                literal::cap(value, prose_cap)
            } else {
                value.to_owned()
            };
            let mut line = Line::text(indent(depth));
            line.parts.push(Part::PageText(literal::brackets(&capped)));
            if capped != value {
                line.cuts.push(Cut::new(1, "paragraph", "deskref read"));
            }
            self.push(line);
        }
    }

    fn inline(&mut self, header: usize) {
        let Some(mut child) = self.lines.pop() else {
            return;
        };
        let first = &mut self.lines[header];
        let prefix = first.parts.len();
        first.parts.push(Part::Text(" ".into()));
        first.parts.extend(child.parts.drain(1..));
        let combined = first.render(&self.numbers, &mut Vec::new(), usize::MAX);
        if literal::width(&combined) <= LINE_WIDTH {
            first.cuts.extend(child.cuts);
        } else {
            child.parts.extend(first.parts.drain(prefix + 1..));
            first.parts.pop();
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
