use serde_json::Value;

use crate::{
    Anchor, EngineLocator, RefusalCode, Target,
    view::render::{literal, token},
};

use super::refusal_parts::RefusalParts;

pub(crate) fn message(code: RefusalCode, parts: &RefusalParts<'_>) -> String {
    if let Some((control, number)) = parts.control {
        let identity = token::identity(control, number);
        let delta = token::delta(control, number);
        let operation = detail_str(parts.details, "operation").unwrap_or("action");
        match code {
            RefusalCode::ElementDisabled => return format!("{delta} is disabled"),
            RefusalCode::ElementReadonly => {
                let mut stateless = control.clone();
                stateless.value = None;
                return format!("{} is read-only", token::delta(&stateless, number));
            }
            RefusalCode::ElementHidden => return format!("{identity} is not visible"),
            RefusalCode::ElementZeroSize => {
                return format!("{identity} has no size on screen");
            }
            RefusalCode::ElementNotPressable => return format!("{identity} takes no input"),
            RefusalCode::NotEditable => return format!("{identity} takes no text"),
            RefusalCode::ActionNotSupported => {
                return format!("{identity} takes no {operation}");
            }
            RefusalCode::ActionFailed => {
                let app = app_name(parts);
                return format!("{app} refused the {operation} on {identity}");
            }
            RefusalCode::OptionUnavailable => {
                let option = detail_string(parts.details, "option").unwrap_or_default();
                let options = detail_strings(parts.details, "options")
                    .or_else(|| control.state.options.clone())
                    .unwrap_or_default()
                    .iter()
                    .map(|option| literal::option(option))
                    .collect::<Vec<_>>()
                    .join(" | ");
                return format!(
                    "{identity} has no option {}; options: {options}",
                    quoted(&option)
                );
            }
            RefusalCode::OptionAmbiguous => {
                let option = detail_string(parts.details, "option").unwrap_or_default();
                let matches = detail_strings(parts.details, "matches").unwrap_or_default();
                let matches = matches
                    .iter()
                    .map(|option| literal::option(option))
                    .collect::<Vec<_>>()
                    .join(", ");
                return format!(
                    "{} options of {identity} match {}: {matches}",
                    detail_count(parts.details, &["matches"]).unwrap_or(0),
                    quoted(&option)
                );
            }
            _ => {}
        }
    }
    match code {
        RefusalCode::LocateNotFound => locate_not_found(parts.target),
        RefusalCode::LocateAmbiguous => locate_ambiguous(parts),
        RefusalCode::LocateNthOutOfRange => locate_nth(parts),
        RefusalCode::LocateScopeNotFound => {
            format!("no text {} to look near", quoted(&scope_text(parts.target)))
        }
        RefusalCode::DeadlineBeforeSend => "the time limit ran out before anything was sent".into(),
        RefusalCode::RefMalformed => {
            let reference = detail_string(parts.details, "ref")
                .or_else(|| detail_string(parts.details, "target"))
                .unwrap_or_default();
            format!("{} is not a ref; refs look like e12", quoted(&reference))
        }
        RefusalCode::StaleRef => parts.stale_number.map_or_else(
            || "the element is gone".into(),
            |number| format!("{number} is gone"),
        ),
        RefusalCode::AppNotFound => {
            let name = detail_string(parts.details, "name").unwrap_or_default();
            let running = detail_strings(parts.details, "running")
                .unwrap_or_default()
                .join(", ");
            format!("no app named {}; running: {running}", quoted(&name))
        }
        RefusalCode::WindowNotFound => {
            let app = app_name(parts);
            let window = detail_string(parts.details, "window")
                .or_else(|| detail_count(parts.details, &["window"]).map(|n| n.to_string()))
                .unwrap_or_default();
            let count = detail_count(parts.details, &["count", "window_count"])
                .map_or_else(String::new, |count| count.to_string());
            format!("{app} has no window {window}; it has {count}")
        }
        RefusalCode::MenuPathNotFound => "menu path not found".into(),
        RefusalCode::PermDenied => "Accessibility is off for this terminal".into(),
        RefusalCode::AppUnresponsive => format!("{} did not answer in 5s", app_name(parts)),
        RefusalCode::ActionFailed => "the action failed".into(),
        RefusalCode::ActionNotSupported => "the action is not supported".into(),
        RefusalCode::Timeout => {
            format!("the time limit ran out while reading {}", app_name(parts))
        }
        RefusalCode::InvalidArgs | RefusalCode::PolicyDenied | RefusalCode::Internal => {
            parts.raw.to_owned()
        }
        RefusalCode::PlatformNotSupported => "snap needs macOS".into(),
        RefusalCode::ElementDisabled
        | RefusalCode::ElementHidden
        | RefusalCode::ElementReadonly
        | RefusalCode::ElementZeroSize
        | RefusalCode::ElementNotPressable
        | RefusalCode::NotEditable
        | RefusalCode::OptionUnavailable
        | RefusalCode::OptionAmbiguous => "the element is not actionable".into(),
    }
}

