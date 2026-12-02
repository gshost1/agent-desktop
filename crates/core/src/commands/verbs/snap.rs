use crate::{Deadline, RefusalCode, Reply, VerbError, view::render::picture};
use std::time::Duration;

use super::{context::VerbContext, model_target, snap_options::SnapOptions, target, view, window};

#[cfg(test)]
#[path = "snap_tests.rs"]
mod tests;

fn snap_observe_deadline(deadline: Deadline, needs_locate: bool, needs_png: bool) -> Deadline {
    let remaining = deadline.remaining();
    let locate_reserve = if needs_locate {
        (remaining / 2).min(Duration::from_secs(5))
    } else {
        Duration::ZERO
    };
    let png_reserve = if needs_png {
        Duration::from_millis(1_500).min(remaining / 3)
    } else {
        Duration::ZERO
    };
    deadline.capped(remaining.saturating_sub(locate_reserve.saturating_add(png_reserve)))
}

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
    let needs_locate = matches!(root_target, Some(crate::Target::Locate { .. }));
    let observe_deadline =
        snap_observe_deadline(*ctx.deadline, needs_locate, options.png.is_some());
    let result = ctx.engine.observe(&app, selected, None, &observe_deadline);
    let observation = ctx.result(result, Some(&app))?;
    let root = root_target
        .map(|target| model_target::node_in(ctx, &app, target, selected))
        .transpose()?;
    let render_options = options.render(selected, root);
    picture::validate_root(&observation.model, render_options)?;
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
