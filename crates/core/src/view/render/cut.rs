use super::literal;

#[derive(Clone)]
pub(super) struct Cut {
    pub(super) count: usize,
    pub(super) kind: &'static str,
    pub(super) command: String,
}

impl Cut {
    pub(super) fn new(count: usize, kind: &'static str, command: impl Into<String>) -> Self {
        Self {
            count,
            kind,
            command: command.into(),
        }
    }
}

pub(super) fn footer(lines: usize, chars: usize, cuts: &[Cut]) -> String {
    let chars = if chars < 1_000 {
        chars.to_string()
    } else {
        format!("{:.1}k", chars as f64 / 1_000.0)
    };
    let prefix = format!("-- {}, {chars} chars", literal::count(lines, "line"));
    if cuts.is_empty() {
        return format!("{prefix}, all shown\n");
    }
    let mut counts: Vec<(&str, usize)> = Vec::new();
    let mut suggestions = Vec::new();
    for cut in cuts {
        if let Some((_, count)) = counts.iter_mut().find(|(kind, _)| *kind == cut.kind) {
            *count += cut.count;
        } else {
            counts.push((cut.kind, cut.count));
        }
        if !suggestions.contains(&cut.command.as_str()) {
            suggestions.push(&cut.command);
        }
    }
    let counts: Vec<_> = counts
        .into_iter()
        .map(|(kind, count)| literal::count(count, kind))
        .collect();
    format!(
        "{prefix}; cut: {}; more: {}\n",
        counts.join(", "),
        suggestions.join(" | ")
    )
}
