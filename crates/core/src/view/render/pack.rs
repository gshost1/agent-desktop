use crate::{Control, NodeId, RefNumber};

use super::{
    body::{Body, indent},
    line::Line,
    literal,
    part::Part,
    token,
};

pub(super) const LINE_WIDTH: usize = 110;
pub(super) const ITEM_WIDTH: usize = 40;

pub(super) struct Pack<'a> {
    depth: usize,
    width: usize,
    tail_is_text: Option<bool>,
    line: Line<'a>,
    pending: Vec<(NodeId, RefNumber)>,
}

impl<'a> Pack<'a> {
    pub(super) fn new(depth: usize) -> Self {
        Self {
            depth,
            width: depth,
            tail_is_text: None,
            line: Line::text(indent(depth)),
            pending: Vec::new(),
        }
    }

    pub(super) fn control(&mut self, body: &mut Body<'a, '_>, control: &'a Control) {
        let number = body.numbers.preview(control.id, &mut self.pending);
        let width = literal::width(&token::control(control, Some(number)));
        if width > ITEM_WIDTH && token::page_width(control, number) > ITEM_WIDTH {
            self.flush(body);
            body.push(Line::text(indent(self.depth)).with_control(control));
            return;
        }
        if self.wraps(width, false) {
            self.flush(body);
            body.numbers.preview(control.id, &mut self.pending);
        }
        self.add(Part::Control(control), width, false);
    }

    pub(super) fn text(&mut self, body: &mut Body<'a, '_>, value: &str) {
        let text = literal::brackets(value);
        if self.wraps(literal::width(&text), true) {
            self.flush(body);
        }
        let text = if self.tail_is_text.is_none() {
            literal::line_start(&text)
        } else {
            text
        };
        let width = literal::width(&text);
        self.add(Part::Text(text), width, true);
    }

    pub(super) fn flush(&mut self, body: &mut Body<'a, '_>) {
        if self.tail_is_text.is_some() {
            let line = std::mem::replace(&mut self.line, Line::text(indent(self.depth)));
            body.push(line);
        }
        self.width = self.depth;
        self.tail_is_text = None;
        self.pending.clear();
    }

    fn wraps(&self, width: usize, is_text: bool) -> bool {
        self.separator(is_text)
            .is_some_and(|separator| self.width + literal::width(separator) + width > LINE_WIDTH)
    }

    fn add(&mut self, part: Part<'a>, width: usize, is_text: bool) {
        if let Some(separator) = self.separator(is_text) {
            self.width += literal::width(separator);
            self.line.parts.push(Part::Text(separator.into()));
        }
        self.line.parts.push(part);
        self.width += width;
        self.tail_is_text = Some(is_text);
    }

    fn separator(&self, is_text: bool) -> Option<&'static str> {
        self.tail_is_text
            .map(|previous| if previous || is_text { " · " } else { " " })
    }
}
