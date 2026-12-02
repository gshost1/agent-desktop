use std::fmt::Write;

use crate::{Block, Change, ChangeSet, Control, Item, NodeId};

use super::{
    body::{Body, window_word},
    delta_model::{DeltaModel, block_word, item_id, quote_label, window_name},
    literal,
    numbers::Numbers,
    options::Options,
    picture,
    receipt::value_literal,
    token,
};

pub(super) struct Delta<'a, 's> {
    pub(super) numbers: Numbers<'s>,
    pub(super) before: DeltaModel<'a>,
    pub(super) after: DeltaModel<'a>,
    pub(super) target: Option<NodeId>,
    pub(super) identities: Vec<(NodeId, String)>,
}

impl<'a> Delta<'a, '_> {
    pub(super) fn outside_cap(&mut self, changes: &'a ChangeSet) -> String {
        let mut out = String::new();
        for record in &changes.records {
            if let Some(line) = self.opened(record).or_else(|| self.closed(record)) {
                let _ = writeln!(out, "{line}");
            }
        }
        out
    }

    pub(super) fn clone_for_line(&self) -> Self {
        Self {
            numbers: self.numbers.clone(),
            before: self.before,
            after: self.after,
            target: self.target,
            identities: Vec::new(),
        }
    }

    pub(super) fn merge(&mut self, other: Self) {
        self.numbers = other.numbers;
        self.identities.extend(other.identities);
    }

    pub(super) fn own(&self, record: &Change) -> bool {
        self.target.is_some_and(|target| match record {
            Change::Added { item, .. } => item_id(item) == target,
            Change::Removed { id, .. }
            | Change::Replaced { id, .. }
            | Change::BlockMeta { id, .. }
            | Change::Text { id, .. }
            | Change::Moved { id, .. }
            | Change::Value { id, .. }
            | Change::States { id, .. } => *id == target,
            Change::Focus { to: Some(id), .. } => *id == target,
            _ => false,
        })
    }

    pub(super) fn hidden(&self, record: &Change) -> Option<String> {
        match record {
            Change::Added { item, .. } => self.after.hidden(item_id(item)),
            Change::Removed { id, .. } => self.before.hidden(*id),
            Change::Replaced { id, .. }
            | Change::BlockMeta { id, .. }
            | Change::Text { id, .. }
            | Change::Moved { id, .. } => self.after.hidden(*id),
            Change::Value { id, .. } | Change::States { id, .. } if self.target != Some(*id) => {
                self.after.hidden(*id)
            }
            _ => None,
        }
    }

    pub(super) fn opened(&mut self, record: &'a Change) -> Option<String> {
        let (kind, title, block) = match record {
            Change::WindowOpened { window } => (
                window_word(window.kind),
                window.title.as_str(),
                &window.body,
            ),
            Change::MenuOpened { menu } => {
                ("menu", menu.label.as_deref().unwrap_or_default(), menu)
            }
            _ => return None,
        };
        let body = self.block(block, title, true, kind == "menu");
        let label = window_name(kind, title);
        Some(if body.is_empty() {
            format!("opened {label}:")
        } else {
            format!("opened {label}:\n{body}")
        })
    }

    fn closed(&self, record: &Change) -> Option<String> {
        let label = match record {
            Change::WindowClosed { id } => self.before.closing_window(*id),
            Change::MenuClosed { id } => window_name(
                "menu",
                self.before
                    .block(*id)
                    .and_then(|block| block.label.as_deref())
                    .unwrap_or_default(),
            ),
            _ => return None,
        };
        Some(format!("closed {label}"))
    }

    pub(super) fn record(&mut self, record: &'a Change) -> Option<String> {
        if let Some(line) = self.closed(record) {
            return Some(line);
        }
        Some(match record {
            Change::Added { parent, item, .. } => format!(
                "+ {}{}",
                self.after.in_parent(*parent),
                self.item(item, false)
            ),
            Change::Removed { item, .. } => format!("- {}", self.item(item, true)),
            Change::Replaced { id, item } => {
                let new = self.item(item, false);
                let was = self
                    .before
                    .find(*id)
                    .map(|(old, _)| format!(" was {}", self.historical_item(old)));
                format!("~ {new}{}", was.unwrap_or_default())
            }
            Change::BlockMeta {
                id,
                kind,
                label,
                rows_below,
            } => {
                let old = self.before.block(*id);
                if old.is_some_and(|old| {
                    old.label == *label && old.kind == *kind && old.rows_below == *rows_below
                }) {
                    return None;
                }
                let was = old
                    .and_then(|old| old.label.as_deref())
                    .map_or_else(String::new, |label| format!(" was {}", quote_label(label)));
                format!(
                    "~ {}{was}",
                    window_name(block_word(kind), label.as_deref().unwrap_or_default())
                )
            }
            Change::WindowMeta {
                id,
                kind,
                on_screen,
            } => {
                let title = self
                    .after
                    .window(*id)
                    .or_else(|| self.before.window(*id))
                    .map_or("", |window| window.title.as_str());
                let state = if *on_screen {
                    "on screen"
                } else {
                    "off screen"
                };
                format!("~ {} now {state}", window_name(window_word(*kind), title))
            }
            Change::Truncated { truncated } => picture::truncation(truncated.as_ref()?)
                .trim_end()
                .to_owned(),
            Change::Text { id, old, new } => {
                let scope = self.after.scope(*id);
                format!("~ {scope}{} -> {}", value_literal(old), value_literal(new))
            }
            Change::Value { id, old, .. } if Some(*id) != self.target => {
                let control = self.after.control(*id)?;
                let value = old.as_deref().unwrap_or_default();
                let value = if !value.is_empty()
                    && control.state.states.iter().any(|state| state == "secure")
                {
                    "••••••••"
                } else {
                    value
                };
                format!("~ {} was {}", self.control(control), value_literal(value))
            }
            Change::States { id, .. } if Some(*id) != self.target => {
                format!("~ {}", self.control(self.after.control(*id)?))
            }
            Change::Moved { id, parent, .. } => {
                let (item, _) = self.after.find(*id)?;
                let label = self
                    .after
                    .block(*parent)
                    .and_then(|block| block.label.as_deref())
                    .unwrap_or_default();
                format!(
                    "~ moved {} to {}",
                    self.item(item, false),
                    quote_label(label)
                )
            }
            Change::Title { old, new, .. } => {
                format!("~ title {} -> {}", quote_label(old), quote_label(new))
            }
            Change::Focus { to: Some(id), .. } if Some(*id) != self.target => {
                let control = self.after.control(*id)?;
                let mut focused = control.clone();
                if !focused.state.states.iter().any(|state| state == "focused") {
                    focused.state.states.push("focused".to_owned());
                }
                format!("~ {}", self.control(&focused))
            }
            _ => return None,
        })
    }

    pub(super) fn item(&mut self, item: &'a Item, removed: bool) -> String {
        match item {
            Item::Control(control) => self.control(control),
            Item::Text(text) if removed => value_literal(&text.text),
            Item::Text(text) => {
                literal::brackets(&literal::one_line(&literal::cap(&text.text, 80)))
            }
            Item::Block(block) => {
                let title = block.label.as_deref().unwrap_or_default();
                let header = window_name(block_word(&block.kind), title);
                if removed {
                    return header;
                }
                let body = self.block(block, title, false, false);
                if body.is_empty() {
                    format!("{header}:")
                } else {
                    format!("{header}:\n{body}")
                }
            }
        }
    }

    fn historical_item(&mut self, item: &'a Item) -> String {
        let Item::Control(control) = item else {
            return self.item(item, true);
        };
        let mut pending = Vec::new();
        let number = self.numbers.preview(control.id, &mut pending);
        self.numbers.accept(pending);
        token::delta(control, Some(number))
    }

    pub(super) fn control(&mut self, control: &Control) -> String {
        let mut pending = Vec::new();
        let number = self.numbers.preview(control.id, &mut pending);
        self.identities
            .push((control.id, token::identity(control, Some(number))));
        self.numbers.accept(pending);
        token::delta(control, Some(number))
    }

    fn block(&mut self, block: &'a Block, title: &'a str, full: bool, menu: bool) -> String {
        let mut plan = Body {
            lines: Vec::new(),
            numbers: self.numbers.clone(),
            options: if full {
                Options {
                    chars: None,
                    row_limit: usize::MAX,
                    ..Options::default()
                }
            } else {
                Options::default()
            },
            title,
            nested: false,
        };
        plan.items(&block.items, 2, menu);
        let mut out = Vec::new();
        for line in plan.lines {
            let mut pending = Vec::new();
            out.push(line.render_as(&self.numbers, &mut pending, usize::MAX, full));
            self.numbers.accept(pending);
            for part in line.parts {
                if let super::part::Part::Control(control) = part
                    && let Some(number) = self.numbers.refs.get(&control.id)
                {
                    self.identities
                        .push((control.id, token::identity(control, Some(*number))));
                }
            }
        }
        out.join("\n")
    }
}
