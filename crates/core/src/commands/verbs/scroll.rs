use crate::{
    ActionOutcome, AdapterError, AppId, AppModel, EngineAction, EngineError, Readback, RefusalCode,
    Reply, ScrollTo, Target, Truncation, VerbError, WINDOW_INVENTORY_TIMEOUT_KIND,
};

use std::time::Duration;

use super::{
    act, context::VerbContext, model_target, scroll_direction::ScrollDirection, target, window,
};

const TRUNCATED_SEARCH_RETRY: Duration = Duration::from_millis(50);
const CG_STALL_REASON: &str = "core_graphics_window_inventory_stalled";
const INCOMPLETE_READ_DEADLINE_KIND: &str = "incomplete_read_deadline";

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
    let before = act::before(ctx, &app);
    let mut outcomes = Vec::new();
    for _ in 0..steps {
        let outcome = perform(ctx, &app, &target, &action, before.as_ref())?;
        let end = matches!(
            outcome.readback,
            Some(Readback::Scroll { at_end: true, .. })
        );
        let moved = matches!(outcome.readback, Some(Readback::Scroll { moved: true, .. }));
        outcomes.push(outcome);
        let stop = if let Some(text) = until {
            search_until_conclusive(ctx, &app, text)? || !moved
        } else {
            to_end && end
        };
        if stop || ctx.deadline.remaining().is_zero() {
            break;
        }
    }
    aggregate_readbacks(&mut outcomes);
    Ok(act::reply(ctx, &app, &action, outcomes, (before, false)))
}

fn aggregate_readbacks(outcomes: &mut [ActionOutcome]) {
    let moved = outcomes
        .iter()
        .any(|outcome| matches!(outcome.readback, Some(Readback::Scroll { moved: true, .. })));
    if let Some(Readback::Scroll {
        moved: final_moved, ..
    }) = outcomes
        .last_mut()
        .and_then(|outcome| outcome.readback.as_mut())
    {
        *final_moved |= moved;
    }
}

fn window_target(ctx: &mut VerbContext<'_>, app: &AppId) -> Result<Target, VerbError> {
    Ok(Target::Id {
        id: window::select_window(ctx, app, None)?,
    })
}

fn search_until_conclusive(
    ctx: &mut VerbContext<'_>,
    app: &AppId,
    text: &str,
) -> Result<bool, VerbError> {
    let mut incomplete = None;
    loop {
        if ctx.deadline.is_expired() {
            return Err(incomplete_query(ctx, app, incomplete.as_ref()));
        }
        let pass_budget = (ctx.deadline.remaining() / 2).min(Duration::from_secs(3));
        let pass_deadline = ctx.deadline.capped(pass_budget);
        let result = ctx.engine.search(app, text, None, &pass_deadline);
        let hits = ctx.result(result, Some(app))?;
        let visible = hits.hits.iter().any(|hit| hit.visible);
        if !hits.hits.is_empty() || hits.truncated.is_none() {
            return Ok(visible);
        }
        incomplete = hits.truncated;
        crate::wait::deadline::sleep(ctx.deadline.remaining().min(TRUNCATED_SEARCH_RETRY));
    }
}

fn incomplete_query(
    ctx: &mut VerbContext<'_>,
    app: &AppId,
    truncated: Option<&Truncation>,
) -> VerbError {
    let error: EngineError = match truncated {
        Some(truncated) if truncated.reason == CG_STALL_REASON => AdapterError::timeout(
            "CoreGraphics window inventory stalled before the query could rule out a match",
        )
        .with_details(serde_json::json!({
            "kind": WINDOW_INVENTORY_TIMEOUT_KIND,
            "retryable": true,
        }))
        .into(),
        Some(truncated) => AdapterError::timeout(format!(
            "The query deadline expired while the read was incomplete: {}",
            truncated.reason
        ))
        .with_details(serde_json::json!({
            "kind": INCOMPLETE_READ_DEADLINE_KIND,
            "reason": truncated.reason.as_str(),
            "nodes_read": truncated.nodes_read,
            "retryable": true,
        }))
        .into(),
        None => ctx.deadline.timeout_error().into(),
    };
    VerbError::engine(error, ctx.session, Some(app))
}

/// A block takes no ref (§A2), so a refusal naming several blocks with the label lists none: numbering them would
/// hand out refs for blocks.
fn perform(
    ctx: &mut VerbContext<'_>,
    app: &AppId,
    target: &Target,
    action: &EngineAction,
    before: Option<&AppModel>,
) -> Result<ActionOutcome, VerbError> {
    if !matches!(target, Target::Block { .. }) {
        return act::perform_with_before(ctx, app, target, action, before);
    }
    let result = ctx.engine.act(app, target, action, ctx.deadline);
    result.map_err(|error| {
        let mut error = super::action_error::refusal_context(error, target, action);
        error.candidates.clear();
        let ambiguous = error.code == RefusalCode::LocateAmbiguous;
        let mut refusal =
            VerbError::engine_for_target(error, ctx.session, Some(app), before, Some(target));
        if ambiguous {
            refusal.hint = Some("scroll down <ref of a control inside it>".into());
        }
        refusal
    })
}

#[cfg(test)]
#[path = "scroll_tests.rs"]
mod tests;
