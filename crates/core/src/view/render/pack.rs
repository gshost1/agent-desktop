use crate::{Control, Item, NodeId, RefNumber, RoleWord};

use super::{
    body::{Body, indent},
    items::is_form_control,
    line::Line,
    literal,
    numbers::Numbers,
    part::Part,
    token,
};

pub(super) const LINE_WIDTH: usize = 110;
pub(super) const ITEM_WIDTH: usize = 40;

pub(super) struct Pack<'a> {
    depth: usize,
    width: usize,
    tail_is_text: Option<bool>,
    has_form_control: bool,
    line: Line<'a>,
    pending: Vec<(NodeId, RefNumber)>,
}

impl<'a> Pack<'a> {
    pub(super) fn new(depth: usize) -> Self {
        Self {
            depth,
            width: depth,
            tail_is_text: None,
            has_form_control: false,
            line: Line::text(indent(depth)),
            pending: Vec::new(),
        }
    }

    pub(super) fn form_run(&self, items: &[&Item], numbers: &Numbers<'_>) -> (usize, bool) {
        let mut pending = self.pending.clone();
        let mut len = 0;
        let mut has_form_control = false;
        let mut has_text = false;
        let mut width = self.depth;
        let mut tail = None;
        for item in items {
            let (item_width, is_text, is_form) = match item {
                Item::Control(control)
                    if is_form_control(control) || control.role == RoleWord::Button =>
                {
                    (
                        control_width(control, numbers, &mut pending),
                        false,
                        is_form_control(control),
                    )
                }
                Item::Text(text) if !text.text.contains(['\r', '\n']) => {
                    let text = literal::brackets(&text.text);
                    let escaped_width = literal::width(&text);
                    let starts_line = tail.is_none() || wraps(width, tail, escaped_width, true);
                    (text_width(&text, starts_line), true, false)
                }
                _ => break,
            };
            if item_width > ITEM_WIDTH {
                break;
            }
            if wraps(width, tail, item_width, is_text) {
                width = self.depth;
                tail = None;
            }
            width += item_width + separator_width(tail, is_text);
            tail = Some(is_text);
            len += 1;
            has_text |= is_text;
            has_form_control |= is_form;
        }
        (len, has_form_control && has_text)
    }

    pub(super) fn control(&mut self, body: &mut Body<'a, '_>, control: &'a Control) {
        let width = control_width(control, &body.numbers, &mut self.pending);
        if width > ITEM_WIDTH {
            self.flush(body);
            body.push(Line::text(indent(self.depth)).with_control(control));
            return;
        }
        if wraps(self.width, self.tail_is_text, width, false) {
            self.flush(body);
            body.numbers.preview(control.id, &mut self.pending);
        }
        self.add(Part::Control(control), width, false);
        self.has_form_control |= is_form_control(control);
    }

    pub(super) fn try_text(
        &mut self,
        body: &mut Body<'a, '_>,
        value: &str,
        following: &[&Item],
    ) -> bool {
        let text = literal::brackets(value);
        if wraps(self.width, self.tail_is_text, literal::width(&text), true) {
            self.flush(body);
        }
        let width = text_width(&text, self.tail_is_text.is_none());
        if width > ITEM_WIDTH
            || (!self.has_form_control
                && !self.reaches_form_control(&body.numbers, width, following))
        {
            return false;
        }
        self.add(Part::PageText(text), width, true);
        true
    }

    pub(super) fn end_run(&mut self, body: &mut Body<'a, '_>) {
        if self.tail_is_text == Some(true) {
            self.flush(body);
        }
        self.has_form_control = false;
    }

    fn reaches_form_control(
        &self,
        numbers: &Numbers<'_>,
        text_width: usize,
        following: &[&Item],
    ) -> bool {
        let mut width = self.width + separator_width(self.tail_is_text, true) + text_width;
        let mut tail = Some(true);
        let mut pending = self.pending.clone();
        for item in following {
            let (item_width, is_text, is_form) = match item {
                Item::Control(control) => (
                    control_width(control, numbers, &mut pending),
                    false,
                    is_form_control(control),
                ),
                Item::Text(text) => (literal::width(&literal::brackets(&text.text)), true, false),
                Item::Block(_) => break,
            };
            if item_width > ITEM_WIDTH || wraps(width, tail, item_width, is_text) {
                break;
            }
            if is_form {
                return true;
            }
            width += separator_width(tail, is_text) + item_width;
            tail = Some(is_text);
        }
        false
    }

    pub(super) fn flush(&mut self, body: &mut Body<'a, '_>) {
        if self.tail_is_text.is_some() {
            let line = std::mem::replace(&mut self.line, Line::text(indent(self.depth)));
            body.push(line);
        }
        self.width = self.depth;
        self.tail_is_text = None;
        self.has_form_control = false;
        self.pending.clear();
    }

    fn add(&mut self, part: Part<'a>, width: usize, is_text: bool) {
        if let Some(separator) = separator(self.tail_is_text, is_text) {
            self.width += literal::width(separator);
            self.line.parts.push(Part::Text(separator.into()));
        }
        self.line.parts.push(part);
        self.width += width;
        self.tail_is_text = Some(is_text);
    }
}

fn wraps(width: usize, tail: Option<bool>, item_width: usize, is_text: bool) -> bool {
    tail.is_some() && width + separator_width(tail, is_text) + item_width > LINE_WIDTH
}

fn separator_width(tail: Option<bool>, is_text: bool) -> usize {
    separator(tail, is_text).map_or(0, literal::width)
}

fn separator(tail: Option<bool>, is_text: bool) -> Option<&'static str> {
    tail.map(|previous| if previous || is_text { " · " } else { " " })
}

fn control_width(
    control: &Control,
    numbers: &Numbers<'_>,
    pending: &mut Vec<(NodeId, RefNumber)>,
) -> usize {
    let number = numbers.preview(control.id, pending);
    literal::width(&token::control(control, Some(number)))
}

fn text_width(text: &str, starts_line: bool) -> usize {
    if starts_line {
        literal::width(&literal::line_start(text))
    } else {
        literal::width(text)
    }
}
