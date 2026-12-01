use std::collections::HashMap;

use crate::{AppModel, Block, BlockKind, Control, Item, NodeId, WindowModel};

pub(super) struct Index<'a> {
    pub(super) controls: HashMap<NodeId, &'a Control>,
    pub(super) blocks: HashMap<NodeId, &'a Block>,
    pub(super) held: HashMap<NodeId, &'a Block>,
}

impl<'a> Index<'a> {
    pub(super) fn new(model: &'a AppModel) -> Self {
        let mut index = Self::empty();
        for window in model.windows.iter().filter(|window| window.on_screen) {
            index.walk(&window.body);
        }
        index
    }

    pub(super) fn window(window: &'a WindowModel) -> Self {
        let mut index = Self::empty();
        index.walk(&window.body);
        index
    }

    fn empty() -> Self {
        Self {
            controls: HashMap::new(),
            blocks: HashMap::new(),
            held: HashMap::new(),
        }
    }

    fn walk(&mut self, block: &'a Block) {
        self.blocks.insert(block.id, block);
        if let BlockKind::Held { owner } = block.kind {
            self.held.insert(owner, block);
        }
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
