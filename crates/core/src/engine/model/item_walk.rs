use crate::{Control, Item, NodeId};

/// The id every item variant carries.
pub(crate) fn item_id(item: &Item) -> NodeId {
    match item {
        Item::Text(text) => text.id,
        Item::Control(control) => control.id,
        Item::Block(block) => block.id,
    }
}

/// Visits every control under `items`, depth first.
pub(crate) fn for_each_control_mut(items: &mut [Item], visit: &mut dyn FnMut(&mut Control)) {
    for item in items {
        match item {
            Item::Control(control) => visit(control),
            Item::Block(block) => for_each_control_mut(&mut block.items, visit),
            Item::Text(_) => {}
        }
    }
}

/// Visits every item under `items` in document order with the id of its parent.
pub(crate) fn for_each_item<'a>(
    parent: NodeId,
    items: &'a [Item],
    visit: &mut dyn FnMut(NodeId, usize, &'a Item),
) {
    for (index, item) in items.iter().enumerate() {
        visit(parent, index, item);
        if let Item::Block(block) = item {
            for_each_item(block.id, &block.items, visit);
        }
    }
}
