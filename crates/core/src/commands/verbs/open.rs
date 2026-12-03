use serde_json::json;

use crate::{AppWindows, EngineError, RefusalCode, Reply, VerbError};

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
            listed.push(AppWindows::new(app, result));
        }
        return Ok(Reply::Apps(listed));
    }

    let launched = name.is_some();
    let app = if let Some(name) = name {
        let result = ctx
            .engine
            .launch(name, ctx.deadline)
            .map_err(|error| launch_error(ctx, name, error));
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
    let observation = match result {
        Err(error) if launched && selected.is_none() && error.code == RefusalCode::Timeout => {
            ctx.session.set_current_app(&app);
            return Ok(Reply::Apps(vec![AppWindows::pending(app)]));
        }
        result => ctx.result(result, Some(&app))?,
    };
    Ok(view::reply(
        ctx,
        &app,
        observation,
        SnapOptions::default().render(selected, None),
    ))
}

fn launch_error(ctx: &mut VerbContext<'_>, name: &str, mut error: EngineError) -> EngineError {
    if error.code != RefusalCode::AppNotFound {
        return error;
    }
    let running: Vec<String> = ctx
        .engine
        .apps(ctx.deadline)
        .map(|apps| apps.into_iter().map(|app| app.name).collect())
        .unwrap_or_default();
    let mut details = error.details.take().unwrap_or_else(|| json!({}));
    details["name"] = json!(name);
    details["running"] = json!(running);
    error.details = Some(details);
    error
}

#[cfg(test)]
#[path = "open_tests.rs"]
mod tests;
