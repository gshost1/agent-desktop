use std::collections::BTreeMap;

use serde_json::Value;

use crate::{AppId, Block, Change, ChangeSet, Item, NodeId, RefNumber, RefOwner, SessionState};

#[derive(Debug, Default)]
pub struct ReplyRefs(pub BTreeMap<NodeId, RefNumber>);

impl ReplyRefs {
    fn item(&mut self, state: &mut dyn SessionState, app: &AppId, item: &Item, removed: bool) {
        match item {
            Item::Text(_) => {}
            Item::Block(block) => self.walk(state, app, block, removed),
            Item::Control(control) => {
                let owner = RefOwner {
                    app: app.clone(),
                    id: control.id,
                };
                let number = if removed {
                    state.existing(&owner)
                } else {
                    Some(state.number(&owner))
                };
                if let Some(number) = number {
                    self.0.insert(control.id, number);
                }
            }
        }
    }

    fn walk(&mut self, state: &mut dyn SessionState, app: &AppId, block: &Block, removed: bool) {
        for item in &block.items {
            self.item(state, app, item, removed);
        }
    }

    pub(crate) fn block(&mut self, state: &mut dyn SessionState, app: &AppId, block: &Block) {
        self.walk(state, app, block, false);
    }

    pub(crate) fn changes(
        &mut self,
        state: &mut dyn SessionState,
        app: &AppId,
        changes: &ChangeSet,
    ) {
        for change in &changes.records {
            match change {
                Change::Added { item, .. } | Change::Replaced { item, .. } => {
                    self.item(state, app, item, false)
                }
                Change::Removed { item, .. } => self.item(state, app, item, true),
                Change::WindowOpened { window } => self.block(state, app, &window.body),
                Change::MenuOpened { menu } => self.block(state, app, menu),
                _ => {}
            }
        }
    }

    pub(crate) fn annotate(&self, value: &mut Value) {
        match value {
            Value::Array(items) => {
                for item in items {
                    self.annotate(item);
                }
            }
            Value::Object(fields) => {
                if fields.get("type").and_then(Value::as_str) == Some("control")
                    && let Some(id) = fields.get("id").and_then(Value::as_u64)
                    && let Some(number) = self.0.get(&NodeId(id))
                {
                    fields.insert("ref".into(), Value::String(number.to_string()));
                }
                for item in fields.values_mut() {
                    self.annotate(item);
                }
            }
            _ => {}
        }
    }
}
