use std::collections::BTreeMap;

use crate::{AppId, NodeId, RefNumber, RefOwner, ReplyRefs, SessionState};

#[derive(Clone)]
pub(super) struct Numbers<'a> {
    session: &'a dyn SessionState,
    app: &'a AppId,
    next: RefNumber,
    pub(super) refs: BTreeMap<NodeId, RefNumber>,
}

impl<'a> Numbers<'a> {
    pub(super) fn new(session: &'a dyn SessionState, app: &'a AppId) -> Self {
        Self {
            session,
            app,
            next: session.next_number(),
            refs: BTreeMap::new(),
        }
    }

    pub(super) fn preview(&self, id: NodeId, pending: &mut Vec<(NodeId, RefNumber)>) -> RefNumber {
        if let Some(number) = self.refs.get(&id) {
            return *number;
        }
        if let Some((_, number)) = pending.iter().find(|(node, _)| *node == id) {
            return *number;
        }
        let number = self
            .session
            .existing(&owner(self.app, id))
            .unwrap_or_else(|| {
                let staged = pending
                    .iter()
                    .filter(|(node, _)| self.session.existing(&owner(self.app, *node)).is_none())
                    .count();
                offset(self.next, staged)
            });
        pending.push((id, number));
        number
    }

    pub(super) fn accept(&mut self, pending: Vec<(NodeId, RefNumber)>) {
        let staged = pending
            .iter()
            .filter(|(id, _)| self.session.existing(&owner(self.app, *id)).is_none())
            .count();
        self.next = offset(self.next, staged);
        self.refs.extend(pending);
    }

    pub(super) fn existing(&self, id: NodeId) -> Option<RefNumber> {
        self.refs
            .get(&id)
            .copied()
            .or_else(|| self.session.existing(&owner(self.app, id)))
    }
}

fn offset(next: RefNumber, count: usize) -> RefNumber {
    RefNumber(if next.0 == 0 {
        0
    } else {
        next.0.checked_add(count as u64).unwrap_or_default()
    })
}

pub(super) fn owner(app: &AppId, id: NodeId) -> RefOwner {
    RefOwner {
        app: app.clone(),
        id,
    }
}

pub(super) fn assign(session: &mut dyn SessionState, app: &AppId, ordered: &[NodeId]) -> ReplyRefs {
    let mut refs = ReplyRefs::default();
    for &id in ordered {
        refs.0
            .entry(id)
            .or_insert_with(|| session.number(&owner(app, id)));
    }
    refs
}

pub(super) fn remember(
    session: &mut dyn SessionState,
    number: RefNumber,
    control: &crate::Control,
) {
    session.remember_ref_identity(number, super::token::identity(control, Some(number)));
}
