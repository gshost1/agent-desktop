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
        self.annotate_controls(value, false);
    }

    pub(crate) fn annotate_view(&self, value: &mut Value) {
        self.annotate_controls(value, true);
    }

    fn annotate_controls(&self, value: &mut Value, view: bool) {
        match value {
            Value::Array(items) => {
                for item in items {
                    self.annotate_controls(item, view);
                }
            }
            Value::Object(fields) => {
                if fields.get("type").and_then(Value::as_str) == Some("control") {
                    if let Some(id) = fields.get("id").and_then(Value::as_u64)
                        && let Some(number) = self.0.get(&NodeId(id))
                    {
                        fields.insert("ref".into(), Value::String(number.to_string()));
                    }
                    if view && remove_secure_state(fields) {
                        fields
                            .entry("value")
                            .or_insert_with(|| Value::String(String::new()));
                    }
                }
                for item in fields.values_mut() {
                    self.annotate_controls(item, view);
                }
            }
            _ => {}
        }
    }
}

fn remove_secure_state(fields: &mut serde_json::Map<String, Value>) -> bool {
    let Some(state) = fields.get_mut("state").and_then(Value::as_object_mut) else {
        return false;
    };
    let Some(states) = state.get_mut("states").and_then(Value::as_array_mut) else {
        return false;
    };
    let before = states.len();
    states.retain(|state| state.as_str() != Some("secure"));
    let secure = states.len() != before;
    if states.is_empty() {
        state.remove("states");
    }
    secure
}
