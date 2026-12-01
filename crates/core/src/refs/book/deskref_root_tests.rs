use std::ffi::OsString;
use std::path::PathBuf;

use super::{configured_root, resolve_root};

#[test]
fn deskref_home_wins_then_the_home_folder_then_nothing() {
    let home = PathBuf::from("/home/someone");
    let root = PathBuf::from("/tmp/deskref-root");
    assert_eq!(
        resolve_root(Some(root.clone()), || Some(home.clone())),
        Some(root)
    );
    assert_eq!(
        resolve_root(None, || Some(home.clone())),
        Some(home.join(".deskref"))
    );
    assert_eq!(resolve_root(None, || None), None);
}

#[test]
fn an_empty_or_relative_deskref_home_counts_as_unset() {
    assert_eq!(configured_root(Some(OsString::new())), None);
    assert_eq!(configured_root(Some(OsString::from("state"))), None);
    assert_eq!(configured_root(Some(OsString::from(" "))), None);
    assert_eq!(configured_root(None), None);
    let absolute = std::env::temp_dir().join("deskref-root");
    assert_eq!(
        configured_root(Some(absolute.clone().into_os_string())),
        Some(absolute)
    );
}
