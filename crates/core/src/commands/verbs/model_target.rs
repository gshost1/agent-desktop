use crate::{AppId, AppModel, Block, Control, Item, NodeId, Target, VerbError};

use super::context::VerbContext;

/// The one node a target names, resolved by the engine's own locate rules so every verb matches names alike.
pub(crate) fn node_id(
    ctx: &mut VerbContext<'_>,
    app: &AppId,
    target: Target,
) -> Result<NodeId, VerbError> {
    match target {
        Target::Id { id } => Ok(id),
        Target::Locate { locator } => {
            let result = ctx.engine.locate(app, &locator, ctx.deadline);
            let ids = ctx.result(result, Some(app))?;
            match ids.as_slice() {
                [] => Err(VerbError::new(
                    "locate_not_found",
                    "no control matches the target",
                )),
                [id] => Ok(*id),
                many => {
                    let mut error = VerbError::new(
                        "locate_ambiguous",
                        format!("{} controls match the target", many.len()),
                    );
                    error.add_candidates(ctx.session, app, many.to_vec());
                    Err(error)
                }
            }
        }
        Target::Block { .. } => Err(VerbError::new(
            "target_kind",
            "a bare in \"<label>\" names a block, which only scroll takes",
        )),
    }
}

pub(crate) fn control_at(model: &AppModel, id: NodeId) -> Option<&Control> {
    model
        .windows
        .iter()
        .find_map(|window| control_in(&window.body, id))
}

fn control_in(block: &Block, id: NodeId) -> Option<&Control> {
    block.items.iter().find_map(|item| match item {
        Item::Control(control) if control.id == id => Some(control),
        Item::Block(inner) => control_in(inner, id),
        _ => None,
    })
}
