/// Where one occurrence of a text sits inside a longer text, in UTF-16 code units (the unit accessibility text
/// ranges count in), or why no single occurrence was picked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TextRangePick {
    Found { start: usize, length: usize },
    Missing,
    Ambiguous(usize),
}
