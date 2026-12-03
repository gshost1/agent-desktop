const PREFIXES: &[&str] = &[
    "#",
    "--",
    "- ",
    "…",
    "page ",
    "table ",
    "list ",
    "dialog ",
    "alert ",
    "frame ",
    "frames:",
    "not read:",
    "app ",
    "menubar:",
    "window ",
    "sheet ",
    "menu ",
    "popover ",
    "apps ",
    "opened ",
    "closed ",
    "notes:",
];

pub(crate) fn width(text: &str) -> usize {
    text.chars().count()
}

pub(crate) fn count(n: usize, word: &str) -> String {
    let suffix = if n == 1 {
        ""
    } else if word == "match" {
        "es"
    } else {
        "s"
    };
    format!("{n} {word}{suffix}")
}

pub(crate) fn cap(text: &str, limit: usize) -> String {
    let mut prefix: String = text.chars().take(limit).collect();
    if prefix.len() < text.len() {
        prefix.push('…');
    }
    prefix
}

pub(crate) fn line_start(text: &str) -> String {
    if PREFIXES.iter().any(|prefix| text.starts_with(prefix)) {
        format!(r"\{text}")
    } else {
        text.to_owned()
    }
}

pub(crate) fn brackets(text: &str) -> String {
    escape(text, "[]")
}

pub(crate) fn label(text: &str) -> String {
    brackets(&plain_label(text))
}

pub(crate) fn plain_label(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub(crate) fn one_line(text: &str) -> String {
    text.replace("\r\n", "\n").replace(['\r', '\n'], "⏎")
}

pub(crate) fn quote(text: &str) -> String {
    format!("\"{}\"", escape(text, "\\\"[]"))
}

pub(crate) fn option(text: &str) -> String {
    escape(&cap(&plain_label(text), 40), "|[]")
}

fn escape(text: &str, chars: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for ch in text.chars() {
        if chars.contains(ch) {
            escaped.push('\\');
        }
        escaped.push(ch);
    }
    escaped
}
