use super::item_walk::item_id;
use crate::{AppModel, Block, Change, Item, NodeId, WindowKind, WindowModel};
use std::mem::{Discriminant, discriminant};

/// Applies records one at a time to a working copy of a model.
pub(crate) struct Applier {
    pub model: AppModel,
    opened: usize,
    removals: Vec<(NodeId, Discriminant<Item>)>,
    replaced_menubar: Option<NodeId>,
}

impl Applier {
    pub(crate) fn new(model: AppModel, records: &[Change]) -> Self {
        let removals = records
            .iter()
            .filter_map(|record| match record {
                Change::Removed { id, item } => Some((*id, discriminant(item))),
                _ => None,
            })
            .collect();
        Self {
            model,
            opened: 0,
            removals,
            replaced_menubar: None,
        }
    }

    /// Matches an item that a later `Removed` record of this batch names, so a lookup prefers the item that replaced it.
    pub(crate) fn removal_filter(&self) -> impl Fn(&Item) -> bool + use<> {
        let removals = self.removals.clone();
        move |item: &Item| {
            removals
                .iter()
                .any(|(id, variant)| *id == item_id(item) && *variant == discriminant(item))
        }
    }

    pub(crate) fn apply_record(&mut self, record: &Change) -> Result<(), String> {
        match record {
            Change::WindowOpened { window } => self.open_window(window),
            Change::WindowClosed { id } => self.close_window(*id),
            Change::WindowMeta {
                id,
                kind,
                on_screen,
            } => self.window_meta(*id, *kind, *on_screen),
            Change::Title { window, old, new } => self.retitle(*window, old, new),
            Change::MenuOpened { menu } => self.open_menubar(menu),
            Change::MenuClosed { id } => self.close_menubar(*id),
            Change::Truncated { truncated } => {
                self.model.truncated = truncated.clone();
                Ok(())
            }
            Change::Focus { from, to } => self.focus(*from, *to),
            element => self.apply_element(element),
        }
    }

    fn window_mut(&mut self, id: NodeId) -> Result<&mut WindowModel, String> {
        self.model
            .windows
            .iter_mut()
            .find(|window| window.id == id)
            .ok_or_else(|| format!("window {} not found", id.0))
    }

    fn open_window(&mut self, window: &WindowModel) -> Result<(), String> {
        if self.model.windows.iter().any(|held| held.id == window.id) {
            return Err(format!("window {} is already open", window.id.0));
        }
        let position = self.opened.min(self.model.windows.len());
        self.model.windows.insert(position, window.clone());
        self.opened += 1;
        Ok(())
    }

    fn close_window(&mut self, id: NodeId) -> Result<(), String> {
        let position = self
            .model
            .windows
            .iter()
            .position(|window| window.id == id)
            .ok_or_else(|| format!("window {} not found", id.0))?;
        self.model.windows.remove(position);
        Ok(())
    }

    fn window_meta(&mut self, id: NodeId, kind: WindowKind, on_screen: bool) -> Result<(), String> {
        let window = self.window_mut(id)?;
        window.kind = kind;
        window.on_screen = on_screen;
        Ok(())
    }

    fn retitle(&mut self, id: NodeId, old: &str, new: &str) -> Result<(), String> {
        let window = self.window_mut(id)?;
        if window.title != old {
            return Err(format!(
                "window {} is titled {:?}, not {old:?}",
                id.0, window.title
            ));
        }
        window.title = new.to_string();
        Ok(())
    }

    fn open_menubar(&mut self, menu: &Block) -> Result<(), String> {
        if let Some(previous) = &self.model.menubar
            && previous.id != menu.id
        {
            self.replaced_menubar = Some(previous.id);
        }
        self.model.menubar = Some(menu.clone());
        Ok(())
    }

    fn close_menubar(&mut self, id: NodeId) -> Result<(), String> {
        if self.replaced_menubar == Some(id) {
            self.replaced_menubar = None;
            return Ok(());
        }
        match &self.model.menubar {
            Some(menubar) if menubar.id == id => {
                self.model.menubar = None;
                Ok(())
            }
            _ => Err(format!("menubar {} not found", id.0)),
        }
    }

    fn focus(&mut self, from: Option<NodeId>, to: Option<NodeId>) -> Result<(), String> {
        if self.model.focused != from {
            return Err(format!("focus is {:?}, not {from:?}", self.model.focused));
        }
        if let Some(id) = to
            && !super::apply_tree::model_holds(&self.model, id)
        {
            return Err(format!("focus target {} not found", id.0));
        }
        self.model.focused = to;
        Ok(())
    }
}
