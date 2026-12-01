use crate::{ActionReply, EngineAction, Readback, Reply, ReplyRefs, ScrollTo, Target, VerbError};

use super::{
    act, context::VerbContext, model_target, scroll_direction::ScrollDirection, target, window,
};

pub fn execute(
    ctx: &mut VerbContext<'_>,
    direction: &ScrollDirection,
    until: Option<&str>,
    to_end: bool,
) -> Result<Reply, VerbError> {
    if let ScrollDirection::Into(spec) = direction {
        target::validate_ref(ctx, Some(spec))?;
    }
    let app = ctx.current_app()?;
    let (id, to) = match direction {
        ScrollDirection::Down => (
            window::select_window(ctx, &app, None)?,
            ScrollTo::Down { amount: 1 },
        ),
        ScrollDirection::Up => (
            window::select_window(ctx, &app, None)?,
            ScrollTo::Up { amount: 1 },
        ),
        ScrollDirection::Into(spec) => {
            let target = target::resolve(ctx, &app, spec)?;
            let id = model_target::node_id(ctx, &app, target)?;
            (id, ScrollTo::Into { id })
        }
    };
    let target = Target::Id { id };
    let action = EngineAction::Scroll { to };
    let steps = if until.is_some() {
        20
    } else if to_end {
        50
    } else {
        1
    };
    let mut reply = ActionReply {
        outcomes: Vec::new(),
        refs: ReplyRefs::default(),
    };
    for _ in 0..steps {
        let outcome = act::perform(ctx, &app, &target, &action)?;
        let end = matches!(
            outcome.readback,
            Some(Readback::Scroll { at_end: true, .. })
        );
        let moved = matches!(outcome.readback, Some(Readback::Scroll { moved: true, .. }));
        act::record(ctx, &app, &mut reply, outcome);
        let stop = if let Some(text) = until {
            let result = ctx.engine.search(&app, text, None, ctx.deadline);
            let hits = ctx.result(result, Some(&app))?;
            hits.iter().any(|hit| hit.visible) || !moved
        } else {
            to_end && end
        };
        if stop || ctx.deadline.remaining().is_zero() {
            break;
        }
    }
    Ok(Reply::Action(reply))
}
