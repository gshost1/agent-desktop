use std::fmt::Write;

use crate::{AppModel, NodeId, ReplyRefs, SessionState, WindowKind};

use super::{
    body::Body,
    cut::{Cut, footer},
    header,
    index::Index,
    line::Line,
    literal,
    numbers::{Numbers, assign},
    options::Options,
};

#[cfg(test)]
#[path = "picture_tests.rs"]
mod tests;

pub(crate) fn render(
    model: &AppModel,
    session: &mut dyn SessionState,
    notes: &[String],
    options: Options,
) -> (String, ReplyRefs) {
    let window = header::window(model, options);
    let mut out = header::print(model, window, notes);
    let mut plan = Body {
        lines: Vec::new(),
        numbers: Numbers::new(session, &model.app),
        options,
    };
    if options.root.is_none() {
        for modal in model
            .windows
            .iter()
            .filter(|window| window.on_screen && window.kind != WindowKind::Window)
        {
            plan.modal(modal.kind, &modal.title, &modal.body);
        }
    }
    let modal_len = plan.lines.len();
    if let Some(root) = options.root {
        let index = Index::new(model);
        if let Some(control) = index
            .controls
            .get(&root)
            .filter(|control| control.state.visible)
        {
            plan.push(Line::text("").with_control(control));
            if let Some(block) = index.held.get(&root) {
                plan.held(block, 2);
            }
        }
    } else if let Some((_, window)) = window.filter(|(_, window)| window.kind == WindowKind::Window)
    {
        plan.block(&window.body, 0);
    }
    let mut printed = Printed {
        numbers: Numbers::new(session, &model.app),
        ordered: Vec::new(),
        cuts: Vec::new(),
        limit: options.chars.unwrap_or(usize::MAX),
        remaining: options.chars.unwrap_or(usize::MAX),
        lines: 0,
        chars: 0,
    };
    printed.section(&mut out, &plan.lines[..modal_len], 0, None, false);
    let body = &plan.lines[modal_len..];
    let from = options.from.unwrap_or(1).saturating_sub(1);
    let start = usize::try_from(from).unwrap_or(usize::MAX).min(body.len());
    let end = options
        .to
        .map_or(body.len(), |to| {
            usize::try_from(to).unwrap_or(usize::MAX).min(body.len())
        })
        .max(start);
    printed.section(&mut out, &body[start..end], start, Some(options), true);
    if end < body.len() {
        printed.cuts.push(Cut::new(
            body.len() - end,
            "line",
            format!("deskref snap --from {}", end + 1),
        ));
    }
    if let Some(truncated) = &model.truncated {
        let _ = writeln!(
            out,
            "not read: part of the app past the engine budget ({} nodes read); deskref find <text> searches all of it",
            grouped(truncated.nodes_read)
        );
    }
    out.push_str(&footer(printed.lines, printed.chars, &printed.cuts));
    let ordered = printed.ordered;
    let refs = assign(session, &model.app, &ordered);
    (out, refs)
}

struct Printed<'a> {
    numbers: Numbers<'a>,
    ordered: Vec<NodeId>,
    cuts: Vec<Cut>,
    limit: usize,
    remaining: usize,
    lines: usize,
    chars: usize,
}

impl Printed<'_> {
    fn section(
        &mut self,
        out: &mut String,
        lines: &[Line<'_>],
        offset: usize,
        options: Option<Options>,
        body: bool,
    ) {
        for (index, line) in lines.iter().enumerate() {
            let mut pending = Vec::new();
            let mut text = line.render(&self.numbers, &mut pending, usize::MAX);
            let mut width = literal::width(&text) + 1;
            let clipped = width > self.limit;
            if clipped {
                pending.clear();
                text = line.render(&self.numbers, &mut pending, self.limit.saturating_sub(1));
                width = literal::width(&text) + 1;
            }
            let next = offset + index + 1;
            let command = options
                .filter(|options| options.from.is_some() || options.to.is_some())
                .map_or_else(
                    || "deskref snap --all".into(),
                    |_| format!("deskref snap --from {next}"),
                );
            if width > self.remaining || text.trim().is_empty() {
                let remainder = lines.len() - index;
                let marker = format!("… {}: {command}", literal::count(remainder, "more line"));
                let _ = writeln!(out, "{marker}");
                if body {
                    self.lines += 1;
                    self.chars += literal::width(&marker) + 1;
                }
                self.cuts.push(Cut::new(remainder, "line", command));
                break;
            }
            if clipped {
                self.cuts.push(Cut::new(1, "line", command));
            }
            let _ = writeln!(out, "{text}");
            self.ordered.extend(pending.iter().map(|(id, _)| *id));
            self.numbers.accept(pending);
            self.remaining -= width;
            if body {
                self.lines += 1;
                self.chars += width;
            }
            self.cuts.extend(line.cuts.iter().cloned());
        }
    }
}

fn grouped(n: u32) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}
