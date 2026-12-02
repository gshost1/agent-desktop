use std::{
    collections::{BTreeMap, HashSet},
    fmt::Write,
};

use crate::{AppId, AppModel, Change, ChangeSet, NodeId, RefNumber, ReplyRefs, SessionState};

use super::{
    delta::Delta,
    delta_cap::DeltaCap,
    delta_model::DeltaModel,
    literal,
    numbers::{Numbers, assign},
    options::Options,
    picture,
};

pub(crate) fn effects(
    session: &mut dyn SessionState,
    app: &AppId,
    before_model: Option<&AppModel>,
    model: Option<&AppModel>,
    changes: &ChangeSet,
) -> (String, ReplyRefs) {
    let mut delta = Delta {
        numbers: Numbers::new(session, app),
        before: DeltaModel(before_model),
        after: DeltaModel(model),
        target: None,
        identities: Vec::new(),
    };
    let mut out = if changes.overflow {
        delta.outside_cap(changes)
    } else {
        delta.render(changes)
    };
    let identities = delta.identities;
    let printed = delta.numbers.refs;
    let mut refs = finish(session, app, printed, identities);
    if changes.overflow {
        out.push_str("too many changes: full view\n");
        if let Some(model) = model {
            let (view, view_refs) = picture::render(model, session, &[], Options::default());
            out.push_str(&view);
            refs.0.extend(view_refs.0);
        }
    }
    (out, refs)
}

pub(crate) fn outside_cap(
    session: &mut dyn SessionState,
    app: &AppId,
    before_model: Option<&AppModel>,
    model: Option<&AppModel>,
    changes: &ChangeSet,
) -> (String, ReplyRefs) {
    let mut delta = Delta {
        numbers: Numbers::new(session, app),
        before: DeltaModel(before_model),
        after: DeltaModel(model),
        target: None,
        identities: Vec::new(),
    };
    let out = delta.outside_cap(changes);
    let identities = delta.identities;
    let printed = delta.numbers.refs;
    let refs = finish(session, app, printed, identities);
    (out, refs)
}

fn finish(
    session: &mut dyn SessionState,
    app: &AppId,
    printed: BTreeMap<NodeId, RefNumber>,
    identities: Vec<(NodeId, String)>,
) -> ReplyRefs {
    let mut ordered: Vec<_> = printed.into_iter().collect();
    ordered.sort_unstable_by_key(|(_, number)| *number);
    let ids: Vec<_> = ordered.iter().map(|(id, _)| *id).collect();
    let refs = assign(session, app, &ids);
    for (id, identity) in identities {
        if let Some(number) = refs.0.get(&id) {
            session.remember_ref_identity(*number, identity);
        }
    }
    refs
}

impl<'a> Delta<'a, '_> {
    pub(super) fn render(&mut self, changes: &'a ChangeSet) -> String {
        let mut out = String::new();
        let mut cap = DeltaCap::default();
        for change in &changes.records {
            if let Some(line) = self.opened(change) {
                let _ = writeln!(out, "{line}");
            }
        }
        let ordered: Vec<_> = changes
            .records
            .iter()
            .filter(|change| !opened(change))
            .filter(|change| self.own(change) || !churned(change, &changes.churn))
            .collect();
        let ordered: Vec<_> = ordered
            .iter()
            .copied()
            .filter(|change| self.own(change))
            .chain(ordered.iter().copied().filter(|change| !self.own(change)))
            .collect();
        let mut index = 0;
        let mut reordered = HashSet::new();
        let mut hidden = Vec::new();
        while let Some(&record) = ordered.get(index) {
            index += 1;
            if let Some(command) = self.hidden(record) {
                hidden.push((command, categories(record)));
                continue;
            }
            if let Change::Moved { parent, .. } = record {
                if reordered.contains(parent) {
                    continue;
                }
                let moved = ordered
                    .iter()
                    .filter(|record| {
                        matches!(record, Change::Moved { parent: other, .. } if other == parent)
                    })
                    .count();
                let mut staged = self.clone_for_line();
                if let Some(line) = staged.reorder(&ordered, *parent) {
                    reordered.insert(*parent);
                    if cap.accept(&line, [0, 0, 0, 0, moved]) {
                        self.merge(staged);
                        let _ = writeln!(out, "{line}");
                    }
                    continue;
                }
            }
            let mut staged = self.clone_for_line();
            let (line, mut counts) = (staged.record(record), categories(record));
            let Some(line) = line else {
                continue;
            };
            let mut repeats = 1;
            while let Some(&next) = ordered.get(index) {
                let mut following = staged.clone_for_line();
                if categories(next) == counts && following.record(next).as_ref() == Some(&line) {
                    index += 1;
                    repeats += 1;
                } else {
                    break;
                }
            }
            for count in &mut counts {
                *count *= repeats;
            }
            let line = if repeats == 1 {
                line
            } else {
                format!("{line} ×{repeats}")
            };
            if !line.starts_with(['+', '-', '~']) || cap.accept(&line, counts) {
                self.merge(staged);
                let _ = writeln!(out, "{line}");
            }
        }
        if let Some((command, _)) = hidden.first() {
            let command = if hidden.iter().all(|(other, _)| command == other) {
                command.as_str()
            } else {
                "deskref snap"
            };
            let line = format!(
                "… {} in parts not shown: {command}",
                literal::count(hidden.len(), "change")
            );
            let mut counts = [0; 5];
            for (_, categories) in &hidden {
                for (total, count) in counts.iter_mut().zip(categories) {
                    *total += count;
                }
            }
            if cap.accept(&line, counts) {
                let _ = writeln!(out, "{line}");
            }
        }
        if !changes.churn.is_empty() {
            let line = format!(
                "~ also changing on its own: {} (not listed)",
                literal::count(changes.churn.len(), "place")
            );
            if cap.accept(&line, [0; 5]) {
                let _ = writeln!(out, "{line}");
            }
        }
        if let Some(summary) = cap.summary() {
            let _ = writeln!(out, "{summary}");
        }
        if out.is_empty() {
            out.push_str("no visible page change\n");
        }
        out
    }
}

fn opened(change: &Change) -> bool {
    matches!(
        change,
        Change::WindowOpened { .. } | Change::MenuOpened { .. }
    )
}

fn categories(change: &Change) -> [usize; 5] {
    match change {
        Change::Text { .. } => [1, 0, 0, 0, 0],
        Change::Added { .. } => [0, 1, 0, 0, 0],
        Change::Removed { .. } => [0, 0, 1, 0, 0],
        Change::Moved { .. } => [0, 0, 0, 0, 1],
        _ => [0, 0, 0, 1, 0],
    }
}

fn churned(change: &Change, churn: &[crate::NodeId]) -> bool {
    let id = match change {
        Change::Added { item, .. } => crate::view::render::delta_model::item_id(item),
        Change::Removed { id, .. }
        | Change::Replaced { id, .. }
        | Change::BlockMeta { id, .. }
        | Change::WindowMeta { id, .. }
        | Change::Text { id, .. }
        | Change::Value { id, .. }
        | Change::States { id, .. }
        | Change::Moved { id, .. }
        | Change::WindowClosed { id }
        | Change::MenuClosed { id } => *id,
        Change::Title { window, .. } => *window,
        Change::WindowOpened { window } => window.id,
        Change::MenuOpened { menu } => menu.id,
        Change::Truncated { .. } | Change::Focus { .. } => return false,
    };
    churn.contains(&id)
}
