use crate::actions::menu_pick::MenuPick;

const ELLIPSES: [&str; 2] = ["\u{2026}", "..."];

/// Picks the item a menu-path segment names: an exact title match first, then a match that ignores case, then
/// one that also ignores a trailing ellipsis on either side. The first stage with any match decides; two or more
/// matches there are ambiguous rather than guessed.
pub fn pick_menu_item(titles: &[&str], segment: &str) -> MenuPick {
    let stages: [fn(&str, &str) -> bool; 3] = [exact, ignoring_case, ignoring_ellipsis];
    for stage in stages {
        let hits: Vec<usize> = titles
            .iter()
            .enumerate()
            .filter(|(_, title)| stage(title, segment))
            .map(|(index, _)| index)
            .collect();
        match hits.as_slice() {
            [] => continue,
            [only] => return MenuPick::Found(*only),
            _ => return MenuPick::Ambiguous(hits),
        }
    }
    MenuPick::Missing
}

fn exact(title: &str, segment: &str) -> bool {
    !segment.is_empty() && title == segment
}

fn ignoring_case(title: &str, segment: &str) -> bool {
    !segment.is_empty() && title.to_lowercase() == segment.to_lowercase()
}

fn ignoring_ellipsis(title: &str, segment: &str) -> bool {
    let title = strip_ellipsis(title.trim_end());
    let segment = strip_ellipsis(segment.trim_end());
    ignoring_case(title.trim_end(), segment.trim_end())
}

fn strip_ellipsis(text: &str) -> &str {
    ELLIPSES
        .iter()
        .find_map(|ellipsis| text.strip_suffix(ellipsis))
        .unwrap_or(text)
}

#[cfg(test)]
#[path = "menu_title_match_tests.rs"]
mod tests;
