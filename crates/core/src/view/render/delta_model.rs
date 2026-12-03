use crate::{AppModel, Block, BlockKind, Control, Item, NodeId, WindowModel};

use super::{body::window_word, literal};

#[derive(Clone, Copy, Default)]
pub(super) struct DeltaModel<'a>(pub(super) Option<&'a AppModel>);

impl<'a> DeltaModel<'a> {
    pub(super) fn find(&self, id: NodeId) -> Option<(&'a Item, &'a Block)> {
        let model = self.0?;
        model
            .windows
            .iter()
            .map(|window| &window.body)
            .chain(model.menubar.iter())
            .find_map(|block| find(block, id))
    }

    pub(super) fn control(&self, id: NodeId) -> Option<&'a Control> {
        match self.find(id)?.0 {
            Item::Control(control) => Some(control),
            _ => None,
        }
    }

    pub(super) fn block(&self, id: NodeId) -> Option<&'a Block> {
        if let Some(Item::Block(block)) = self.find(id).map(|(item, _)| item) {
            return Some(block);
        }
        let model = self.0?;
        model
            .windows
            .iter()
            .map(|window| &window.body)
            .chain(model.menubar.iter())
            .find(|block| block.id == id)
    }

    pub(super) fn scope(&self, id: NodeId) -> String {
        let Some((_, parent)) = self.find(id) else {
            return String::new();
        };
        self.in_parent(parent.id)
    }

    pub(super) fn in_parent(&self, id: NodeId) -> String {
        self.block(id)
            .and_then(|block| block.label.as_deref())
            .filter(|label| !label.trim().is_empty())
            .filter(|_| {
                self.0
                    .is_none_or(|model| !model.windows.iter().any(|window| window.body.id == id))
            })
            .map_or_else(String::new, |label| format!("in {}: ", quote_label(label)))
    }

    pub(super) fn window(&self, id: NodeId) -> Option<&'a WindowModel> {
        self.0?.windows.iter().find(|window| window.id == id)
    }

    pub(super) fn closing_window(&self, id: NodeId) -> String {
        self.window(id).map_or_else(
            || "window".into(),
            |window| window_name(window_word(window.kind), &window.title),
        )
    }

    pub(super) fn hidden(&self, id: NodeId) -> Option<String> {
        let model = self.0?;
        model
            .windows
            .iter()
            .find_map(|window| hidden_row(&window.body, id, &window.title))
            .map(|first| format!("deskref snap --rows {first}-"))
    }
}

fn hidden_row(block: &Block, id: NodeId, title: &str) -> Option<usize> {
    let row_limit = super::options::Options::default().row_limit;
    let collection = matches!(block.kind, BlockKind::List | BlockKind::Table);
    let mut position = 0;
    for item in &block.items {
        if collection && super::row_items::is_row(item, title) {
            position += 1;
        }
        if position > row_limit
            && (item_id(item) == id
                || matches!(item, Item::Block(child) if find(child, id).is_some()))
        {
            return Some(row_limit + 1);
        }
        if let Item::Block(child) = item
            && let Some(first) = hidden_row(child, id, title)
        {
            return Some(first);
        }
    }
    None
}

pub(super) fn item_id(item: &Item) -> NodeId {
    match item {
        Item::Control(control) => control.id,
        Item::Block(block) => block.id,
        Item::Text(text) => text.id,
    }
}

fn find(block: &Block, id: NodeId) -> Option<(&Item, &Block)> {
    block.items.iter().find_map(|item| {
        if item_id(item) == id {
            Some((item, block))
        } else if let Item::Block(block) = item {
            find(block, id)
        } else {
            None
        }
    })
}

pub(super) fn window_name(kind: &str, title: &str) -> String {
    if title.trim().is_empty() {
        kind.to_owned()
    } else {
        format!("{kind} {}", quote_label(title))
    }
}

pub(super) fn quote_label(text: &str) -> String {
    literal::quote(&literal::plain_label(text))
}

pub(super) fn block_word(kind: &BlockKind) -> &str {
    match kind {
        BlockKind::Group | BlockKind::Held { .. } => "group",
        BlockKind::List => "list",
        BlockKind::Table => "table",
        BlockKind::Row => "row",
        BlockKind::Outline => "outline",
        BlockKind::Toolbar => "toolbar",
        BlockKind::TabGroup => "tabs",
        BlockKind::Menu => "menu",
        BlockKind::WebArea => "web",
        BlockKind::Other(word) => word,
    }
}
