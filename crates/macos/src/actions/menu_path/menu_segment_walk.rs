use super::menu_delivery::after_input;
use super::menu_open_outcome::OpenOutcome;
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

/// Walks each segment below the menu-bar item. Every level is opened and read
/// while open before its segment is matched, because macOS can materialize,
/// remove, disable or duplicate items when the menu opens.
pub(crate) fn walk_segments<T, O, H>(
    first: T,
    segments: &[String],
    mut open: O,
    mut hydrate: H,
) -> Result<T, AdapterError>
where
    T: Clone,
    O: FnMut(&T, usize) -> Result<OpenOutcome, AdapterError>,
    H: FnMut(&T, &str) -> Result<SegmentLevel<T>, AdapterError>,
{
    let mut item = first;
    let mut input_sent = false;
    for (index, segment) in segments.iter().enumerate().skip(1) {
        let previous = &segments[index - 1];
        let outcome = open(&item, index - 1).map_err(|error| after_input(error, input_sent))?;
        input_sent |= outcome.pressed;
        let level = if outcome.readable {
            hydrate(&item, segment).map_err(|error| after_input(error, input_sent))?
        } else {
            SegmentLevel {
                items: Vec::new(),
                titles: Vec::new(),
                enabled: Vec::new(),
            }
        };
        if level.is_empty() {
            return Err(after_input(
                errors::not_a_submenu(index - 1, previous),
                input_sent,
            ));
        }
        item = pick(&level, index, segment).map_err(|error| after_input(error, input_sent))?;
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
