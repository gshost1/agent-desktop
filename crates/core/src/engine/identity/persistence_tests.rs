use super::*;
use crate::engine::id_assigner::IdAssigner;
use crate::engine::node_key::NodeKey;
use crate::refs::refs_test_support::HomeGuard;

fn table_path(home: &HomeGuard) -> std::path::PathBuf {
    let _ = home;
    crate::StateFile::under_state_root(&["engine", "nodes.json"])
        .unwrap()
        .path()
        .to_path_buf()
}

#[test]
fn a_missing_file_loads_as_none() {
    let home = HomeGuard::new();
    assert!(load(&table_path(&home)).unwrap().is_none());
}

#[test]
fn save_then_load_round_trips() {
    let home = HomeGuard::new();
    let path = table_path(&home);
    let mut table = NodeTable::with_salt(11);
    let id = table
        .assign(&NodeKey::Path {
            pid: 3,
            path: "w/b".to_string(),
        })
        .unwrap();
    save(&table, &path).unwrap();
    let loaded = load(&path).unwrap().unwrap();
    assert_eq!(loaded, table);
    assert!(loaded.knows(id));
}

#[test]
fn a_corrupt_file_is_an_error() {
    let home = HomeGuard::new();
    let path = table_path(&home);
    crate::StateFile::at(path.clone())
        .write(b"{not json")
        .unwrap();
    assert!(load(&path).is_err());
}

#[test]
fn a_file_above_the_bound_is_refused() {
    let home = HomeGuard::new();
    let path = table_path(&home);
    let big = vec![b' '; (MAX_TABLE_BYTES + 1) as usize];
    crate::StateFile::at(path.clone()).write(&big).unwrap();
    assert!(load(&path).is_err());
}

#[test]
fn save_refuses_a_table_above_the_load_bound() {
    let home = HomeGuard::new();
    let path = table_path(&home);
    let mut table = NodeTable::with_salt(11);
    let payload = "x".repeat(1024 * 1024);
    for idx in 0..9 {
        table
            .assign(&NodeKey::Path {
                pid: idx,
                path: payload.clone(),
            })
            .unwrap();
    }
    assert!(save(&table, &path).is_err());
    assert!(!path.exists());
}
