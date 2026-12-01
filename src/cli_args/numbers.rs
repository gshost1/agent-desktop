use agent_desktop_core::VerbError;

pub(crate) fn positive(value: &str) -> Result<u32, String> {
    let value = super::target::literal(value);
    value
        .parse::<u32>()
        .ok()
        .filter(|number| *number > 0)
        .ok_or_else(|| format!("expected a positive number, got {value:?}"))
}

pub(crate) fn rows(value: &str) -> Result<(u32, Option<u32>), String> {
    let value = super::target::literal(value);
    let (start, end) = value
        .split_once('-')
        .ok_or_else(|| format!("expected a row range N-M, got {value:?}"))?;
    let start = positive(start)?;
    let end = (!end.is_empty()).then(|| positive(end)).transpose()?;
    if end.is_some_and(|end| end < start) {
        return Err(format!("row range {value:?} ends before it starts"));
    }
    Ok((start, end))
}

pub(crate) fn line(value: &str) -> Result<u64, String> {
    let value = super::target::literal(value);
    value
        .parse::<u64>()
        .ok()
        .filter(|number| *number > 0)
        .ok_or_else(|| format!("expected a positive line number, got {value:?}"))
}

pub(crate) fn ordered_lines(from: Option<u64>, to: Option<u64>) -> Result<(), VerbError> {
    if let (Some(from), Some(to)) = (from, to)
        && from > to
    {
        return Err(VerbError::usage("--to must not come before --from"));
    }
    Ok(())
}
