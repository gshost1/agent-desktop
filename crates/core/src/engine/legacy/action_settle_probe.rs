use crate::engine::identity::node_table::NodeTable;

pub(super) fn resync_probe_table(committed: &NodeTable, probe: &mut NodeTable) {
    *probe = committed.clone();
}
