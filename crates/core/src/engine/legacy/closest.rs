use super::name_match::normalize;
use crate::NodeId;

const MIN_SCORE: f64 = 0.25;

fn similarity(query: &str, name: &str) -> f64 {
    let (query, name) = (normalize(query), normalize(name));
    if query.is_empty() || name.is_empty() {
        return 0.0;
    }
    let (short, long) = if query.len() <= name.len() {
        (&query, &name)
    } else {
        (&name, &query)
    };
    if long.contains(short.as_str()) {
        return 0.6 + 0.4 * short.chars().count() as f64 / long.chars().count() as f64;
    }
    let pairs = |text: &str| {
        let chars: Vec<char> = text.chars().collect();
        chars
            .windows(2)
            .map(|pair| (pair[0], pair[1]))
            .collect::<Vec<_>>()
    };
    let (left, mut right) = (pairs(&query), pairs(&name));
    if left.is_empty() || right.is_empty() {
        return 0.0;
    }
    let total = left.len() + right.len();
    let mut shared = 0;
    for pair in &left {
        if let Some(position) = right.iter().position(|other| other == pair) {
            right.swap_remove(position);
            shared += 1;
        }
    }
    2.0 * f64::from(shared) / total as f64
}

pub(super) fn closest(query: &str, labels: &[(NodeId, &str)]) -> Vec<NodeId> {
    let mut scored: Vec<_> = labels
        .iter()
        .map(|&(id, label)| (similarity(query, label), id, label))
        .filter(|(score, _, _)| *score >= MIN_SCORE)
        .collect();
    scored.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut seen = Vec::new();
    let mut picked = Vec::new();
    for (_, id, label) in scored {
        if seen.contains(&label) {
            continue;
        }
        seen.push(label);
        picked.push(id);
        if picked.len() == 3 {
            break;
        }
    }
    picked
}

#[cfg(test)]
#[path = "closest_tests.rs"]
mod tests;
