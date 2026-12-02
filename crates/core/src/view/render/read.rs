use std::fmt::Write;

use crate::Truncation;

use super::{cut::footer, literal, truncation};

pub(crate) fn render(text: &str, truncated: Option<&Truncation>) -> String {
    let mut out = String::new();
    let mut lines = 0;
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        let _ = writeln!(out, "{}", literal::line_start(&literal::brackets(line)));
        lines += 1;
    }
    let chars = literal::width(&out);
    if let Some(truncated) = truncated {
        out.push_str(&truncation::note(truncated));
    }
    out.push_str(&footer(lines, chars, &[]));
    out
}
