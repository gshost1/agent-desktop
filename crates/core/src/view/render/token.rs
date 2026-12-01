use std::fmt::Write;

use super::literal;
use crate::{Control, RefNumber, engine::model::role_word::role_word_text};

const STATES: &[&str] = &[
    "focused",
    "selected",
    "checked",
    "mixed",
    "expanded",
    "collapsed",
    "disabled",
    "readonly",
    "required",
    "invalid",
];

pub(super) fn control(control: &Control, number: Option<RefNumber>) -> String {
    let role = role_word_text(control.role);
    let mut output =
        number.map_or_else(|| format!("[{role}"), |number| format!("[{number} {role}"));
    if !control.name.is_empty() {
        output.push(' ');
        output.push_str(&literal::brackets(&literal::cap(
            &literal::plain_label(&control.name),
            80,
        )));
    }
    if control.state.states.iter().any(|state| state == "secure") {
        let value = control.value.as_deref().unwrap_or_default();
        let _ = write!(output, " = {}", literal::quote(value));
    } else if let Some(value) = &control.value {
        let _ = write!(
            output,
            " = {}",
            literal::quote(&literal::one_line(&literal::cap(value, 80)))
        );
    }
    if let Some(options) = control
        .state
        .options
        .as_ref()
        .filter(|options| !options.is_empty())
    {
        let list: Vec<_> = options
            .iter()
            .take(20)
            .map(|option| literal::option(option))
            .collect();
        let _ = write!(output, " options: {}", list.join(" | "));
        if options.len() > 20 {
            let _ = write!(output, " | … {} more", options.len() - 20);
        }
    }
    for state in STATES {
        if control.state.states.iter().any(|actual| actual == state) {
            let _ = write!(output, " ({state})");
        }
    }
    output.push(']');
    output
}
