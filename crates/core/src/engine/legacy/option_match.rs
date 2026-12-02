use super::name_match::normalize;

pub(super) fn matching(options: &[String], query: &str) -> Vec<String> {
    let query = normalize(query);
    if query.is_empty() {
        return Vec::new();
    }
    let mut best = usize::MAX;
    let mut matches = Vec::new();
    for candidate in options {
        let Some(rank) = rank(candidate, &query) else {
            continue;
        };
        if rank < best {
            best = rank;
            matches.clear();
        }
        if rank == best {
            matches.push(candidate.clone());
        }
    }
    matches
}

fn rank(candidate: &str, query: &str) -> Option<usize> {
    let candidate = normalize(candidate);
    if candidate == query || slash_token(&candidate, query) {
        Some(0)
    } else if contains_words(&candidate, query) {
        Some(1)
    } else if candidate.starts_with(query) && boundary_after(&candidate, query.len()) {
        Some(2)
    } else if candidate.contains(query) {
        Some(3)
    } else {
        None
    }
}

fn slash_token(candidate: &str, query: &str) -> bool {
    candidate
        .split('/')
        .any(|part| part.trim() == query && part.trim() != candidate)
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
#[path = "option_match_tests.rs"]
mod tests;
