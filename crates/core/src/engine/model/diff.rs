use super::element_diff::ElementDiff;
use crate::{AppModel, Change, WindowModel};

fn window_records(diff: &mut ElementDiff<'_>, old: &AppModel, new: &AppModel) {
    let held = |model: &AppModel, window: &WindowModel| {
        model.windows.iter().any(|other| other.id == window.id)
    };
    let mut records = Vec::new();
    for window in new.windows.iter().filter(|window| !held(old, window)) {
        records.push(Change::WindowOpened {
            window: WindowModel {
                id: window.id,
                kind: window.kind,
                title: window.title.clone(),
                on_screen: window.on_screen,
                body: diff.prune_block(&window.body),
            },
        });
    }
    for window in old.windows.iter().filter(|window| !held(new, window)) {
        records.push(Change::WindowClosed { id: window.id });
    }
    let pairs: Vec<(&WindowModel, &WindowModel)> = new
        .windows
        .iter()
        .filter_map(|window| {
            Some((
                old.windows.iter().find(|other| other.id == window.id)?,
                window,
            ))
        })
        .collect();
    for (before, after) in &pairs {
        if before.kind != after.kind || before.on_screen != after.on_screen {
            records.push(Change::WindowMeta {
                id: after.id,
                kind: after.kind,
                on_screen: after.on_screen,
            });
        }
    }
    for (before, after) in &pairs {
        if before.title != after.title {
            records.push(Change::Title {
                window: after.id,
                old: before.title.clone(),
                new: after.title.clone(),
            });
        }
    }
    match (&old.menubar, &new.menubar) {
        (Some(before), Some(after)) if before.id == after.id => {}
        (Some(before), Some(after)) => {
            records.push(Change::MenuClosed { id: before.id });
            records.push(Change::MenuOpened {
                menu: diff.prune_block(after),
            });
        }
        (None, Some(after)) => records.push(Change::MenuOpened {
            menu: diff.prune_block(after),
        }),
        (Some(before), None) => records.push(Change::MenuClosed { id: before.id }),
        (None, None) => {}
    }
    if old.truncated != new.truncated {
        records.push(Change::Truncated {
            truncated: new.truncated.clone(),
        });
    }
    diff.records.extend(records);
}

/// The net records that turn `old` into `new`, in the contract's fixed order: window-level records, then element
/// records (new document order, a parent's `Added` before anything placed in it, every `Moved` out of a block
/// before that block's `Removed`), then `Focus`. `new`'s windows must be in the order `settle_window_order` gives.
pub(crate) fn diff(old: &AppModel, new: &AppModel) -> Vec<Change> {
    let mut diff = ElementDiff::new(old, new);
    window_records(&mut diff, old, new);
    diff.element_records(new);
    diff.removed_records(old);
    if old.focused != new.focused {
        diff.records.push(Change::Focus {
            from: old.focused,
            to: new.focused,
        });
    }
    diff.records
}

#[cfg(test)]
#[path = "diff_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "diff_rows_tests.rs"]
mod rows_tests;

#[cfg(test)]
#[path = "diff_property_tests.rs"]
mod property_tests;
