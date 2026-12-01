use super::item_slot::ItemSlot;
use super::item_walk::{for_each_item, item_id};
use crate::{AppModel, Block, NodeId};
use std::collections::HashMap;

/// Every item of a model by id, plus its windows and menubar by id. The first item with an id wins.
pub(crate) struct ModelIndex<'a> {
    pub slots: HashMap<NodeId, ItemSlot<'a>>,
    pub containers: HashMap<NodeId, &'a Block>,
}

/// A model's windows then its menubar, each with the id its items name as their top-level parent.
pub(crate) fn container_bodies(model: &AppModel) -> Vec<(NodeId, &Block)> {
    let mut bodies: Vec<(NodeId, &Block)> = model
        .windows
        .iter()
        .map(|window| (window.id, &window.body))
        .collect();
    if let Some(menubar) = &model.menubar {
        bodies.push((menubar.id, menubar));
    }
    bodies
}

impl<'a> ModelIndex<'a> {
    pub(crate) fn build(model: &'a AppModel) -> Self {
        let mut slots = HashMap::new();
        let mut containers = HashMap::new();
        for (container, body) in container_bodies(model) {
            containers.entry(container).or_insert(body);
            for_each_item(container, &body.items, &mut |parent, index, item| {
                slots.entry(item_id(item)).or_insert(ItemSlot {
                    item,
                    parent,
                    container,
                    index,
                });
            });
        }
        Self { slots, containers }
    }
}
