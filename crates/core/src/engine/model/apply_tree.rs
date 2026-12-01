use super::item_walk::item_id;
use crate::{AppModel, Block, Item, NodeId};

/// The first item under `items` with this id that `wanted` accepts, depth first.
pub(crate) fn find_item_mut<'m>(
    items: &'m mut [Item],
    id: NodeId,
    wanted: &dyn Fn(&Item) -> bool,
) -> Option<&'m mut Item> {
    for item in items.iter_mut() {
        if item_id(item) == id && wanted(item) {
            return Some(item);
        }
        if let Item::Block(block) = item
            && let Some(found) = find_item_mut(&mut block.items, id, wanted)
        {
            return Some(found);
        }
    }
    None
}

/// Detaches the first item under `items` with this id that `wanted` accepts.
pub(crate) fn take_item(
    items: &mut Vec<Item>,
    id: NodeId,
    wanted: &dyn Fn(&Item) -> bool,
) -> Option<Item> {
    if let Some(position) = items
        .iter()
        .position(|item| item_id(item) == id && wanted(item))
    {
        return Some(items.remove(position));
    }
    for item in items.iter_mut() {
        if let Item::Block(block) = item
            && let Some(found) = take_item(&mut block.items, id, wanted)
        {
            return Some(found);
        }
    }
    None
}

/// Every window body, then the menubar.
pub(crate) fn bodies_mut(model: &mut AppModel) -> Vec<(NodeId, &mut Block)> {
    let mut bodies: Vec<(NodeId, &mut Block)> = model
        .windows
        .iter_mut()
        .map(|window| (window.id, &mut window.body))
        .collect();
    if let Some(menubar) = model.menubar.as_mut() {
        bodies.push((menubar.id, menubar));
    }
    bodies
}

/// The first item in the model with this id that `wanted` accepts.
pub(crate) fn model_item_mut<'m>(
    model: &'m mut AppModel,
    id: NodeId,
    wanted: &dyn Fn(&Item) -> bool,
) -> Option<&'m mut Item> {
    for (_, body) in bodies_mut(model) {
        if let Some(found) = find_item_mut(&mut body.items, id, wanted) {
            return Some(found);
        }
    }
    None
}

/// Detaches the first item in the model with this id that `wanted` accepts.
pub(crate) fn take_model_item(
    model: &mut AppModel,
    id: NodeId,
    wanted: &dyn Fn(&Item) -> bool,
) -> Option<Item> {
    bodies_mut(model)
        .into_iter()
        .find_map(|(_, body)| take_item(&mut body.items, id, wanted))
}

/// The block with this id: a window's body (by window id), the menubar, or a block item.
pub(crate) fn block_mut(model: &mut AppModel, id: NodeId) -> Option<&mut Block> {
    let is_container = model.windows.iter().any(|window| window.id == id)
        || model
            .menubar
            .as_ref()
            .is_some_and(|menubar| menubar.id == id);
    if is_container {
        return bodies_mut(model)
            .into_iter()
            .find(|(container, _)| *container == id)
            .map(|(_, body)| body);
    }
    match model_item_mut(model, id, &|item| matches!(item, Item::Block(_))) {
        Some(Item::Block(block)) => Some(block),
        _ => None,
    }
}

fn holds(items: &[Item], id: NodeId) -> bool {
    items.iter().any(|item| {
        item_id(item) == id || matches!(item, Item::Block(block) if holds(&block.items, id))
    })
}

/// True when a window, the menubar or any item carries this id.
pub(crate) fn model_holds(model: &AppModel, id: NodeId) -> bool {
    model
        .windows
        .iter()
        .any(|window| window.id == id || holds(&window.body.items, id))
        || model
            .menubar
            .as_ref()
            .is_some_and(|menubar| menubar.id == id || holds(&menubar.items, id))
}
