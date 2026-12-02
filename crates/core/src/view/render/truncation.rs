use crate::Truncation;

use super::literal;

pub(super) fn note(truncated: &Truncation) -> String {
    format!(
        "not read: {} ({} nodes read)\n",
        literal::one_line(&truncated.reason),
        grouped(truncated.nodes_read)
    )
}

fn grouped(n: u32) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}
