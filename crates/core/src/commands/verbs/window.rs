use crate::{AppId, NodeId, RefusalCode, VerbError};

use super::context::VerbContext;

pub(crate) fn select_window(
    ctx: &mut VerbContext<'_>,
    app: &AppId,
    number: Option<u32>,
) -> Result<NodeId, VerbError> {
    let result = ctx.engine.windows(app, ctx.deadline);
    let windows = ctx.result(result, Some(app))?;
    let selected = if let Some(n) = number {
        n.checked_sub(1)
            .and_then(|index| windows.get(index as usize))
    } else {
        windows
            .iter()
            .find(|window| window.focused)
            .or_else(|| windows.first())
    };
    selected.map(|window| window.id).ok_or_else(|| {
        let which = number.map_or_else(
            || String::from("any window"),
            |number| format!("window {number}"),
        );
        let mut error = VerbError::refusal(
            RefusalCode::WindowNotFound,
            format!("{} has no {which}; it has {}", app.name, windows.len()),
        );
        error.hint = Some(format!("deskref open {:?}", app.name));
        error
    })
}
