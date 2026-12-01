use std::fmt::Write;

use super::{cut::footer, literal};

pub(crate) fn render(text: &str) -> String {
    let mut out = String::new();
    let mut lines = 0;
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        let _ = writeln!(out, "{}", literal::line_start(&literal::brackets(line)));
        lines += 1;
    }
    out.push_str(&footer(lines, literal::width(&out), &[]));
    out
}
