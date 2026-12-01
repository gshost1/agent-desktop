use super::*;
use crate::engine::model::ModelHistory;
use crate::{AppId, AppModel, Block, BlockKind, Item, TextItem, WindowKind, WindowModel};

fn path(text: &str) -> NodeKey {
    NodeKey::Path {
        pid: 7,
        path: text.to_string(),
    }
}

fn history_holding(id: NodeId) -> ModelHistory {
    let mut history = ModelHistory::new();
    history.push(AppModel {
        app: AppId {
            pid: 7,
            bundle_id: None,
            name: "app".to_string(),
        },
        version: 1,
        windows: vec![WindowModel {
            id: NodeId(999),
            kind: WindowKind::Window,
            title: "Main".to_string(),
            on_screen: true,
            body: Block {
                id: NodeId(999),
                kind: BlockKind::Group,
                label: None,
                items: vec![Item::Text(TextItem {
                    id,
                    text: "held".to_string(),
                })],
            },
        }],
        menubar: None,
        focused: None,
        truncated: None,
    });
    history
}

#[test]
fn ids_carry_the_salt_high_and_a_counter_from_one() {
    let mut table = NodeTable::with_salt(0xABCDEF);
    let first = table.assign(&path("a")).unwrap();
    let second = table.assign(&path("b")).unwrap();
    assert_eq!(first.0 >> 40, 0xABCDEF);
    assert_eq!(first.0 & COUNTER_MASK, 1);
    assert_eq!(second.0 & COUNTER_MASK, 2);
    assert_eq!(table.assign(&path("a")).unwrap(), first);
}

#[test]
fn a_fresh_table_has_a_nonzero_salt() {
    assert!(NodeTable::new_salted().salt() != 0);
    assert_eq!(NodeTable::with_salt(0).salt(), 1);
}

#[test]
fn an_id_is_never_reused_after_forget() {
    let mut table = NodeTable::with_salt(5);
    let first = table.assign(&path("a")).unwrap();
    table.forget(first);
    assert!(!table.knows(first));
    assert!(table.lookup(&path("a")).is_none());
    let again = table.assign(&path("a")).unwrap();
    assert_ne!(again, first);
}

#[test]
fn knows_is_false_for_another_salt() {
    let mut table = NodeTable::with_salt(5);
    let mut other = NodeTable::with_salt(6);
    let foreign = other.assign(&path("a")).unwrap();
    table.assign(&path("a")).unwrap();
    assert!(!table.knows(foreign));
}

#[test]
fn alias_points_a_key_at_an_existing_id_and_forget_drops_every_key() {
    let mut table = NodeTable::with_salt(5);
    let id = table.assign(&path("a")).unwrap();
    table.alias(&path("b"), id);
    assert_eq!(table.lookup(&path("b")), Some(id));
    assert_eq!(table.key_of(id), Some(&path("a")));
    table.forget(id);
    assert!(table.lookup(&path("a")).is_none());
    assert!(table.lookup(&path("b")).is_none());
}

#[test]
fn alias_moves_an_existing_key_without_duplicating_on_save() {
    let mut table = NodeTable::with_salt(5);
    let first = table.assign(&path("shared")).unwrap();
    let second = table.assign(&path("other")).unwrap();
    table.alias(&path("shared"), second);
    assert_eq!(table.lookup(&path("shared")), Some(second));
    assert!(!table.knows(first));
    let json = serde_json::to_string(&table).unwrap();
    let restored: NodeTable = serde_json::from_str(&json).unwrap();
    assert_eq!(restored, table);
}

#[test]
fn serde_round_trips_with_tokens_aliases_and_the_counter() {
    let mut table = NodeTable::with_salt(9);
    let a = table.assign(&path("a")).unwrap();
    let t = table
        .assign(&NodeKey::Token {
            pid: 1,
            token: "x".to_string(),
        })
        .unwrap();
    table.alias(&path("alias"), a);
    let gone = table.assign(&path("gone")).unwrap();
    table.forget(gone);
    let text = serde_json::to_string(&table).unwrap();
    let back: NodeTable = serde_json::from_str(&text).unwrap();
    assert_eq!(back, table);
    assert_eq!(back.lookup(&path("alias")), Some(a));
    assert!(back.knows(t));
    let mut back = back;
    let next = back.assign(&path("new")).unwrap();
    assert_eq!(next.0 & COUNTER_MASK, 4);
}

#[test]
fn a_record_with_a_foreign_id_is_rejected() {
    let mut other = NodeTable::with_salt(6);
    let id = other.assign(&path("a")).unwrap();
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
fn retain_after_read_respects_scope_history_keep_and_persists_staleness() {
    let mut table = NodeTable::with_salt(5);
    let win1_stale = table.assign(&path("window:w1#0/button:Old#0")).unwrap();
    let win1_history = table.assign(&path("window:w1#0/button:Hist#0")).unwrap();
    let win1_keep = table.assign(&path("window:w1#0/button:Ref#0")).unwrap();
    let win2_other = table.assign(&path("window:w2#0/button:Other#0")).unwrap();

    let history = history_holding(win1_history);
    let keep: HashSet<NodeId> = [win1_keep].into_iter().collect();

    let scope_w2 = ReadScope::windows(7, vec!["w2".to_string()]);
    let keep_w2: HashSet<NodeId> = [win1_keep, win2_other].into_iter().collect();
    for _ in 0..5 {
        assert_eq!(table.retain_after_read(&scope_w2, &history, &keep_w2, 2), 0);
        assert!(table.knows(win1_stale));
    }

    let scope_w1 = ReadScope::windows(7, vec!["w1".to_string()]);
    assert_eq!(table.retain_after_read(&scope_w1, &history, &keep, 2), 0);
    assert!(table.knows(win1_stale));

    let saved = serde_json::to_string(&table).unwrap();
    let mut restored: NodeTable = serde_json::from_str(&saved).unwrap();
    assert_eq!(restored.retain_after_read(&scope_w1, &history, &keep, 2), 1);
    assert!(!restored.knows(win1_stale));
    assert!(restored.knows(win1_history));
    assert!(restored.knows(win1_keep));
    assert!(restored.knows(win2_other));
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
