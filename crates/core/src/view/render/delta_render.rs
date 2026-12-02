use std::{collections::HashSet, fmt::Write};

use crate::{Change, ChangeSet};

use super::{delta::Delta, delta_cap::DeltaCap, literal};

impl<'a> Delta<'a, '_> {
    pub(super) fn render(&mut self, changes: &'a ChangeSet) -> String {
        let mut out = self.outside_cap(changes);
        let mut cap = DeltaCap::default();
        let mut folded_churn = HashSet::new();
        let ordered: Vec<_> = changes
            .records
            .iter()
            .filter(|change| !is_lifecycle(change))
            .filter(|change| {
                if self.own(change) || !churned(change, &changes.churn) {
                    true
                } else {
                    if renderable(change, self) {
                        folded_churn.insert(churn_id(change));
                    }
                    false
                }
            })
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
        if !folded_churn.is_empty() {
            let line = format!(
                "~ also changing on its own: {} (not listed)",
                literal::count(folded_churn.len(), "place")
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

pub(super) fn is_lifecycle(change: &Change) -> bool {
    matches!(
        change,
        Change::WindowOpened { .. }
            | Change::MenuOpened { .. }
            | Change::WindowClosed { .. }
            | Change::MenuClosed { .. }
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
    churn.contains(&churn_id(change))
}

fn churn_id(change: &Change) -> crate::NodeId {
    match change {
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
        Change::Truncated { .. } | Change::Focus { .. } => crate::NodeId(0),
    }
}

fn renderable(change: &Change, delta: &Delta<'_, '_>) -> bool {
    match change {
        Change::BlockMeta { id, label, .. } => delta
            .before
            .block(*id)
            .is_none_or(|before| before.label != *label),
        Change::Focus { to, .. } => to.is_some(),
        _ => true,
    }
}
