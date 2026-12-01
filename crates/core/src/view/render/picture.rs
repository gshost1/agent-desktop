use std::fmt::Write;

use crate::{
    AppModel, NodeId, RefusalCode, ReplyRefs, SessionState, Truncation, VerbError, WindowKind,
};

use super::{
    body::Body,
    cut::{Cut, footer},
    header,
    index::Index,
    line::Line,
    literal,
    numbers::{Numbers, assign, remember},
    options::Options,
};

#[cfg(test)]
#[path = "picture_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "picture_review_tests.rs"]
mod review_tests;

#[cfg(test)]
#[path = "picture_outline_tests.rs"]
mod outline_tests;

pub(crate) fn validate_root(model: &AppModel, options: Options) -> Result<(), VerbError> {
    if let Some(root) = options.root
        && Index::view(
            model,
            header::window(model, options).map(|(_, window)| window),
        )
        .controls
        .get(&root)
        .is_none_or(|control| !control.state.visible)
    {
        return Err(VerbError::refusal(
            RefusalCode::StaleRef,
            "Target is no longer available",
        ));
    }
    Ok(())
}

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
        title: "",
        nested: false,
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
    if let Some((_, window)) = window {
        plan.title = &window.title;
        if let Some(root) = options.root {
            let index = Index::view(model, Some(window));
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
        } else if window.kind == WindowKind::Window {
            plan.block(&window.body, 0);
        }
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
    let body = &plan.lines;
    let from = options.from.unwrap_or(1).saturating_sub(1);
    let start = usize::try_from(from).unwrap_or(usize::MAX).min(body.len());
    let end = options
        .to
        .map_or(body.len(), |to| {
            usize::try_from(to).unwrap_or(usize::MAX).min(body.len())
        })
        .max(start);
    printed.section(&mut out, &body[start..end], start, options);
    if end < body.len() {
        printed.cuts.push(Cut::new(
            body.len() - end,
            "line",
            format!("deskref snap --from {}", end + 1),
        ));
    }
    if let Some(truncated) = &model.truncated {
        out.push_str(&truncation(truncated));
    }
    out.push_str(&footer(printed.lines, printed.chars, &printed.cuts));
    let ordered = printed.ordered;
    let refs = assign(session, &model.app, &ordered);
    let index = Index::view(model, window.map(|(_, window)| window));
    for (id, number) in &refs.0 {
        if let Some(control) = index.controls.get(id) {
            remember(session, *number, control);
        }
    }
    (out, refs)
}

pub(super) fn truncation(truncated: &Truncation) -> String {
    format!(
        "not read: part of the app past the engine budget ({} nodes read); deskref find <text> searches all of it\n",
        grouped(truncated.nodes_read)
    )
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
    fn section(&mut self, out: &mut String, lines: &[Line<'_>], offset: usize, options: Options) {
        let mut first_cut = None;
        let mut omitted = 0;
        for (index, line) in lines.iter().enumerate() {
            let mut pending = Vec::new();
            let mut text = line.render(&self.numbers, &mut pending, usize::MAX);
            let mut width = literal::width(&text) + 1;
            let clipped = width > self.limit && self.limit > 1;
            if clipped {
                pending.clear();
                text = line.render(&self.numbers, &mut pending, self.limit.saturating_sub(1));
                width = literal::width(&text) + 1;
            }
            let command = || {
                if options.from.is_some() || options.to.is_some() {
                    format!("deskref snap --from {}", offset + index + 1)
                } else {
                    "deskref snap --all".into()
                }
            };
            if !clipped && (first_cut.is_some() || width > self.remaining || text.trim().is_empty())
            {
                first_cut.get_or_insert_with(|| (out.len(), self.cuts.len(), command()));
                omitted += 1;
                continue;
            }
            if clipped {
                let command = if line.cuts.iter().any(|cut| cut.kind == "paragraph") {
                    "deskref read"
                } else {
                    "deskref snap --all"
                };
                self.cuts.push(Cut::new(1, "line", command));
            }
            let _ = writeln!(out, "{text}");
            self.ordered.extend(pending.iter().map(|(id, _)| *id));
            self.numbers.accept(pending);
            self.remaining = self.remaining.saturating_sub(width);
            self.lines += 1;
            self.chars += width;
            self.cuts.extend(line.cuts.iter().cloned());
        }
        if let Some((position, cut_index, command)) = first_cut {
            let marker = format!("… {}: {command}\n", literal::count(omitted, "more line"));
            out.insert_str(position, &marker);
            self.lines += 1;
            self.chars += literal::width(&marker);
            self.cuts
                .insert(cut_index, Cut::new(omitted, "line", command));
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
