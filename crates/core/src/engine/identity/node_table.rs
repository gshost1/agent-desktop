use super::node_table_entry::NodeTableEntry;
use super::node_table_record::NodeTableRecord;
use super::read_scope::ReadScope;
use super::salt::{COUNTER_BITS, COUNTER_MASK, SALT_MASK, fresh_salt};
use crate::engine::id_assigner::IdAssigner;
use crate::engine::model::ModelHistory;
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
    by_id: HashMap<NodeId, Vec<NodeKey>>,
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
            by_id: HashMap::new(),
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

    /// Whether this table has ever minted the id, including ids whose keys were evicted.
    pub(crate) fn issued(&self, id: NodeId) -> bool {
        let counter = id.0 & COUNTER_MASK;
        id.0 >> COUNTER_BITS == u64::from(self.salt) && counter != 0 && counter < self.next
    }

    fn detach_key(&mut self, key: &NodeKey, old_id: NodeId) {
        let remaining_first = if let Some(list) = self.by_id.get_mut(&old_id) {
            list.retain(|existing| existing != key);
            if list.is_empty() {
                self.by_id.remove(&old_id);
                None
            } else {
                list.first().cloned()
            }
        } else {
            None
        };
        if self.primaries.get(&old_id) == Some(key) {
            match remaining_first {
                Some(replacement) => {
                    self.primaries.insert(old_id, replacement);
                }
                None => {
                    self.primaries.remove(&old_id);
                    self.stale_reads.remove(&old_id);
                }
            }
        }
    }

    /// Moves `key` to point at `id`, removing it from any previous id so a key never appears under two ids.
    pub(crate) fn alias(&mut self, key: &NodeKey, id: NodeId) {
        if !self.knows(id) {
            return;
        }
        if let Some(old_id) = self.keys.insert(key.clone(), id)
            && old_id != id
        {
            self.detach_key(key, old_id);
        }
        let list = self.by_id.entry(id).or_default();
        if !list.iter().any(|existing| existing == key) {
            list.push(key.clone());
            list.sort();
        }
        self.primaries.entry(id).or_insert_with(|| key.clone());
        self.stale_reads.remove(&id);
    }

    /// Moves `id` onto `key`, dropping every previous key that mapped to `id` in O(aliases) time.
    pub(crate) fn rebind_key(&mut self, key: &NodeKey, id: NodeId) {
        if !self.knows(id) {
            return;
        }
        if let Some(old_keys) = self.by_id.remove(&id) {
            for old_key in old_keys {
                self.keys.remove(&old_key);
            }
        }
        if let Some(old_id) = self.keys.insert(key.clone(), id)
            && old_id != id
        {
            self.detach_key(key, old_id);
        }
        self.primaries.insert(id, key.clone());
        self.by_id.insert(id, vec![key.clone()]);
        self.stale_reads.remove(&id);
    }

    /// Drops the id and every key that maps to it in O(aliases) time. The id is never handed out again.
    pub(crate) fn forget(&mut self, id: NodeId) {
        if let Some(old_keys) = self.by_id.remove(&id) {
            for old_key in old_keys {
                self.keys.remove(&old_key);
            }
        }
        self.primaries.remove(&id);
        self.stale_reads.remove(&id);
    }

    /// Updates persisted staleness for ids in `scope` after a read and evicts those absent for at least
    /// `max_stale_reads` consecutive in-scope reads that are neither in `history` nor in `keep`. Push the model
    /// just read into `history` first: its ids are protected only through it. A truncated latest read ages
    /// nothing, because elements the read never reached are not gone.
    pub(crate) fn retain_after_read(
        &mut self,
        scope: &ReadScope,
        history: &ModelHistory,
        keep: &HashSet<NodeId>,
        max_stale_reads: u32,
    ) -> usize {
        let mut protected = history.held_ids();
        protected.extend(keep.iter().copied());
        for id in &protected {
            self.stale_reads.remove(id);
        }
        if history
            .latest()
            .is_some_and(|model| model.truncated.is_some())
        {
            return 0;
        }
        let mut evict = Vec::new();
        for (&id, primary) in &self.primaries {
            if protected.contains(&id) || !scope.matches(primary) {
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
        let list = self.by_id.entry(id).or_default();
        list.push(key.clone());
        list.sort();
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
    fn assign(&mut self, key: &NodeKey) -> Result<NodeId, AdapterError> {
        self.try_assign(key)
    }
}

impl From<NodeTable> for NodeTableRecord {
    fn from(mut table: NodeTable) -> Self {
        let mut primaries: Vec<(NodeId, NodeKey)> = table.primaries.into_iter().collect();
        primaries.sort_by_key(|(id, _)| *id);
        let mut entries = Vec::new();
        for (id, primary) in primaries {
            entries.push(NodeTableEntry {
                key: primary.clone(),
                id,
            });
            if let Some(mut keys) = table.by_id.remove(&id) {
                keys.retain(|key| key != &primary);
                keys.sort();
                entries.extend(keys.into_iter().map(|key| NodeTableEntry { key, id }));
            }
        }
        let mut stale_reads: Vec<(NodeId, u32)> = table.stale_reads.into_iter().collect();
        stale_reads.sort_by_key(|(id, _)| *id);
        NodeTableRecord {
            salt: table.salt,
            next: table.next,
            entries,
            stale_reads,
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
            table
                .primaries
                .entry(entry.id)
                .or_insert_with(|| entry.key.clone());
            table.by_id.entry(entry.id).or_default().push(entry.key);
        }
        for keys in table.by_id.values_mut() {
            keys.sort();
        }
        for (id, count) in record.stale_reads {
            if count > 0 && table.primaries.contains_key(&id) {
                table.stale_reads.insert(id, count);
            }
        }
        Ok(table)
    }
}

#[cfg(test)]
#[path = "node_table_tests.rs"]
mod tests;
