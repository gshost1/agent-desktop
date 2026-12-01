use crate::{AppId, AppModel, Block, Control, EngineLocator, Item, NodeId, Target, VerbError};

use super::{context::VerbContext, target::role_name};

pub(crate) fn node_id(
    ctx: &mut VerbContext<'_>,
    app: &AppId,
    target: Target,
) -> Result<NodeId, VerbError> {
    match target {
        Target::Id { id } => Ok(id),
        locator => {
            let result = ctx.engine.model(app, None, ctx.deadline);
            let model = ctx.result(result, Some(app))?;
            model_node(ctx, app, &model, locator)
        }
    }
}

pub(crate) fn model_node(
    ctx: &mut VerbContext<'_>,
    app: &AppId,
    model: &AppModel,
    target: Target,
) -> Result<NodeId, VerbError> {
    match target {
        Target::Id { id } => Ok(id),
        Target::Locate {
            locator:
                EngineLocator::Match {
                    name,
                    role,
                    within,
                    nth,
                    after,
                    ..
                },
        } => {
            let nodes = ordered_nodes(model);
            let after_position = after.and_then(|id| nodes.iter().position(|entry| entry.0 == id));
            let scope = within
                .and_then(|id| nodes.iter().find(|entry| entry.0 == id))
                .map(|entry| {
                    entry
                        .2
                        .or_else(|| entry.1.last().copied())
                        .unwrap_or(entry.0)
                });
            let matches: Vec<_> = nodes
                .iter()
                .enumerate()
                .filter_map(|(index, (_, ancestors, _, control))| {
                    let control = (*control)?;
                    if within.is_some() && !scope.is_some_and(|scope| ancestors.contains(&scope))
                        || after.is_some()
                            && after_position.is_none_or(|position| index <= position)
                        || name.as_ref().is_some_and(|name| control.name != *name)
                        || role
                            .as_ref()
                            .is_some_and(|role| role_name(control.role).as_ref() != Some(role))
                    {
                        return None;
                    }
                    Some(control.id)
                })
                .collect();
            let matches = if after.is_some() && !matches.is_empty() {
                &matches[..1]
            } else {
                &matches
            };
            choose(ctx, app, matches, name.as_deref().unwrap_or(""), nth)
        }
        Target::Locate {
            locator: EngineLocator::MenuPath { .. },
        } => Err(VerbError::usage(
            "this target requires a ref or control name, not a menu path",
        )),
    }
}

pub(crate) fn control_at(model: &AppModel, id: NodeId) -> Option<&Control> {
    ordered_nodes(model)
        .into_iter()
        .find_map(|entry| (entry.0 == id).then_some(entry.3).flatten())
}

fn choose(
    ctx: &mut VerbContext<'_>,
    app: &AppId,
    matches: &[NodeId],
    name: &str,
    nth: Option<u32>,
) -> Result<NodeId, VerbError> {
    if let Some(nth) = nth {
        return nth
            .checked_sub(1)
            .and_then(|index| matches.get(index as usize))
            .copied()
            .ok_or_else(|| {
                VerbError::new(
                    "locate_nth_out_of_range",
                    format!("nth {nth} for {name:?}: {} matches", matches.len()),
                )
            });
    }
    match matches {
        [] => Err(VerbError::new(
            "locate_not_found",
            format!("no control matches {name:?}"),
        )),
        [id] => Ok(*id),
        many => {
            let mut error = VerbError::new(
                "locate_ambiguous",
                format!("several controls match {name:?}"),
            );
            error.add_candidates(ctx.session, app, many.to_vec());
            Err(error)
        }
    }
}

type ModelEntry<'a> = (NodeId, Vec<NodeId>, Option<NodeId>, Option<&'a Control>);

fn ordered_nodes(model: &AppModel) -> Vec<ModelEntry<'_>> {
    let mut nodes = Vec::new();
    for window in &model.windows {
        nodes.push((window.id, Vec::new(), Some(window.id), None));
        walk(&window.body, &mut vec![window.id], &mut nodes);
    }
    if let Some(menu) = &model.menubar {
        walk(menu, &mut Vec::new(), &mut nodes);
    }
    nodes
}

fn walk<'a>(block: &'a Block, ancestors: &mut Vec<NodeId>, nodes: &mut Vec<ModelEntry<'a>>) {
    nodes.push((block.id, ancestors.clone(), Some(block.id), None));
    ancestors.push(block.id);
    for item in &block.items {
        match item {
            Item::Block(block) => walk(block, ancestors, nodes),
            Item::Control(control) => {
                nodes.push((control.id, ancestors.clone(), None, Some(control)))
            }
            Item::Text(text) => nodes.push((text.id, ancestors.clone(), None, None)),
        }
    }
    ancestors.pop();
}
