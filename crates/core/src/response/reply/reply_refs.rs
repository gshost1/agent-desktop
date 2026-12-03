use std::collections::BTreeMap;

use serde_json::Value;

use crate::{NodeId, RefNumber};

#[derive(Debug, Default)]
pub struct ReplyRefs(pub BTreeMap<NodeId, RefNumber>);

impl ReplyRefs {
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
