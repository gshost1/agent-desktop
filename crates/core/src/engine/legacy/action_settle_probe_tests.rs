use crate::engine::id_assigner::IdAssigner;
use crate::engine::identity::node_table::NodeTable;
use crate::engine::node_key::NodeKey;

fn key(token: &str) -> NodeKey {
    NodeKey::Token {
        pid: 1,
        token: token.into(),
    }
}

#[test]
fn probe_resynchronization_reuses_ids_committed_after_the_probe_started() {
    let mut committed = NodeTable::with_salt(9);
    let mut probe = committed.clone();
    committed.assign(&key("decoy")).unwrap();
    let tick = committed.assign(&key("tick")).unwrap();

    super::super::action_settle_probe::resync_probe_table(&committed, &mut probe);

    assert_eq!(probe.assign(&key("tick")).unwrap(), tick);
}
