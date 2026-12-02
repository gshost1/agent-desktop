use serde_json::Value;

pub(crate) fn message(
    kind: &str,
    segments: &[String],
    segment: usize,
    available: &[String],
    matches: &[String],
) -> Option<String> {
    let failed = segments.get(segment)?;
    let parent = segments.get(..segment).unwrap_or(&[]).join(" > ");
    let place = if parent.is_empty() {
        "the menubar".to_owned()
    } else {
        format!("menu \"{parent}\"")
    };
    match kind {
        "menu_path_not_found" => {
            let mut message = format!("no \"{failed}\" in {place}");
            if !available.is_empty() {
                message.push_str(&format!("; it has: {}", available.join(", ")));
            }
            Some(message)
        }
        "target_disabled" => Some(format!(
            "menu item \"{}\" is disabled",
            segments.get(..=segment)?.join(" > ")
        )),
        "menu_path_ambiguous" => {
            let count = matches.len();
            let noun = if count == 1 { "item" } else { "items" };
            Some(format!("{count} {noun} \"{failed}\" in {place}"))
        }
        _ => None,
    }
}

pub(crate) fn from_details(details: &Value) -> Option<(String, usize, Vec<String>, Vec<String>)> {
    let kind = details.get("kind")?.as_str()?;
    if !matches!(
        kind,
        "menu_path_not_found" | "target_disabled" | "menu_path_ambiguous"
    ) {
        return None;
    }
    let segment = details.get("segment")?.as_u64()? as usize;
    let strings = |key| {
        details
            .get(key)
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default()
    };
    Some((
        kind.to_owned(),
        segment,
        strings("available"),
        strings("matches"),
    ))
}
