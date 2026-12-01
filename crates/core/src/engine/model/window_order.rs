use crate::AppModel;
use std::collections::HashMap;

/// Puts `new`'s windows in the order `apply` rebuilds: windows not in `old` first, in their projected order,
/// then the windows `old` already had, in `old`'s order. A change of stacking order alone is not a model change.
pub(crate) fn settle_window_order(old: &AppModel, new: &mut AppModel) {
    let old_positions: HashMap<_, _> = old
        .windows
        .iter()
        .enumerate()
        .map(|(position, window)| (window.id, position))
        .collect();
    new.windows.sort_by_key(|window| {
        old_positions
            .get(&window.id)
            .map_or((0, 0), |position| (1, *position))
    });
}
