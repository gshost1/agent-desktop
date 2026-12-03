use crate::{
    Anchor, AppId, AppModel, Block, Control, EngineLocator, Item, NodeId, RefusalCode, Target,
    VerbError,
};

use super::context::VerbContext;

/// The one node a target names, resolved by the engine's own locate rules so every verb matches names alike.
pub(crate) fn node_id(
    ctx: &mut VerbContext<'_>,
    app: &AppId,
    target: Target,
) -> Result<NodeId, VerbError> {
    node_in(ctx, app, target, None)
}

/// As `node_id`, but a name with no `in` qualifier is looked for only inside `window` when one is chosen.
pub(crate) fn node_in(
    ctx: &mut VerbContext<'_>,
    app: &AppId,
    target: Target,
    window: Option<NodeId>,
) -> Result<NodeId, VerbError> {
    match target {
        Target::Id { id } => Ok(id),
        Target::Locate {
            locator: EngineLocator::MenuPath { .. },
        } => Err(VerbError::new(
            "target_kind",
            "a menu path names a menu item, which only click takes",
        )),
        Target::Locate { locator } => locate_one(ctx, app, scoped(locator, window)),
        Target::Block { .. } => Err(VerbError::new(
            "target_kind",
            "a bare in \"<label>\" names a block, which only scroll takes",
        )),
    }
}

fn scoped(locator: EngineLocator, window: Option<NodeId>) -> EngineLocator {
    match (locator, window) {
        (
            EngineLocator::Match {
                name,
                role,
                text,
                within: None,
                nth,
                after,
            },
            Some(id),
        ) => EngineLocator::Match {
            name,
            role,
            text,
            within: Some(Anchor::Id { id }),
            nth,
            after,
        },
        (locator, _) => locator,
    }
}

fn locate_one(
    ctx: &mut VerbContext<'_>,
    app: &AppId,
    locator: EngineLocator,
) -> Result<NodeId, VerbError> {
    let (name, nth) = match &locator {
        EngineLocator::Match { name, nth, .. } => (name.clone().unwrap_or_default(), *nth),
        EngineLocator::MenuPath { segments } => (segments.join(" > "), None),
    };
    let result = ctx.engine.locate(app, &locator, ctx.deadline);
    let target = Target::Locate {
        locator: locator.clone(),
    };
    let ids = ctx.result_for_target(result, Some(app), Some(&target))?;
    match ids.as_slice() {
        [] => Err(VerbError::new(
            "locate_not_found",
            format!("no control matches {name:?}"),
        )),
        [id] => Ok(*id),
        many if nth.is_some() => Err(VerbError::refusal(
            RefusalCode::Internal,
            format!(
                "the engine returned {} matches for {name:?} nth {}",
                many.len(),
                nth.unwrap_or_default()
            ),
        )),
        many => {
            let mut error = VerbError::new(
                "locate_ambiguous",
                format!("{} controls match {name:?}", many.len()),
            );
            error.hint = Some("add nth N or in \"<text near it>\"".into());
            let model = ctx.engine.model(app, None, ctx.deadline).ok();
            error.add_candidates(ctx.session, app, many.to_vec(), model.as_ref());
            Err(error)
        }
    }
}

pub(crate) fn control_at(model: &AppModel, id: NodeId) -> Option<&Control> {
    model
        .windows
        .iter()
        .map(|window| &window.body)
        .chain(model.menubar.iter())
        .find_map(|block| control_in(block, id))
}

fn control_in(block: &Block, id: NodeId) -> Option<&Control> {
    block.items.iter().find_map(|item| match item {
        Item::Control(control) if control.id == id => Some(control),
        Item::Block(inner) => control_in(inner, id),
        _ => None,
    })
}

#[cfg(test)]
#[path = "model_target_tests.rs"]
mod tests;
