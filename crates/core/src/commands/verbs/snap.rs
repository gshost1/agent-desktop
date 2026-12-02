use crate::{RefusalCode, Reply, VerbError, view::render::picture};

use super::{context::VerbContext, model_target, snap_options::SnapOptions, target, view, window};

#[cfg(test)]
#[path = "snap_tests.rs"]
mod tests;

pub fn execute(ctx: &mut VerbContext<'_>, options: SnapOptions) -> Result<Reply, VerbError> {
    target::validate_ref(ctx, options.root.as_ref())?;
    let app = ctx.current_app()?;
    let root_target = options
        .root
        .as_ref()
        .map(|spec| target::resolve(ctx, &app, spec))
        .transpose()?;
    let selected = if options.window.is_some() {
        Some(window::select_window(ctx, &app, options.window)?)
    } else {
        None
    };
    let result = ctx.engine.observe(&app, selected, None, ctx.deadline);
    let observation = ctx.result(result, Some(&app))?;
    let root = root_target
        .map(|target| model_target::node_in(ctx, &app, target, selected))
        .transpose()?;
    let render_options = options.render(selected, root);
    if let Err(error) = picture::validate_root(&observation.model, render_options) {
        let number = root.and_then(|id| {
            ctx.session.existing(&crate::RefOwner {
                app: app.clone(),
                id,
            })
        });
        return Err(ctx.stale_ref(error, Some(&app), number));
    }
    if let Some(path) = &options.png {
        let result = ctx.engine.screenshot(&app, root.or(selected), ctx.deadline);
        let bytes = ctx.result(result, Some(&app))?;
        std::fs::write(path, bytes).map_err(|error| {
            VerbError::refusal(
                RefusalCode::Internal,
                format!("could not write {}: {error}", path.display()),
            )
        })?;
    }
    Ok(view::reply(ctx, &app, observation, render_options))
}
