use crate::{
    AppId, Deadline, NodeId, RefusalCode, Reply, Target, VerbError, view::render::picture,
};
use std::time::Duration;

use super::{context::VerbContext, model_target, snap_options::SnapOptions, target, view, window};

#[cfg(test)]
#[path = "snap_tests.rs"]
mod tests;

fn snap_locate_reserve(deadline: Deadline, needs_locate: bool) -> Duration {
    if needs_locate {
        (deadline.remaining() / 2).min(Duration::from_secs(5))
    } else {
        Duration::ZERO
    }
}

fn snap_png_reserve(deadline: Deadline, needs_png: bool) -> Duration {
    if needs_png {
        Duration::from_millis(1_500).min(deadline.remaining() / 3)
    } else {
        Duration::ZERO
    }
}

fn snap_observe_deadline(deadline: Deadline, needs_locate: bool, needs_png: bool) -> Deadline {
    let remaining = deadline.remaining();
    let reserve = snap_locate_reserve(deadline, needs_locate)
        .saturating_add(snap_png_reserve(deadline, needs_png));
    deadline.capped(remaining.saturating_sub(reserve))
}

fn node_in_budget(
    ctx: &mut VerbContext<'_>,
    app: &AppId,
    target: Target,
    window: Option<NodeId>,
    budget: Duration,
) -> Result<NodeId, VerbError> {
    if !matches!(&target, Target::Locate { .. }) {
        return model_target::node_in(ctx, app, target, window);
    }
    let deadline = ctx.deadline.capped(budget);
    let mut scoped = VerbContext {
        engine: ctx.engine,
        session: &mut *ctx.session,
        deadline: &deadline,
        app: ctx.app,
    };
    model_target::node_in(&mut scoped, app, target, window)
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
    let locate_reserve = snap_locate_reserve(*ctx.deadline, needs_locate);
    let png_reserve = snap_png_reserve(*ctx.deadline, options.png.is_some());
    let observe_deadline =
        snap_observe_deadline(*ctx.deadline, needs_locate, options.png.is_some());
    let result = ctx.engine.observe(&app, selected, None, &observe_deadline);
    let observation = ctx.result(result, Some(&app))?;
    let locate_budget = locate_reserve.min(ctx.deadline.remaining().saturating_sub(png_reserve));
    let root = root_target
        .map(|target| node_in_budget(ctx, &app, target, selected, locate_budget))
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
