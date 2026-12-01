use crate::{AppWindows, Reply, VerbError};

use super::{context::VerbContext, snap_options::SnapOptions, view, window};

pub fn execute(
    ctx: &mut VerbContext<'_>,
    name: Option<&str>,
    number: Option<u32>,
) -> Result<Reply, VerbError> {
    if name.is_none() && number.is_none() {
        let result = ctx.engine.apps(ctx.deadline);
        let apps = ctx.result(result, None)?;
        let mut listed = Vec::with_capacity(apps.len());
        for app in apps {
            let result = ctx.engine.windows(&app, ctx.deadline);
            let windows = ctx.result(result, Some(&app))?;
            listed.push(AppWindows { app, windows });
        }
        return Ok(Reply::Apps(listed));
    }

    let app = if let Some(name) = name {
        let result = ctx.engine.launch(name, ctx.deadline);
        ctx.result(result, None)?
    } else {
        ctx.current_app()?
    };
    let selected = if number.is_some() {
        let id = window::select_window(ctx, &app, number)?;
        let result = ctx.engine.focus(&app, id, ctx.deadline);
        ctx.result(result, Some(&app))?;
        Some(id)
    } else {
        None
    };
    let result = ctx.engine.observe(&app, selected, None, ctx.deadline);
    let observation = ctx.result(result, Some(&app))?;
    Ok(view::reply(
        ctx,
        &app,
        observation,
        SnapOptions::default(),
        None,
    ))
}