fn locate_not_found(target: Option<&Target>) -> String {
    if let Some(Target::Block { label }) = target {
        return format!("no scrollable block is labelled {}", quoted(label));
    }
    format!("no control matches {}", target_text(target))
}

fn locate_ambiguous(parts: &RefusalParts<'_>) -> String {
    let count = if parts.candidates == 0 {
        detail_count(parts.details, &["matches", "match_count", "count"]).unwrap_or(0)
    } else {
        parts.candidates
    };
    if let Some(Target::Block { label }) = parts.target {
        return format!(
            "{} are labelled {}",
            literal::count(count, "block"),
            quoted(label)
        );
    }
    format!(
        "{} match {}",
        literal::count(count, "control"),
        target_text(parts.target)
    )
}

fn locate_nth(parts: &RefusalParts<'_>) -> String {
    let (name, nth) = match parts.target {
        Some(Target::Locate {
            locator: EngineLocator::Match { name, nth, .. },
        }) => (name.clone().unwrap_or_default(), nth.unwrap_or_default()),
        _ => (String::new(), 0),
    };
    let matches = detail_count(parts.details, &["matches", "match_count", "count"])
        .unwrap_or(parts.candidates);
    format!(
        "{} nth {nth} asks past the {}",
        quoted(&name),
        literal::count(matches, "match")
    )
}

fn target_text(target: Option<&Target>) -> String {
    match target {
        Some(Target::Locate {
            locator: EngineLocator::Match {
                name, role, text, ..
            },
        }) => {
            let subject = name.as_ref().or(text.as_ref()).cloned().unwrap_or_default();
            let subject = quoted(&subject);
            role.as_ref().map_or_else(
                || subject.clone(),
                |role| format!("{} {}", role.to_ascii_lowercase(), subject),
            )
        }
        Some(Target::Locate {
            locator: EngineLocator::MenuPath { segments },
        }) => quoted(&segments.join(" > ")),
        Some(Target::Block { label }) => quoted(label),
        Some(Target::Id { .. }) | None => "\"\"".into(),
    }
}

fn scope_text(target: Option<&Target>) -> String {
    let Some(Target::Locate {
        locator: EngineLocator::Match { within, after, .. },
    }) = target
    else {
        return String::new();
    };
    within
        .as_ref()
        .or(after.as_ref())
        .and_then(|anchor| match anchor {
            Anchor::Text { text } => Some(text.clone()),
            Anchor::Id { .. } => None,
        })
        .unwrap_or_default()
}

fn app_name(parts: &RefusalParts<'_>) -> String {
    parts.app.map(|app| app.name.clone()).unwrap_or_else(|| {
        detail_string(parts.details, "app")
            .or_else(|| detail_string(parts.details, "name"))
            .unwrap_or_else(|| "the app".into())
    })
}

fn quoted(text: &str) -> String {
    literal::quote(&literal::one_line(text))
}

fn detail_string(details: Option<&Value>, key: &str) -> Option<String> {
    detail_str(details, key).map(str::to_owned)
}

fn detail_str<'a>(details: Option<&'a Value>, key: &str) -> Option<&'a str> {
    details?.get(key)?.as_str()
}

fn detail_strings(details: Option<&Value>, key: &str) -> Option<Vec<String>> {
    Some(
        details?
            .get(key)?
            .as_array()?
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect(),
    )
}

fn detail_count(details: Option<&Value>, keys: &[&str]) -> Option<usize> {
    keys.iter().find_map(|key| {
        let value = details?.get(key)?;
        value
            .as_u64()
            .map(|count| count as usize)
            .or_else(|| value.as_array().map(Vec::len))
    })
}
