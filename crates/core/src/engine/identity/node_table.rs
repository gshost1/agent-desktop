use super::node_table_entry::NodeTableEntry;
use super::node_table_record::NodeTableRecord;
use super::salt::{COUNTER_BITS, COUNTER_MASK, SALT_MASK, fresh_salt};
use crate::NodeId;
use crate::engine::id_assigner::IdAssigner;
use crate::engine::node_key::NodeKey;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Maps element keys to node ids. An id carries the table's salt in its high 24 bits and a counter in its
/// low 40 bits; ids are never reused, so an id from another table or a forgotten one is simply unknown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "NodeTableRecord", into = "NodeTableRecord")]
pub(crate) struct NodeTable {
    salt: u32,
    next: u64,
    keys: HashMap<NodeKey, NodeId>,
    primaries: HashMap<NodeId, NodeKey>,
}

impl NodeTable {
    pub(crate) fn new_salted() -> Self {
        Self::with_salt(fresh_salt())
    }

    pub(crate) fn with_salt(salt: u32) -> Self {
        Self {
            salt: salt.max(1) & SALT_MASK as u32,
            next: 1,
            keys: HashMap::new(),
            primaries: HashMap::new(),
        }
    }

    pub(crate) fn salt(&self) -> u32 {
        self.salt
    }

    pub(crate) fn lookup(&self, key: &NodeKey) -> Option<NodeId> {
        self.keys.get(key).copied()
    }

    pub(crate) fn key_of(&self, id: NodeId) -> Option<&NodeKey> {
        self.primaries.get(&id)
    }

    pub(crate) fn knows(&self, id: NodeId) -> bool {
        self.primaries.contains_key(&id)
    }

    /// Points `key` at an existing id, replacing any id it had.
    pub(crate) fn alias(&mut self, key: &NodeKey, id: NodeId) {
        self.keys.insert(key.clone(), id);
        self.primaries.entry(id).or_insert_with(|| key.clone());
    }

    /// Drops the id and every key that maps to it. The id is never handed out again.
    pub(crate) fn forget(&mut self, id: NodeId) {
        self.keys.retain(|_, mapped| *mapped != id);
        self.primaries.remove(&id);
    }

    fn mint(&mut self) -> NodeId {
        let counter = self.next.min(COUNTER_MASK);
        self.next = (self.next + 1).min(COUNTER_MASK);
        NodeId((u64::from(self.salt) << COUNTER_BITS) | counter)
    }
}

impl IdAssigner for NodeTable {
    fn assign(&mut self, key: &NodeKey) -> NodeId {
        if let Some(id) = self.keys.get(key) {
            return *id;
        }
        let id = self.mint();
        self.keys.insert(key.clone(), id);
        self.primaries.insert(id, key.clone());
        id
    }
}

impl From<NodeTable> for NodeTableRecord {
    fn from(table: NodeTable) -> Self {
        let mut ids: Vec<NodeId> = table.primaries.keys().copied().collect();
        ids.sort();
        let mut entries = Vec::new();
        for id in ids {
            let primary = table.primaries[&id].clone();
            let mut aliases: Vec<&NodeKey> = table
                .keys
                .iter()
                .filter(|(key, mapped)| **mapped == id && **key != primary)
                .map(|(key, _)| key)
                .collect();
            aliases.sort();
            entries.push(NodeTableEntry {
                key: primary.clone(),
                id,
            });
            entries.extend(aliases.into_iter().map(|key| NodeTableEntry {
                key: key.clone(),
                id,
            }));
        }
        NodeTableRecord {
            salt: table.salt,
            next: table.next,
            entries,
        }
    }
}

impl TryFrom<NodeTableRecord> for NodeTable {
    type Error = String;

    fn try_from(record: NodeTableRecord) -> Result<Self, String> {
        if record.salt == 0 || u64::from(record.salt) > SALT_MASK {
            return Err("the node table salt is out of range".to_string());
        }
        if record.next == 0 || record.next > COUNTER_MASK {
            return Err("the node table counter is out of range".to_string());
        }
        let mut table = NodeTable::with_salt(record.salt);
        table.next = record.next;
        for entry in record.entries {
            let counter = entry.id.0 & COUNTER_MASK;
            let salt = entry.id.0 >> COUNTER_BITS;
            let live = counter != 0 && (counter < record.next || record.next == COUNTER_MASK);
            if salt != u64::from(record.salt) || !live {
                return Err("the node table holds an id that does not belong to it".to_string());
            }
            if table.keys.insert(entry.key.clone(), entry.id).is_some() {
                return Err("the node table lists a key twice".to_string());
            }
            table.primaries.entry(entry.id).or_insert(entry.key);
        }
        Ok(table)
    }
}

#[cfg(test)]
#[path = "node_table_tests.rs"]
mod tests;
