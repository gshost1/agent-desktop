use super::node_table_entry::NodeTableEntry;
use super::node_table_record::NodeTableRecord;
use super::salt::{COUNTER_BITS, COUNTER_MASK, SALT_MASK, fresh_salt};
use crate::engine::id_assigner::IdAssigner;
use crate::engine::node_key::NodeKey;
use crate::{AdapterError, NodeId};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// Maps element keys to node ids. An id carries the table's salt in its high 24 bits and a counter in its
/// low 40 bits; ids are never reused, so an id from another table or a forgotten one is simply unknown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "NodeTableRecord", into = "NodeTableRecord")]
pub(crate) struct NodeTable {
    salt: u32,
    next: u64,
    keys: HashMap<NodeKey, NodeId>,
    primaries: HashMap<NodeId, NodeKey>,
    stale_reads: HashMap<NodeId, u32>,
}

impl NodeTable {
    pub(crate) fn new_salted() -> Self {
        Self::with_salt(fresh_salt())
    }

    pub(crate) fn with_salt(salt: u32) -> Self {
        let masked = salt & SALT_MASK as u32;
        Self {
            salt: masked.max(1),
            next: 1,
            keys: HashMap::new(),
            primaries: HashMap::new(),
            stale_reads: HashMap::new(),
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
        self.stale_reads.remove(&id);
    }

    /// Moves `id` onto `key`, dropping every previous key that mapped to `id`.
    pub(crate) fn rebind_key(&mut self, key: &NodeKey, id: NodeId) {
        self.keys.retain(|_, mapped| *mapped != id);
        self.keys.insert(key.clone(), id);
        self.primaries.insert(id, key.clone());
        self.stale_reads.remove(&id);
    }

    /// Drops the id and every key that maps to it. The id is never handed out again.
    pub(crate) fn forget(&mut self, id: NodeId) {
        self.keys.retain(|_, mapped| *mapped != id);
        self.primaries.remove(&id);
        self.stale_reads.remove(&id);
    }

    /// Evicts ids absent from `live` for at least `max_stale_reads` consecutive calls.
    pub(crate) fn retain_live(&mut self, live: &HashSet<NodeId>, max_stale_reads: u32) -> usize {
        for id in live {
            self.stale_reads.remove(id);
        }
        let mut evict = Vec::new();
        for &id in self.primaries.keys() {
            if live.contains(&id) {
                continue;
            }
            let count = self.stale_reads.entry(id).or_insert(0);
            *count = count.saturating_add(1);
            if *count >= max_stale_reads {
                evict.push(id);
            }
        }
        let evicted = evict.len();
        for id in evict {
            self.forget(id);
        }
        evicted
    }

    /// Returns the existing id for `key` or mints a fresh one, failing if the 40-bit counter is exhausted.
    pub(crate) fn try_assign(&mut self, key: &NodeKey) -> Result<NodeId, AdapterError> {
        if let Some(id) = self.keys.get(key) {
            return Ok(*id);
        }
        let id = self.mint()?;
        self.keys.insert(key.clone(), id);
        self.primaries.insert(id, key.clone());
        Ok(id)
    }

    fn mint(&mut self) -> Result<NodeId, AdapterError> {
        if self.next > COUNTER_MASK {
            return Err(AdapterError::internal(
                "The node table counter is exhausted",
            ));
        }
        let counter = self.next;
        self.next += 1;
        Ok(NodeId((u64::from(self.salt) << COUNTER_BITS) | counter))
    }
}

impl IdAssigner for NodeTable {
    fn assign(&mut self, key: &NodeKey) -> NodeId {
        match self.try_assign(key) {
            Ok(id) => id,
            Err(_) => NodeId(0),
        }
    }
}

impl From<NodeTable> for NodeTableRecord {
    fn from(table: NodeTable) -> Self {
        let mut by_id: HashMap<NodeId, Vec<NodeKey>> = HashMap::new();
        for (key, id) in table.keys {
            by_id.entry(id).or_default().push(key);
        }
        let mut primaries: Vec<(NodeId, NodeKey)> = table.primaries.into_iter().collect();
        primaries.sort_by_key(|(id, _)| *id);
        let mut entries = Vec::new();
        for (id, primary) in primaries {
            entries.push(NodeTableEntry {
                key: primary.clone(),
                id,
            });
            if let Some(mut keys) = by_id.remove(&id) {
                keys.retain(|key| key != &primary);
                keys.sort();
                entries.extend(keys.into_iter().map(|key| NodeTableEntry { key, id }));
            }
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
        if record.next == 0 || record.next > COUNTER_MASK + 1 {
            return Err("the node table counter is out of range".to_string());
        }
        let mut table = NodeTable::with_salt(record.salt);
        table.next = record.next;
        for entry in record.entries {
            let counter = entry.id.0 & COUNTER_MASK;
            let salt = entry.id.0 >> COUNTER_BITS;
            let live = counter != 0 && counter < record.next;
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
