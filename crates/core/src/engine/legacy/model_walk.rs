use crate::{AppModel, Block, Control, Item, NodeId, TextItem};

pub(super) fn visit<'a>(
    model: &'a AppModel,
    mut emit: impl FnMut(Option<NodeId>, &[NodeId], ModelNode<'a>),
) {
    let mut path = Vec::new();
    for window in &model.windows {
        visit_block(&window.body, Some(window.id), &mut path, &mut emit);
    }
    if let Some(menubar) = &model.menubar {
        visit_block(menubar, None, &mut path, &mut emit);
    }
}

pub(super) enum ModelNode<'a> {
    Block(&'a Block),
    Control(&'a Control),
    Text(&'a TextItem),
}

impl ModelNode<'_> {
    pub(super) fn id(&self) -> NodeId {
        match self {
            Self::Block(block) => block.id,
            Self::Control(control) => control.id,
            Self::Text(text) => text.id,
        }
    }
}

fn visit_block<'a>(
    block: &'a Block,
    window: Option<NodeId>,
    path: &mut Vec<NodeId>,
    emit: &mut impl FnMut(Option<NodeId>, &[NodeId], ModelNode<'a>),
) {
    emit(window, path, ModelNode::Block(block));
    path.push(block.id);
    for item in &block.items {
        match item {
            Item::Block(block) => visit_block(block, window, path, emit),
            Item::Control(control) => emit(window, path, ModelNode::Control(control)),
            Item::Text(text) => emit(window, path, ModelNode::Text(text)),
        }
    }
    path.pop();
}

pub(super) fn contains(model: &AppModel, id: NodeId) -> bool {
    let mut found = false;
    visit(model, |_, _, node| found |= node.id() == id);
    found
}

pub(super) fn inside(model: &AppModel, block: NodeId, id: NodeId) -> bool {
    let mut inside = false;
    visit(model, |_, path, node| {
        inside |= node.id() == id && path.contains(&block)
    });
    inside
}

pub(super) fn window_of(model: &AppModel, id: NodeId) -> Option<NodeId> {
    let mut found = None;
    visit(model, |window, _, node| {
        if node.id() == id {
            found = window;
        }
    });
    found
}

pub(super) fn control(model: &AppModel, id: NodeId) -> Option<&Control> {
    let mut found = None;
    visit(model, |_, _, node| {
        if let ModelNode::Control(control) = node
            && control.id == id
        {
            found = Some(control);
        }
    });
    found
}
