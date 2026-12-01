use crate::actions::text_range_pick::TextRangePick;

/// The text to select inside an element's value, and the optional context that tells repeated occurrences apart:
/// `before` must end right before the occurrence and `after` must start right after it, ignoring whitespace at the
/// seam.
#[derive(Debug, Clone, Copy)]
pub struct TextRangeQuery<'a> {
    pub text: &'a str,
    pub before: Option<&'a str>,
    pub after: Option<&'a str>,
}

/// Finds the one occurrence of `query.text` in `haystack` that its context allows, counting UTF-16 code units.
/// Overlapping occurrences all count, so "aa" in "aaa" is ambiguous rather than the first one.
pub fn locate_text_range(haystack: &str, query: TextRangeQuery<'_>) -> TextRangePick {
    if query.text.is_empty() {
        return TextRangePick::Missing;
    }
    let matches: Vec<usize> = haystack
        .char_indices()
        .map(|(start, _)| start)
        .filter(|start| haystack[*start..].starts_with(query.text))
        .filter(|start| fits_context(haystack, *start, query))
        .collect();
    match matches.as_slice() {
        [] => TextRangePick::Missing,
        [start] => TextRangePick::Found {
            start: utf16_len(&haystack[..*start]),
            length: utf16_len(query.text),
        },
        _ => TextRangePick::Ambiguous(matches.len()),
    }
}

fn fits_context(haystack: &str, start: usize, query: TextRangeQuery<'_>) -> bool {
    let end = start + query.text.len();
    let before_ok = query
        .before
        .is_none_or(|before| haystack[..start].trim_end().ends_with(before.trim_end()));
    let after_ok = query
        .after
        .is_none_or(|after| haystack[end..].trim_start().starts_with(after.trim_start()));
    before_ok && after_ok
}

fn utf16_len(text: &str) -> usize {
    text.encode_utf16().count()
}

#[cfg(test)]
#[path = "text_range_locate_tests.rs"]
mod tests;
