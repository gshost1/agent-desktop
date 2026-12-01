use crate::{
    ActionOutcome, ActionReply, AppId, EngineAction, Readback, RefusalCode, Reply, ReplyRefs,
    ScrollTo, Target, VerbError,
};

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
    let (target, to) = match direction {
        ScrollDirection::Down => (window_target(ctx, &app)?, ScrollTo::Down { amount: 1 }),
        ScrollDirection::Up => (window_target(ctx, &app)?, ScrollTo::Up { amount: 1 }),
        ScrollDirection::DownIn(label) => (
            Target::Block {
                label: label.clone(),
            },
            ScrollTo::Down { amount: 1 },
        ),
        ScrollDirection::UpIn(label) => (
            Target::Block {
                label: label.clone(),
            },
            ScrollTo::Up { amount: 1 },
        ),
        ScrollDirection::Into(spec) => {
            let target = target::resolve(ctx, &app, spec)?;
            let id = model_target::node_id(ctx, &app, target)?;
            (Target::Id { id }, ScrollTo::Into { id })
        }
    };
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
        let outcome = perform(ctx, &app, &target, &action)?;
        let end = matches!(
            outcome.readback,
            Some(Readback::Scroll { at_end: true, .. })
        );
        let moved = matches!(outcome.readback, Some(Readback::Scroll { moved: true, .. }));
        act::record(ctx, &app, &mut reply, outcome);
        let stop = if let Some(text) = until {
            let result = ctx.engine.search(&app, text, None, ctx.deadline);
            let hits = ctx.result(result, Some(&app))?;
            hits.hits.iter().any(|hit| hit.visible) || !moved
        } else {
            to_end && end
        };
        if stop || ctx.deadline.remaining().is_zero() {
            break;
        }
    }
    Ok(Reply::Action(reply))
}

fn window_target(ctx: &mut VerbContext<'_>, app: &AppId) -> Result<Target, VerbError> {
    Ok(Target::Id {
        id: window::select_window(ctx, app, None)?,
    })
}

/// A block takes no ref (§A2), so a refusal naming several blocks with the label lists none: numbering them would
/// hand out refs for blocks.
fn perform(
    ctx: &mut VerbContext<'_>,
    app: &AppId,
    target: &Target,
    action: &EngineAction,
) -> Result<ActionOutcome, VerbError> {
    if !matches!(target, Target::Block { .. }) {
        return act::perform(ctx, app, target, action);
    }
    let result = ctx.engine.act(app, target, action, ctx.deadline);
    result.map_err(|mut error| {
        error.candidates.clear();
        let ambiguous = error.code == RefusalCode::LocateAmbiguous;
        let mut refusal = VerbError::engine(error, ctx.session, Some(app));
        if ambiguous {
            refusal.hint = Some("scroll down <ref of a control inside it>".into());
        }
        refusal
    })
}
