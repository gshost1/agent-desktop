use std::path::PathBuf;

use super::resolve_root;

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
