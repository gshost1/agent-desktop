use std::fmt::Write;

use crate::{Control, NodeId, RefNumber};

use super::{cut::Cut, literal, numbers::Numbers, part::Part, token};

pub(super) struct Line<'a> {
    pub(super) parts: Vec<Part<'a>>,
    pub(super) cuts: Vec<Cut>,
}

impl<'a> Line<'a> {
    pub(super) fn text(text: impl Into<String>) -> Self {
        Self {
            parts: vec![Part::Text(text.into())],
            cuts: Vec::new(),
        }
    }

    pub(super) fn with_control(mut self, control: &'a Control) -> Self {
        self.parts.push(Part::Control(control));
        self
    }

    pub(super) fn render(
        &self,
        numbers: &Numbers<'_>,
        pending: &mut Vec<(NodeId, RefNumber)>,
        limit: usize,
    ) -> String {
        self.render_as(numbers, pending, limit, true)
    }

    pub(super) fn render_as(
        &self,
        numbers: &Numbers<'_>,
        pending: &mut Vec<(NodeId, RefNumber)>,
        limit: usize,
        options: bool,
    ) -> String {
        let mut out = String::new();
        for part in &self.parts {
            let saved = pending.len();
            let text = match part {
                Part::Text(text) => text.clone(),
                Part::PageText(text) if out.trim_start().is_empty() => literal::line_start(text),
                Part::PageText(text) => text.clone(),
                Part::Control(control) => {
                    let number = Some(numbers.preview(control.id, pending));
                    if options {
                        token::control(control, number)
                    } else {
                        token::delta(control, number)
                    }
                }
                Part::Scroll(ids) => ids
                    .iter()
                    .rev()
                    .find_map(|id| numbers.refs.get(id))
                    .map_or_else(String::new, |number| {
                        format!(": deskref scroll down {number}")
                    }),
            };
            let room = limit.saturating_sub(literal::width(&out));
            if literal::width(&text) >= room {
                if let Part::Control(control) = part {
                    let number = numbers.preview(control.id, pending);
                    let head = format!("[{number} ");
                    let role_end = text[head.len()..].find([' ', ']']).unwrap_or(0) + head.len();
                    if room >= literal::width(&text[..role_end]) + 2 {
                        let _ = write!(out, "{}…]", safe_prefix(&text, room - 2));
                    } else {
                        pending.truncate(saved);
                        clip_tail(&mut out, room);
                    }
                } else {
                    out.push_str(&text);
                    truncate_line(&mut out, limit);
                }
                return out;
            }
            out.push_str(&text);
        }
        out
    }
}

fn safe_prefix(text: &str, n: usize) -> &str {
    let end = text
        .char_indices()
        .nth(n)
        .map_or(text.len(), |(index, _)| index);
    let mut prefix = &text[..end];
    if prefix.ends_with('\\') && prefix.chars().rev().take_while(|c| *c == '\\').count() % 2 != 0 {
        prefix = &prefix[..prefix.len() - 1];
    }
    prefix
}

fn truncate_line(out: &mut String, limit: usize) {
    if limit == 0 {
        out.clear();
    } else {
        out.truncate(safe_prefix(out, limit - 1).len());
        out.push('…');
    }
}

fn clip_tail(out: &mut String, room: usize) {
    if room > 0 {
        out.push('…');
    }
}
