use std::collections::HashMap;

use crate::{AppModel, Block, Control, Item, NodeId};

pub(super) struct Index<'a> {
    pub(super) controls: HashMap<NodeId, &'a Control>,
    pub(super) blocks: HashMap<NodeId, &'a Block>,
}

impl<'a> Index<'a> {
    pub(super) fn new(model: &'a AppModel) -> Self {
        let mut index = Self {
            controls: HashMap::new(),
            blocks: HashMap::new(),
        };
        for window in model.windows.iter().filter(|window| window.on_screen) {
            index.walk(&window.body);
        }
        index
    }

    fn walk(&mut self, block: &'a Block) {
        self.blocks.insert(block.id, block);
        for item in &block.items {
            match item {
                Item::Block(block) => self.walk(block),
                Item::Control(control) => {
                    self.controls.insert(control.id, control);
                }
                Item::Text(_) => {}
            }
        }
    }
}
