use agent_desktop_core::VerbError;

use crate::cli_args::target::QUOTED;

pub(crate) fn words(line: &str) -> Result<Vec<String>, VerbError> {
    let mut words = Vec::new();
    let mut current = String::new();
    let mut delimiter = None;
    let mut protected = false;
    let mut started = false;
    let mut chars = line.chars();
    while let Some(ch) = chars.next() {
        match (delimiter, ch) {
            (Some(quote), ch) if quote == ch => delimiter = None,
            (None, '\'' | '"') => {
                delimiter = Some(ch);
                protected |= !started;
                started = true;
            }
            (None | Some('"'), '\\') => {
                let next = chars
                    .next()
                    .ok_or_else(|| VerbError::usage("unfinished escape"))?;
                if delimiter.is_none() || matches!(next, '"' | '\\' | '$' | '`') {
                    current.push(next);
                } else {
                    current.push(ch);
                    current.push(next);
                }
                protected |= !started;
                started = true;
            }
            (None, ch) if ch.is_whitespace() => {
                if started {
                    push(&mut words, &mut current, protected);
                    protected = false;
                    started = false;
                }
            }
            _ => {
                current.push(ch);
                started = true;
            }
        }
    }
    if delimiter.is_some() {
        return Err(VerbError::usage("unterminated quote"));
    }
    if started {
        push(&mut words, &mut current, protected);
    }
    Ok(words)
}

fn push(words: &mut Vec<String>, current: &mut String, protected: bool) {
    if protected || current.starts_with(QUOTED) {
        current.insert(0, QUOTED);
    }
    words.push(std::mem::take(current));
}
