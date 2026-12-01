use agent_desktop_core::{
    RoleWord, VerbError,
    commands::verbs::{qualifier::Qualifier, target_spec::TargetSpec},
};

use super::numbers::positive;

pub(crate) const QUOTED: char = '\u{1f}';

pub(crate) fn literal(word: &str) -> &str {
    word.strip_prefix(QUOTED).unwrap_or(word)
}

pub(crate) fn owned(word: String) -> String {
    if word.starts_with(QUOTED) {
        literal(&word).to_owned()
    } else {
        word
    }
}

pub(crate) fn role(word: &str) -> Result<RoleWord, String> {
    serde_json::from_value(serde_json::Value::String(literal(word).into()))
        .map_err(|_| format!("unknown role {:?}", literal(word)))
}

pub(crate) fn parse(words: &[String]) -> Result<TargetSpec, VerbError> {
    let expected = || VerbError::usage("expected a target: eN, NAME, ROLE NAME, or menu PATH");
    let (first, rest) = words.split_first().ok_or_else(expected)?;
    if !first.starts_with(QUOTED) {
        if first == "menu"
            && let [path] = rest
        {
            let segments: Vec<_> = literal(path).split(" > ").map(str::to_owned).collect();
            if segments.iter().any(|segment| segment.trim().is_empty()) {
                return Err(VerbError::usage("menu path contains an empty segment"));
            }
            return Ok(TargetSpec::Menu(segments));
        }
        if first.strip_prefix('e').is_some_and(|tail| {
            tail.trim_start_matches(['+', '-'])
                .starts_with(|ch: char| ch.is_ascii_digit())
        }) {
            if !rest.is_empty() {
                return Err(VerbError::usage("a ref cannot have a qualifier"));
            }
            return Ok(TargetSpec::Ref(first.clone()));
        }
        if let Some((name, tail)) = rest.split_first()
            && !matches!(name.as_str(), "nth" | "in" | "after")
        {
            let role = role(first).map_err(VerbError::usage)?;
            return name_target(name, Some(role), tail);
        }
    }
    name_target(first, None, rest)
}

pub(crate) fn parse_model(words: &[String]) -> Result<TargetSpec, VerbError> {
    match parse(words)? {
        TargetSpec::Menu(_) => Err(VerbError::usage(
            "this target requires a ref or control name, not a menu path",
        )),
        spec => Ok(spec),
    }
}

fn name_target(
    name: &str,
    role: Option<RoleWord>,
    tail: &[String],
) -> Result<TargetSpec, VerbError> {
    let qualifier = match tail {
        [] => None,
        [kind, value] => Some(match kind.as_str() {
            "nth" => Qualifier::Nth(positive(literal(value)).map_err(VerbError::usage)?),
            "in" => Qualifier::In(literal(value).into()),
            "after" => Qualifier::After(literal(value).into()),
            _ => return Err(VerbError::usage("expected nth N, in TEXT, or after TEXT")),
        }),
        _ => {
            return Err(VerbError::usage(
                "expected one target with at most one qualifier",
            ));
        }
    };
    let name = literal(name);
    if name.is_empty() {
        return Err(VerbError::usage("a target name must not be empty"));
    }
    Ok(TargetSpec::Name {
        name: name.into(),
        role,
        qualifier,
    })
}
