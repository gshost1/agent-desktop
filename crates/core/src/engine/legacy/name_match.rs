pub(crate) fn normalize(text: &str) -> String {
    let collapsed = text
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    collapsed.trim_end_matches([':', '*']).trim_end().to_owned()
}

pub(crate) fn rank(name: &str, description: Option<&str>, query: &str) -> Option<usize> {
    if query.is_empty() {
        return None;
    }
    let name = normalize(name);
    let description = description.map(normalize).unwrap_or_default();
    if name == query {
        Some(0)
    } else if description == query {
        Some(1)
    } else if name.starts_with(query) && boundary_after(&name, query.len()) {
        Some(2)
    } else if contains_words(&name, query) {
        Some(3)
    } else if contains_words(&description, query) {
        Some(4)
    } else {
        None
    }
}

pub(crate) fn scope_rank(name: &str, value: Option<&str>, query: &str) -> Option<u8> {
    if query.is_empty() {
        return None;
    }
    [Some(name), value]
        .into_iter()
        .flatten()
        .map(normalize)
        .filter_map(|text| {
            if text == query {
                Some(1)
            } else if contains_words(&text, query) {
                Some(2)
            } else if text.contains(query) {
                Some(3)
            } else {
                None
            }
        })
        .min()
}

fn contains_words(haystack: &str, query: &str) -> bool {
    haystack.match_indices(query).any(|(start, _)| {
        let before = haystack[..start].chars().next_back();
        before.is_none_or(|c| !c.is_alphanumeric()) && boundary_after(haystack, start + query.len())
    })
}

fn boundary_after(haystack: &str, end: usize) -> bool {
    haystack[end..]
        .chars()
        .next()
        .is_none_or(|c| !c.is_alphanumeric())
}

#[cfg(test)]
#[path = "name_match_tests.rs"]
mod tests;
