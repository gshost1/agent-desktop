use crate::{ActionOutcome, AppModel, Settle, view::render::action::settle_line};

use super::reply_refs::ReplyRefs;

#[derive(Debug, Default)]
pub struct ActionReply {
    pub outcomes: Vec<ActionOutcome>,
    pub refs: ReplyRefs,
    pub(crate) receipt: String,
    pub(crate) notes: String,
    pub(crate) effects: String,
    pub(crate) view: Option<AppModel>,
    pub(crate) caller_deadline: bool,
}

impl ActionReply {
    pub(crate) fn text(&self) -> String {
        let settle = self
            .outcomes
            .last()
            .map_or("", |outcome| match outcome.settle {
                Settle::Quiet { .. } => "",
                settle => settle_line(settle, self.caller_deadline),
            });
        format!("{}\n{settle}{}{}", self.receipt, self.notes, self.effects)
    }

    pub(crate) fn digest(&self) -> String {
        self.effects.lines().next().map_or_else(
            || self.receipt.clone(),
            |effect| format!("{}; {effect}", self.receipt),
        )
    }
}
