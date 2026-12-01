use super::*;

fn path(text: &str) -> NodeKey {
    NodeKey::Path {
        pid: 7,
        path: text.to_string(),
    }
}

#[test]
fn ids_carry_the_salt_high_and_a_counter_from_one() {
    let mut table = NodeTable::with_salt(0xABCDEF);
    let first = table.assign(&path("a"));
    let second = table.assign(&path("b"));
    assert_eq!(first.0 >> 40, 0xABCDEF);
    assert_eq!(first.0 & COUNTER_MASK, 1);
    assert_eq!(second.0 & COUNTER_MASK, 2);
    assert_eq!(table.assign(&path("a")), first);
}

#[test]
fn a_fresh_table_has_a_nonzero_salt() {
    assert!(NodeTable::new_salted().salt() != 0);
    assert_eq!(NodeTable::with_salt(0).salt(), 1);
}

#[test]
fn an_id_is_never_reused_after_forget() {
    let mut table = NodeTable::with_salt(5);
    let first = table.assign(&path("a"));
    table.forget(first);
    assert!(!table.knows(first));
    assert!(table.lookup(&path("a")).is_none());
    let again = table.assign(&path("a"));
    assert_ne!(again, first);
}

#[test]
fn knows_is_false_for_another_salt() {
    let mut table = NodeTable::with_salt(5);
    let mut other = NodeTable::with_salt(6);
    let foreign = other.assign(&path("a"));
    table.assign(&path("a"));
    assert!(!table.knows(foreign));
}

#[test]
fn alias_points_a_key_at_an_existing_id_and_forget_drops_every_key() {
    let mut table = NodeTable::with_salt(5);
    let id = table.assign(&path("a"));
    table.alias(&path("b"), id);
    assert_eq!(table.lookup(&path("b")), Some(id));
    assert_eq!(table.key_of(id), Some(&path("a")));
    table.forget(id);
    assert!(table.lookup(&path("a")).is_none());
    assert!(table.lookup(&path("b")).is_none());
}

#[test]
fn serde_round_trips_with_tokens_aliases_and_the_counter() {
    let mut table = NodeTable::with_salt(9);
    let a = table.assign(&path("a"));
    let t = table.assign(&NodeKey::Token {
        pid: 1,
        token: "x".to_string(),
    });
    table.alias(&path("alias"), a);
    let gone = table.assign(&path("gone"));
    table.forget(gone);
    let text = serde_json::to_string(&table).unwrap();
    let back: NodeTable = serde_json::from_str(&text).unwrap();
    assert_eq!(back, table);
    assert_eq!(back.lookup(&path("alias")), Some(a));
    assert!(back.knows(t));
    let mut back = back;
    let next = back.assign(&path("new"));
    assert_eq!(next.0 & COUNTER_MASK, 4);
}

#[test]
fn a_record_with_a_foreign_id_is_rejected() {
    let mut other = NodeTable::with_salt(6);
    let id = other.assign(&path("a"));
    let text = serde_json::json!({
        "salt": 5, "next": 2,
        "entries": [{ "key": { "type": "path", "pid": 7, "path": "a" }, "id": id.0 }]
    })
    .to_string();
    assert!(serde_json::from_str::<NodeTable>(&text).is_err());
}

#[test]
fn a_record_with_a_zero_salt_is_rejected() {
    let text = r#"{"salt":0,"next":1,"entries":[]}"#;
    assert!(serde_json::from_str::<NodeTable>(text).is_err());
}

#[test]
fn with_salt_masks_before_enforcing_minimum() {
    assert_eq!(NodeTable::with_salt(0x0100_0000).salt(), 1);
    assert_eq!(NodeTable::with_salt(0x0100_0005).salt(), 5);
}

#[test]
fn retain_live_evicts_after_max_stale_reads_and_resets_when_seen() {
    let mut table = NodeTable::with_salt(5);
    let kept = table.assign(&path("kept"));
    let gone = table.assign(&path("gone"));
    let returning = table.assign(&path("returning"));

    let only_kept: HashSet<NodeId> = [kept].into_iter().collect();
    assert_eq!(table.retain_live(&only_kept, 2), 0);
    assert!(table.knows(gone));
    assert!(table.knows(returning));

    let kept_and_returning: HashSet<NodeId> = [kept, returning].into_iter().collect();
    assert_eq!(table.retain_live(&kept_and_returning, 2), 1);
    assert!(!table.knows(gone));
    assert!(table.lookup(&path("gone")).is_none());
    assert!(table.knows(returning));

    assert_eq!(table.retain_live(&only_kept, 2), 0);
    assert!(table.knows(returning));
    assert_eq!(table.retain_live(&only_kept, 2), 1);
    assert!(!table.knows(returning));
}

#[test]
fn try_assign_errors_when_counter_is_exhausted() {
    let text = serde_json::json!({
        "salt": 5,
        "next": COUNTER_MASK,
        "entries": []
    })
    .to_string();
    let mut table: NodeTable = serde_json::from_str(&text).unwrap();
    let last = table.try_assign(&path("last")).unwrap();
    assert_eq!(last.0 & COUNTER_MASK, COUNTER_MASK);
    assert!(table.try_assign(&path("overflow")).is_err());
}
