use super::menu_path_errors as errors;
use agent_desktop_core::AdapterError;
use agent_desktop_core::actions::{menu_pick::MenuPick, menu_title_match::pick_menu_item};

pub(crate) struct SegmentLevel<T> {
    pub(crate) items: Vec<T>,
    pub(crate) titles: Vec<String>,
    pub(crate) enabled: Vec<bool>,
}

impl<T> SegmentLevel<T> {
    pub(crate) fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

/// Walks each segment below the menu-bar item. Before a missing segment is
/// refused, that level's parent is opened once and the level is read again,
/// because macOS menu items can be materialized only while their menu is open.
pub(crate) fn walk_segments<T, R, O, H>(
    first: T,
    segments: &[String],
    mut read: R,
    mut open: O,
    mut hydrate: H,
) -> Result<T, AdapterError>
where
    T: Clone,
    R: FnMut(&T) -> Result<SegmentLevel<T>, AdapterError>,
    O: FnMut(&T) -> Result<bool, AdapterError>,
    H: FnMut(&T, &str) -> Result<SegmentLevel<T>, AdapterError>,
{
    let mut item = first;
    for (index, segment) in segments.iter().enumerate().skip(1) {
        let previous = &segments[index - 1];
        let level = read(&item)?;
        let level = if needs_hydration(&level.titles, segment) && open(&item)? {
            hydrate(&item, segment)?
        } else {
            level
        };
        if level.is_empty() {
            return Err(errors::not_a_submenu(index - 1, previous));
        }
        item = pick(&level, index, segment)?;
    }
    Ok(item)
}

pub(crate) fn needs_hydration(titles: &[String], segment: &str) -> bool {
    titles.is_empty() || pick_menu_item(&title_refs(titles), segment) == MenuPick::Missing
}

fn title_refs(titles: &[String]) -> Vec<&str> {
    titles.iter().map(String::as_str).collect()
}

fn pick<T: Clone>(level: &SegmentLevel<T>, index: usize, segment: &str) -> Result<T, AdapterError> {
    match pick_menu_item(&title_refs(&level.titles), segment) {
        MenuPick::Found(found) => {
            if !level.enabled.get(found).copied().unwrap_or(true) {
                return Err(errors::segment_disabled(index, segment));
            }
            Ok(level.items[found].clone())
        }
        MenuPick::Missing => Err(errors::segment_missing(index, segment, &level.titles)),
        MenuPick::Ambiguous(hits) => Err(errors::segment_ambiguous(
            index,
            segment,
            hits.iter().map(|hit| level.titles[*hit].clone()).collect(),
        )),
    }
}

#[cfg(test)]
#[path = "menu_segment_walk_tests.rs"]
mod tests;
